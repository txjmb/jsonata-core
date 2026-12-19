//! Bytecode compiler: lowers a `CompiledExpr` tree into a flat `BytecodeProgram`.
//!
//! Consumed via `expression::run_compiled` (the Rust `Expression` API, the
//! Python wheel, and the C ABI) and by the `_bench` facade — see `vm.rs`.
//!
//! The compiler does a single recursive traversal of the `CompiledExpr` tree,
//! emitting `Instr` values into a flat `Vec`.  After emission, a lightweight
//! peephole pass simplifies common instruction sequences.

use crate::evaluator::{CompiledArithOp, CompiledCmp, CompiledExpr};
use crate::value::JValue;
use crate::vm::{BytecodeProgram, Instr};

// ---------------------------------------------------------------------------
// Compiler state
// ---------------------------------------------------------------------------

#[derive(Hash, PartialEq, Eq)]
enum ConstKey {
    Null,
    Bool(bool),
    /// Normalized IEEE-754 bits (`-0.0` canonicalized to `+0.0`).
    Number(u64),
    String(String),
}

impl ConstKey {
    fn from_value(v: &JValue) -> Option<Self> {
        match v {
            JValue::Null => Some(ConstKey::Null),
            JValue::Bool(b) => Some(ConstKey::Bool(*b)),
            JValue::Number(n) if !n.is_nan() => {
                let normalized = if *n == 0.0 { 0.0_f64 } else { *n };
                Some(ConstKey::Number(normalized.to_bits()))
            }
            JValue::String(s) => Some(ConstKey::String(s.to_string())),
            _ => None,
        }
    }
}

pub(crate) struct BytecodeCompiler {
    instrs: Vec<Instr>,
    const_pool: Vec<JValue>,
    /// Reverse index for O(1) constant deduplication.
    const_intern: std::collections::HashMap<ConstKey, u16>,
    string_pool: Vec<String>,
    /// Reverse index for interning: string → pool index.
    string_intern: std::collections::HashMap<String, u16>,
    /// Fallback expressions for `EvalFallback` instructions.
    /// Contains `CompiledExpr` variants too complex to lower to flat bytecode.
    fallback_exprs: Vec<CompiledExpr>,
    /// Sub-programs for `FilterByBytecode` (a predicate run per array
    /// element) and `ConstructObject` (an object body run over its context).
    sub_programs: Vec<BytecodeProgram>,
}

impl BytecodeCompiler {
    pub(crate) fn new() -> Self {
        BytecodeCompiler {
            instrs: Vec::with_capacity(32),
            const_pool: Vec::new(),
            const_intern: std::collections::HashMap::new(),
            string_pool: Vec::new(),
            string_intern: std::collections::HashMap::new(),
            fallback_exprs: Vec::new(),
            sub_programs: Vec::new(),
        }
    }

    // ── Internal helpers ────────────────────────────────────────────────

    fn emit(&mut self, instr: Instr) {
        self.instrs.push(instr);
    }

    /// Return the current instruction pointer (index of next instruction to be emitted).
    fn here(&self) -> usize {
        self.instrs.len()
    }

    /// Intern a `JValue` constant and return its pool index, or `None` if the
    /// constant pool exceeds `u16::MAX`.
    fn intern_const(&mut self, v: JValue) -> Option<u16> {
        if let Some(key) = ConstKey::from_value(&v) {
            if let Some(&idx) = self.const_intern.get(&key) {
                return Some(idx);
            }
            let idx = u16::try_from(self.const_pool.len()).ok()?;
            self.const_pool.push(v);
            self.const_intern.insert(key, idx);
            return Some(idx);
        }
        let idx = u16::try_from(self.const_pool.len()).ok()?;
        self.const_pool.push(v);
        Some(idx)
    }

    /// Intern a string and return its pool index, or `None` if the string pool
    /// exceeds `u16::MAX`.
    fn intern_str(&mut self, s: &str) -> Option<u16> {
        if let Some(&idx) = self.string_intern.get(s) {
            return Some(idx);
        }
        let idx = u16::try_from(self.string_pool.len()).ok()?;
        self.string_pool.push(s.to_string());
        self.string_intern.insert(s.to_string(), idx);
        Some(idx)
    }

    /// Store a `CompiledExpr` in the fallback pool and return its index.
    /// Used for `EvalFallback` instructions when an expression is too complex
    /// to lower to flat bytecode directly.
    fn add_fallback(&mut self, expr: CompiledExpr) -> Option<u16> {
        let idx = u16::try_from(self.fallback_exprs.len()).ok()?;
        self.fallback_exprs.push(expr);
        Some(idx)
    }

    /// Store a sub-program and return its index.
    fn add_sub_program(&mut self, prog: BytecodeProgram) -> Option<u16> {
        let idx = u16::try_from(self.sub_programs.len()).ok()?;
        self.sub_programs.push(prog);
        Some(idx)
    }

    /// Emit a placeholder jump and return its index for later patching.
    fn emit_jump_placeholder(&mut self, placeholder: Instr) -> usize {
        let pos = self.here();
        self.emit(placeholder);
        pos
    }

    /// Patch the jump offset at `pos` so it targets `target`.
    /// Offset = target - (pos + 1)  (relative from instruction AFTER the jump).
    fn patch_jump(&mut self, pos: usize, target: usize) -> Option<()> {
        let offset = i32::try_from(target as isize - (pos as isize + 1)).ok()?;
        let instr = match &self.instrs[pos] {
            Instr::Jump(_) => Instr::Jump(offset),
            Instr::JumpIfFalsy(_) => Instr::JumpIfFalsy(offset),
            Instr::JumpIfTruthy(_) => Instr::JumpIfTruthy(offset),
            Instr::JumpIfUndef(_) => Instr::JumpIfUndef(offset),
            _ => panic!("patch_jump: not a jump instruction at {}", pos),
        };
        self.instrs[pos] = instr;
        Some(())
    }

    // ── Core compilation ─────────────────────────────────────────────────

    fn compile_expr(&mut self, expr: &CompiledExpr) -> Option<()> {
        match expr {
            // ── Leaves ────────────────────────────────────────────────
            CompiledExpr::Literal(v) => {
                let idx = self.intern_const(v.clone())?;
                self.emit(Instr::PushConst(idx));
            }
            CompiledExpr::VariableLookup(name) => {
                if name.is_empty() {
                    // `$` = current context
                    self.emit(Instr::PushData);
                } else {
                    let idx = self.intern_str(name)?;
                    self.emit(Instr::GetVar(idx));
                }
            }
            CompiledExpr::FieldLookup(field) => {
                // Peephole opportunity: `PushData; GetField` → `GetDataField`
                // We emit `PushData` then `GetField`; the peephole pass folds them.
                self.emit(Instr::PushData);
                let fidx = self.intern_str(field)?;
                self.emit(Instr::GetField(fidx));
            }
            CompiledExpr::NestedFieldLookup(outer, inner) => {
                self.emit(Instr::PushData);
                let oidx = self.intern_str(outer)?;
                self.emit(Instr::GetField(oidx));
                let iidx = self.intern_str(inner)?;
                self.emit(Instr::GetField(iidx));
            }
            CompiledExpr::FieldPath { steps, from_dollar } => {
                if steps.is_empty() {
                    self.emit(Instr::PushData);
                    return Some(());
                }
                if steps.iter().all(|s| s.filter.is_none()) {
                    // Inline the chain. A bare `a.b` starts with `PushData`,
                    // which the peephole folds into `GetDataField`; `$.a.b`
                    // starts with `GetDataItemsField`, which maps over the
                    // items of an array input, the top-level one included.
                    let first = self.intern_str(&steps[0].field)?;
                    if *from_dollar {
                        self.emit(Instr::GetDataItemsField(first));
                    } else {
                        self.emit(Instr::PushData);
                        self.emit(Instr::GetField(first));
                    }
                    for step in &steps[1..] {
                        let fidx = self.intern_str(&step.field)?;
                        self.emit(Instr::GetField(fidx));
                    }
                } else if steps.len() == 1 && !*from_dollar && !steps[0].run_on_nothing {
                    // Single step with filter: `field[predicate]`.
                    // Fused into one instruction so non-outer_wrapper arrays
                    // filter per item rather than flattening before filtering.
                    let step = &steps[0];
                    let fidx = self.intern_str(&step.field)?;
                    if let Some(filter) = &step.filter {
                        let sub_bc = BytecodeCompiler::compile(filter)?;
                        let sidx = self.add_sub_program(sub_bc)?;
                        self.emit(Instr::FilterByBytecode(fidx, sidx));
                    } else {
                        self.emit(Instr::GetDataField(fidx));
                    }
                } else {
                    // Multi-step filtered path: delegate to eval_compiled, which
                    // applies each filter per input item.
                    let idx = self.add_fallback(expr.clone())?;
                    self.emit(Instr::EvalFallback(idx));
                }
            }

            // ── Arithmetic ───────────────────────────────────────────
            CompiledExpr::Arithmetic { op, lhs, rhs } => {
                self.compile_expr(lhs)?;
                self.compile_expr(rhs)?;
                let instr = match op {
                    CompiledArithOp::Add => Instr::Add,
                    CompiledArithOp::Sub => Instr::Sub,
                    CompiledArithOp::Mul => Instr::Mul,
                    CompiledArithOp::Div => Instr::Div,
                    CompiledArithOp::Mod => Instr::Mod,
                };
                self.emit(instr);
            }

            // ── Comparison ───────────────────────────────────────────
            CompiledExpr::Compare { op, lhs, rhs } => {
                self.compile_expr(lhs)?;
                self.compile_expr(rhs)?;
                let instr = match op {
                    CompiledCmp::Eq => Instr::CmpEq,
                    CompiledCmp::Ne => Instr::CmpNe,
                    CompiledCmp::Lt => Instr::CmpLt,
                    CompiledCmp::Le => Instr::CmpLe,
                    CompiledCmp::Gt => Instr::CmpGt,
                    CompiledCmp::Ge => Instr::CmpGe,
                };
                self.emit(instr);
            }

            // ── Logical (short-circuit) ──────────────────────────────
            // Both And/Or must short-circuit: rhs must not be evaluated when lhs
            // already determines the result. This is critical when rhs contains
            // builtins that error on undefined (e.g. $number(undefined)).
            // Result is always Bool, matching eval_compiled_inner semantics.
            CompiledExpr::And(lhs, rhs) => {
                // compile lhs; if falsy → false; else compile rhs; result = Bool(truthy(rhs))
                self.compile_expr(lhs)?;
                let jump_to_false = self.emit_jump_placeholder(Instr::JumpIfFalsy(0));
                self.compile_expr(rhs)?;
                let jump_to_false2 = self.emit_jump_placeholder(Instr::JumpIfFalsy(0));
                // both truthy → true
                let true_idx = self.intern_const(JValue::Bool(true))?;
                self.emit(Instr::PushConst(true_idx));
                let jump_to_end = self.emit_jump_placeholder(Instr::Jump(0));
                // false label
                let false_label = self.here();
                self.patch_jump(jump_to_false, false_label)?;
                self.patch_jump(jump_to_false2, false_label)?;
                let false_idx = self.intern_const(JValue::Bool(false))?;
                self.emit(Instr::PushConst(false_idx));
                let end_label = self.here();
                self.patch_jump(jump_to_end, end_label)?;
            }
            CompiledExpr::Or(lhs, rhs) => {
                // compile lhs; if truthy → true; else compile rhs; result = Bool(truthy(rhs))
                self.compile_expr(lhs)?;
                let jump_to_true = self.emit_jump_placeholder(Instr::JumpIfTruthy(0));
                self.compile_expr(rhs)?;
                let jump_to_true2 = self.emit_jump_placeholder(Instr::JumpIfTruthy(0));
                // both falsy → false
                let false_idx = self.intern_const(JValue::Bool(false))?;
                self.emit(Instr::PushConst(false_idx));
                let jump_to_end = self.emit_jump_placeholder(Instr::Jump(0));
                // true label
                let true_label = self.here();
                self.patch_jump(jump_to_true, true_label)?;
                self.patch_jump(jump_to_true2, true_label)?;
                let true_idx = self.intern_const(JValue::Bool(true))?;
                self.emit(Instr::PushConst(true_idx));
                let end_label = self.here();
                self.patch_jump(jump_to_end, end_label)?;
            }
            CompiledExpr::Not(inner) => {
                self.compile_expr(inner)?;
                self.emit(Instr::Not);
            }
            CompiledExpr::Negate(inner) => {
                self.compile_expr(inner)?;
                self.emit(Instr::Negate);
            }
            CompiledExpr::Concat(lhs, rhs) => {
                self.compile_expr(lhs)?;
                self.compile_expr(rhs)?;
                self.emit(Instr::Concat);
            }
            // A template appends each part to one buffer, cast before the next
            // part runs, as jsonata-js casts them (`eval_compiled_inner`). A
            // `Concat` per part would copy the text so far each time, which
            // is quadratic in the number of parts.
            CompiledExpr::Template(_) => {
                let idx = self.add_fallback(expr.clone())?;
                self.emit(Instr::EvalFallback(idx));
            }

            // ── Conditional ──────────────────────────────────────────
            CompiledExpr::Conditional {
                condition,
                then_expr,
                else_expr,
            } => {
                // emit condition
                self.compile_expr(condition)?;
                // JumpIfFalsy → else branch
                let jump_to_else = self.emit_jump_placeholder(Instr::JumpIfFalsy(0));
                // then branch
                self.compile_expr(then_expr)?;
                // Jump past else
                let jump_past_else = self.emit_jump_placeholder(Instr::Jump(0));
                // else label
                let else_label = self.here();
                self.patch_jump(jump_to_else, else_label)?;
                // else branch (or Undefined if None)
                if let Some(e) = else_expr {
                    self.compile_expr(e)?;
                } else {
                    self.emit(Instr::PushUndefined);
                }
                let end_label = self.here();
                self.patch_jump(jump_past_else, end_label)?;
            }

            // ── Coalesce ─────────────────────────────────────────────
            CompiledExpr::Coalesce(lhs, rhs) => {
                // Emit lhs
                self.compile_expr(lhs)?;
                // JumpIfUndef peeks: if lhs is Undefined, jump to rhs block
                let jump_to_rhs = self.emit_jump_placeholder(Instr::JumpIfUndef(0));
                // lhs is defined: jump past rhs
                let jump_to_end = self.emit_jump_placeholder(Instr::Jump(0));
                // rhs label: pop the Undefined (JumpIfUndef peeked, didn't pop)
                let rhs_label = self.here();
                self.patch_jump(jump_to_rhs, rhs_label)?;
                self.emit(Instr::Pop);
                self.compile_expr(rhs)?;
                let end_label = self.here();
                self.patch_jump(jump_to_end, end_label)?;
            }

            // ── Collections ──────────────────────────────────────────
            CompiledExpr::ArrayConstruct(elems) => {
                // Check whether any element requires nested-array semantics.
                // is_nested=true means the element must be kept as a nested array
                // (not flattened). The MakeArray VM instruction implements
                // is_nested=false semantics (flatten arrays one level).
                // For is_nested=true elements, fall back to eval_compiled.
                let all_flat = elems.iter().all(|(_, is_nested)| !is_nested);
                if all_flat {
                    let count = u16::try_from(elems.len()).ok()?;
                    for (elem, _) in elems {
                        self.compile_expr(elem)?;
                    }
                    self.emit(Instr::MakeArray(count));
                } else {
                    // Mixed/nested: use eval_compiled fallback for correctness
                    let idx = self.add_fallback(expr.clone())?;
                    self.emit(Instr::EvalFallback(idx));
                }
            }
            CompiledExpr::ObjectConstruct(pairs) => {
                // The values run over the constructor's context, which is
                // not the input when that is an array (`object_context`), so
                // the body is a program of its own.
                let count = u16::try_from(pairs.len()).ok()?;
                let mut body = BytecodeCompiler::new();
                for (key, val_expr) in pairs {
                    let kidx = body.intern_const(JValue::string(key.clone()))?;
                    body.emit(Instr::PushConst(kidx));
                    body.compile_expr(val_expr)?;
                }
                body.emit(Instr::MakeObject(count));
                body.emit(Instr::Return);
                let sidx = self.add_sub_program(body.finish()?)?;
                self.emit(Instr::ConstructObject(sidx));
            }

            // ── Block ────────────────────────────────────────────────
            CompiledExpr::Block(exprs) => {
                let n = exprs.len();
                if n == 0 {
                    self.emit(Instr::PushUndefined);
                    return Some(());
                }
                for (i, e) in exprs.iter().enumerate() {
                    self.compile_expr(e)?;
                    if i + 1 < n {
                        // Discard intermediate block values immediately instead
                        // of retaining them on the operand stack until BlockEnd.
                        self.emit(Instr::Pop);
                    }
                }
            }

            // ── Builtin call ─────────────────────────────────────────
            CompiledExpr::BuiltinCall { name, args } => {
                let arg_count = u8::try_from(args.len()).ok()?;
                for arg in args {
                    self.compile_expr(arg)?;
                }
                let nidx = self.intern_str(name)?;
                self.emit(Instr::CallBuiltin {
                    name_idx: nidx,
                    arg_count,
                });
            }

            // ── Higher-order functions ────────────────────────────────
            // MapCall / FilterCall / ReduceCall contain compiled lambda bodies that
            // are evaluated by eval_compiled_inner — the bytecode VM delegates to it
            // via EvalFallback. This keeps the VM instruction set simple while still
            // benefiting from compile-once lambda body compilation.
            CompiledExpr::MapCall { .. }
            | CompiledExpr::FilterCall { .. }
            | CompiledExpr::ReduceCall { .. } => {
                let idx = self.add_fallback(expr.clone())?;
                self.emit(Instr::EvalFallback(idx));
            }
        }
        Some(())
    }

    // ── Public interface ─────────────────────────────────────────────────

    /// Compile a `CompiledExpr` tree into a `BytecodeProgram`.
    /// Returns `None` if any pool or jump offset overflows its encoding,
    /// allowing the caller to fall back cleanly to the tree-walking evaluator.
    pub(crate) fn compile(expr: &CompiledExpr) -> Option<BytecodeProgram> {
        let mut c = BytecodeCompiler::new();
        c.compile_expr(expr)?;
        c.emit(Instr::Return);
        c.finish()
    }

    /// The program compiled so far, peephole-optimized.
    fn finish(self) -> Option<BytecodeProgram> {
        peephole(
            self.instrs,
            self.const_pool,
            self.string_pool,
            self.fallback_exprs,
            self.sub_programs,
        )
    }
}

// ---------------------------------------------------------------------------
// Peephole optimizations
// ---------------------------------------------------------------------------

/// Single-pass peephole optimizer producing a `BytecodeProgram`.
///
/// Rules applied (only semantics-preserving local rewrites):
/// - `PushData; GetField(x)` → `GetDataField(x)`
/// - `GetVar(v); GetField(f)` → `GetVarField { v, f }`
/// - `Jump(0)` → remove (no-op unconditional jump)
fn peephole(
    instrs: Vec<Instr>,
    const_pool: Vec<JValue>,
    string_pool: Vec<String>,
    fallback_exprs: Vec<CompiledExpr>,
    sub_programs: Vec<BytecodeProgram>,
) -> Option<BytecodeProgram> {
    let n = instrs.len();
    let mut out: Vec<Instr> = Vec::with_capacity(n);

    // First pass: build remap[old_ip] → new_ip for jump-target patching.
    // For each peephole rule that folds/removes instructions, both consumed
    // instructions must map to the same new_ip in the output.
    let mut remap = vec![0usize; n + 1];
    {
        let mut new_ip = 0usize;
        let mut i = 0usize;
        while i < n {
            match (&instrs[i], instrs.get(i + 1)) {
                // PushData + GetField → GetDataField (2 old instrs → 1 new)
                (Instr::PushData, Some(Instr::GetField(_))) => {
                    remap[i] = new_ip;
                    remap[i + 1] = new_ip; // GetField also maps to GetDataField's slot
                    new_ip += 1;
                    i += 2;
                }
                // GetVar + GetField → GetVarField (2 old instrs → 1 new)
                (Instr::GetVar(_), Some(Instr::GetField(_))) => {
                    remap[i] = new_ip;
                    remap[i + 1] = new_ip;
                    new_ip += 1;
                    i += 2;
                }
                // No-op unconditional jump (single instr removed).
                // Note: JumpIfFalsy(0) and JumpIfTruthy(0) pop TOS and validate
                // compiled_boolean, so they are NOT no-ops.
                (Instr::Jump(0), _) => {
                    remap[i] = new_ip;
                    // new_ip NOT incremented
                    i += 1;
                }
                _ => {
                    remap[i] = new_ip;
                    new_ip += 1;
                    i += 1;
                }
            }
        }
        remap[n] = new_ip; // sentinel: one past the end
    }

    // Second pass: emit transformed instructions.
    let mut i = 0usize;
    while i < n {
        match (&instrs[i], instrs.get(i + 1)) {
            // PushData + GetField → GetDataField
            (Instr::PushData, Some(Instr::GetField(fidx))) => {
                out.push(Instr::GetDataField(*fidx));
                i += 2;
                continue;
            }
            // GetVar + GetField → GetVarField
            (Instr::GetVar(vidx), Some(Instr::GetField(fidx))) => {
                out.push(Instr::GetVarField {
                    var_idx: *vidx,
                    field_idx: *fidx,
                });
                i += 2;
                continue;
            }
            // No-op unconditional jump
            (Instr::Jump(0), _) => {
                i += 1;
                continue;
            }
            _ => {}
        }

        // For jump instructions: remap the target using the remap table.
        let remap_offset = |i: usize, off: i32, new_src: usize| -> Option<i32> {
            let old_target = usize::try_from(i as isize + 1 + off as isize).ok()?;
            let new_target = *remap.get(old_target.min(n))?;
            i32::try_from(new_target as isize - new_src as isize - 1).ok()
        };
        let patched = match &instrs[i] {
            Instr::Jump(off) => Instr::Jump(remap_offset(i, *off, out.len())?),
            Instr::JumpIfFalsy(off) => Instr::JumpIfFalsy(remap_offset(i, *off, out.len())?),
            Instr::JumpIfTruthy(off) => Instr::JumpIfTruthy(remap_offset(i, *off, out.len())?),
            Instr::JumpIfUndef(off) => Instr::JumpIfUndef(remap_offset(i, *off, out.len())?),
            other => other.clone(),
        };
        out.push(patched);
        i += 1;
    }

    let shape_cache = BytecodeProgram::alloc_shape_cache(out.len());
    Some(BytecodeProgram {
        instrs: out,
        const_pool,
        string_pool,
        shape_cache,
        fallback_exprs,
        sub_programs,
    })
}
