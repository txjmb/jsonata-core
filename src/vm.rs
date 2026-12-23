//! Bytecode VM for JSONata compiled expressions.
//!
//! This is the primary production evaluate path: `expression::run_compiled`
//! dispatches here for the public Rust `Expression` API, the Python wheel
//! (`lib.rs::run_eval`), and the C ABI (`capi.rs`); the `_bench` facade
//! drives it directly.
//!
//! A `BytecodeProgram` is produced by `crate::compiler::BytecodeCompiler` from a
//! `CompiledExpr` tree.  Running a program involves the `Vm` struct which walks
//! the flat `instrs` vector sequentially, using a small operand stack.
//!
//! Why flat bytecode vs the tree-based `CompiledExpr`?
//! - The instruction slice is one contiguous allocation; pointer-based trees cause cache misses
//!   every time we recurse into a `Box<CompiledExpr>`.
//! - An iterative `match instrs[ip]` loop is branch-predictor-friendly.
//! - Inline shape caches (per-`GetField` `Cell`) amortise IndexMap hash lookups to O(1)
//!   positional access on subsequent hits.

use std::cell::Cell;
use std::collections::HashMap;

use crate::evaluator::{
    append_array_element, check_loop_timeout, check_sequence_length, eval_compiled, object_context,
    predicate_index_match, reject_infinite, CompiledExpr, EvaluatorError, EvaluatorOptions,
};
use crate::value::JValue;

// ---------------------------------------------------------------------------
// Instruction set
// ---------------------------------------------------------------------------

/// A single bytecode instruction.
#[derive(Debug, Clone)]
pub(crate) enum Instr {
    // ── Constants ────────────────────────────────────────────────────────
    /// Push `const_pool[idx]` onto the stack.
    PushConst(u16),

    /// Push `JValue::Undefined`.
    PushUndefined,

    // ── Data access ──────────────────────────────────────────────────────
    /// Push the current context value (`$`).
    PushData,
    /// Pop TOS, push the field named `string_pool[idx]` of that value.
    /// Uses the inline shape cache at `shape_cache[ip]`.
    GetField(u16),
    /// Like `GetField` but operates directly on the context (`$`), skipping a push.
    /// The first step of a bare path treats a top-level array as one item.
    GetDataField(u16),
    /// The first step of a `$.x...` path: `x` of each item of an array
    /// context, the top-level one included.
    GetDataItemsField(u16),
    /// Push the variable `string_pool[idx]` from the `vars` map.
    GetVar(u16),

    // ── Arithmetic ───────────────────────────────────────────────────────
    Add,
    Sub,
    Mul,
    Div,
    Mod,

    // ── Comparison ───────────────────────────────────────────────────────
    CmpEq,
    CmpNe,
    CmpLt,
    CmpLe,
    CmpGt,
    CmpGe,

    // ── Logical / string ─────────────────────────────────────────────────
    Not,
    Negate,
    Concat,

    // ── Control flow (relative signed offsets from instruction AFTER jump) ──
    /// Unconditional jump by `offset`.
    Jump(i32),
    /// Jump by `offset` if TOS is falsy (pops TOS).
    JumpIfFalsy(i32),
    /// Jump by `offset` if TOS is truthy (pops TOS).
    JumpIfTruthy(i32),
    /// Jump by `offset` if TOS is Undefined (does NOT pop TOS).
    JumpIfUndef(i32),
    /// Pop and discard TOS.
    Pop,

    // ── Construction ────────────────────────────────────────────────────
    /// Pop `n` values from the stack (last pushed = last element); build an array.
    /// Undefined elements are skipped; Array elements are flattened one level
    /// (implements is_nested=false semantics from JSONata array constructors).
    MakeArray(u16),
    /// Pop `n` (string key, value) pairs and push an object.
    MakeObject(u16),
    /// Run sub-program `idx`, an object constructor's body ending in
    /// `MakeObject`, over the constructor's context (`object_context`), and
    /// push the object.
    ConstructObject(u16),

    // ── Builtins ─────────────────────────────────────────────────────────
    /// Call the builtin named `string_pool[name_idx]` with `arg_count` stack args.
    /// Pops args (first pushed = first arg), pushes result.
    CallBuiltin {
        name_idx: u16,
        arg_count: u8,
    },

    // ── Array filtering ──────────────────────────────────────────────────
    /// Fused single-step filtered field path `field[predicate]`: looks up
    /// `string_pool[field_idx]` on `data` (per-item when `data` is a
    /// non-`outer_wrapper` array) and filters each result with
    /// `sub_programs[pred_idx]` following jsonata-js `evaluateFilter`
    /// (numeric / numeric-array selects by position; anything else by
    /// truthiness), reusing a single sub-stack.
    FilterByBytecode(u16, u16),

    // ── Fallback ─────────────────────────────────────────────────────────
    /// Evaluate `fallback_exprs[idx]` via `eval_compiled` (tree-IR fallback).
    /// Used for `CompiledExpr` variants too complex to lower to flat bytecode.
    EvalFallback(u16),

    // ── Misc ─────────────────────────────────────────────────────────────
    /// Sentinel — terminates execution and returns TOS.
    Return,
}

// ---------------------------------------------------------------------------
// Program
// ---------------------------------------------------------------------------

/// A compiled, self-contained bytecode program.
///
/// Produced by `BytecodeCompiler::compile` and evaluated by `Vm::run`.
#[derive(Debug, Clone)]
pub(crate) struct BytecodeProgram {
    pub instrs: Box<[Instr]>,
    /// Constant value pool (string literals, numbers, booleans, null).
    pub const_pool: Vec<JValue>,
    /// String interning pool (field names, variable names, builtin names).
    pub string_pool: Vec<String>,
    /// Per-`GetField`/`GetDataField`/`FilterByBytecode` inline
    /// shape cache. One slot per instruction (indexed by `ip`); `None` =
    /// cold/polymorphic. `Cell` makes `BytecodeProgram: !Sync` so single-thread
    /// interior mutability needs no lock.
    pub shape_cache: Vec<Cell<Option<usize>>>,
    /// Fallback `CompiledExpr` pool for `EvalFallback` instructions.
    /// Contains expressions too complex to lower to flat bytecode.
    pub fallback_exprs: Vec<CompiledExpr>,
    /// Sub-programs for `FilterByBytecode` and `ConstructObject` instructions.
    pub sub_programs: Vec<BytecodeProgram>,
}

impl BytecodeProgram {
    /// Allocate an uninitialized shape cache matching `instrs.len()`.
    pub(crate) fn alloc_shape_cache(n: usize) -> Vec<Cell<Option<usize>>> {
        (0..n).map(|_| Cell::new(None)).collect()
    }
}

// ---------------------------------------------------------------------------
// Virtual machine
// ---------------------------------------------------------------------------

/// Stack-based evaluator for a `BytecodeProgram`.
pub(crate) struct Vm<'prog> {
    prog: &'prog BytecodeProgram,
    /// Operand stack.
    stack: Vec<JValue>,
    options: EvaluatorOptions,
}

impl<'prog> Vm<'prog> {
    /// Construct a `Vm` with guardrail options (timeout, cancellation, and
    /// sequence-length; recursive sub-programs and nested array field lookups
    /// grow the stack via `value::with_stack`, and self-recursive user lambdas
    /// never compile to bytecode).
    pub(crate) fn with_options(prog: &'prog BytecodeProgram, options: EvaluatorOptions) -> Self {
        Vm {
            prog,
            stack: Vec::with_capacity(16),
            options,
        }
    }

    /// Run the program against `data` with optional variable bindings.
    #[inline]
    pub(crate) fn run(
        &mut self,
        data: &JValue,
        vars: Option<&HashMap<&str, &JValue>>,
    ) -> Result<JValue, EvaluatorError> {
        crate::evaluator::check_cancelled(&self.options)?;
        let data = &data.clone().into_outer_wrapper();
        let start_time = if self.options.timeout_ms.is_some() {
            Some(std::time::Instant::now())
        } else {
            None
        };
        let _regex_interrupt =
            crate::functions::string::RegexInterruptScope::enter(&self.options, start_time);
        let result = run_inner(
            self.prog,
            data,
            vars,
            &mut self.stack,
            &self.options,
            start_time,
        )?;
        check_loop_timeout(&self.options, start_time)?;
        Ok(result)
    }
}

// ---------------------------------------------------------------------------
// Core interpreter loop (free function so FilterByBytecode can recurse into it)
// ---------------------------------------------------------------------------

fn run_inner(
    prog: &BytecodeProgram,
    data: &JValue,
    vars: Option<&HashMap<&str, &JValue>>,
    stack: &mut Vec<JValue>,
    options: &EvaluatorOptions,
    start_time: Option<std::time::Instant>,
) -> Result<JValue, EvaluatorError> {
    use crate::builtins::dispatch_pure;
    use crate::evaluator::{
        compiled_arithmetic, compiled_boolean, compiled_concat, compiled_equal, compiled_is_truthy,
        compiled_not_equal, compiled_ordered_cmp, CompiledArithOp,
    };

    let instrs = &prog.instrs;
    let const_pool = &prog.const_pool;
    let string_pool = &prog.string_pool;
    let shape_cache = &prog.shape_cache;
    let fallback_exprs = &prog.fallback_exprs;
    let sub_programs = &prog.sub_programs;

    let mut ip: usize = 0;
    let mut tick: u32 = 0;

    loop {
        if (tick & 0xFF) == 0 && (options.cancel.is_some() || start_time.is_some()) {
            check_loop_timeout(options, start_time)?;
        }
        tick = tick.wrapping_add(1);

        // SAFETY: BytecodeCompiler guarantees well-formed programs
        // (each jump lands on a valid instruction, last instr is Return).
        match &instrs[ip] {
            Instr::PushConst(idx) => {
                stack.push(const_pool[*idx as usize].clone());
                ip += 1;
            }
            Instr::PushUndefined => {
                stack.push(JValue::Undefined);
                ip += 1;
            }
            Instr::PushData => {
                stack.push(data.bare());
                ip += 1;
            }
            Instr::GetField(idx) => {
                let val = stack.pop().unwrap_or(JValue::Undefined);
                let field = &string_pool[*idx as usize];
                stack.push(get_field_cached(
                    &val,
                    field,
                    &shape_cache[ip],
                    options,
                    start_time,
                    true,
                )?);
                ip += 1;
            }
            Instr::GetDataField(idx) => {
                let field = &string_pool[*idx as usize];
                let per_item = !matches!(data, JValue::Array(arr) if arr.outer_wrapper);
                stack.push(get_field_cached(
                    data,
                    field,
                    &shape_cache[ip],
                    options,
                    start_time,
                    per_item,
                )?);
                ip += 1;
            }
            Instr::GetDataItemsField(idx) => {
                let field = &string_pool[*idx as usize];
                stack.push(get_field_cached(
                    data,
                    field,
                    &shape_cache[ip],
                    options,
                    start_time,
                    true,
                )?);
                ip += 1;
            }
            Instr::GetVar(idx) => {
                let name = &string_pool[*idx as usize];
                let v = match vars {
                    Some(m) => m.get(name.as_str()).copied().cloned(),
                    None => None,
                }
                .unwrap_or(JValue::Undefined);
                stack.push(v);
                ip += 1;
            }

            // ── Arithmetic ───────────────────────────────────────────
            Instr::Add => {
                let rhs = stack.pop().unwrap_or(JValue::Undefined);
                let lhs = stack.pop().unwrap_or(JValue::Undefined);
                stack.push(compiled_arithmetic(CompiledArithOp::Add, &lhs, &rhs)?);
                ip += 1;
            }
            Instr::Sub => {
                let rhs = stack.pop().unwrap_or(JValue::Undefined);
                let lhs = stack.pop().unwrap_or(JValue::Undefined);
                stack.push(compiled_arithmetic(CompiledArithOp::Sub, &lhs, &rhs)?);
                ip += 1;
            }
            Instr::Mul => {
                let rhs = stack.pop().unwrap_or(JValue::Undefined);
                let lhs = stack.pop().unwrap_or(JValue::Undefined);
                stack.push(compiled_arithmetic(CompiledArithOp::Mul, &lhs, &rhs)?);
                ip += 1;
            }
            Instr::Div => {
                let rhs = stack.pop().unwrap_or(JValue::Undefined);
                let lhs = stack.pop().unwrap_or(JValue::Undefined);
                stack.push(compiled_arithmetic(CompiledArithOp::Div, &lhs, &rhs)?);
                ip += 1;
            }
            Instr::Mod => {
                let rhs = stack.pop().unwrap_or(JValue::Undefined);
                let lhs = stack.pop().unwrap_or(JValue::Undefined);
                stack.push(compiled_arithmetic(CompiledArithOp::Mod, &lhs, &rhs)?);
                ip += 1;
            }

            // ── Comparison ───────────────────────────────────────────
            Instr::CmpEq => {
                let rhs = stack.pop().unwrap_or(JValue::Undefined);
                let lhs = stack.pop().unwrap_or(JValue::Undefined);
                stack.push(compiled_equal(&lhs, &rhs)?);
                ip += 1;
            }
            Instr::CmpNe => {
                let rhs = stack.pop().unwrap_or(JValue::Undefined);
                let lhs = stack.pop().unwrap_or(JValue::Undefined);
                stack.push(compiled_not_equal(&lhs, &rhs)?);
                ip += 1;
            }
            Instr::CmpLt => {
                let rhs = stack.pop().unwrap_or(JValue::Undefined);
                let lhs = stack.pop().unwrap_or(JValue::Undefined);
                stack.push(compiled_ordered_cmp(
                    &lhs,
                    &rhs,
                    "<",
                    |a, b| a < b,
                    |a, b| a < b,
                )?);
                ip += 1;
            }
            Instr::CmpLe => {
                let rhs = stack.pop().unwrap_or(JValue::Undefined);
                let lhs = stack.pop().unwrap_or(JValue::Undefined);
                stack.push(compiled_ordered_cmp(
                    &lhs,
                    &rhs,
                    "<=",
                    |a, b| a <= b,
                    |a, b| a <= b,
                )?);
                ip += 1;
            }
            Instr::CmpGt => {
                let rhs = stack.pop().unwrap_or(JValue::Undefined);
                let lhs = stack.pop().unwrap_or(JValue::Undefined);
                stack.push(compiled_ordered_cmp(
                    &lhs,
                    &rhs,
                    ">",
                    |a, b| a > b,
                    |a, b| a > b,
                )?);
                ip += 1;
            }
            Instr::CmpGe => {
                let rhs = stack.pop().unwrap_or(JValue::Undefined);
                let lhs = stack.pop().unwrap_or(JValue::Undefined);
                stack.push(compiled_ordered_cmp(
                    &lhs,
                    &rhs,
                    ">=",
                    |a, b| a >= b,
                    |a, b| a >= b,
                )?);
                ip += 1;
            }

            // ── Logical / string ─────────────────────────────────────
            Instr::Not => {
                let val = stack.pop().unwrap_or(JValue::Undefined);
                stack.push(JValue::Bool(!compiled_boolean(&val)?));
                ip += 1;
            }
            Instr::Negate => {
                let val = stack.pop().unwrap_or(JValue::Undefined);
                match val {
                    JValue::Number(n) => stack.push(JValue::Number(-n)),
                    JValue::Undefined => stack.push(JValue::Undefined),
                    _ => {
                        return Err(EvaluatorError::TypeError(
                            "D1002: Cannot negate non-number value".to_string(),
                        ))
                    }
                }
                ip += 1;
            }
            Instr::Concat => {
                let rhs = stack.pop().unwrap_or(JValue::Undefined);
                let lhs = stack.pop().unwrap_or(JValue::Undefined);
                stack.push(compiled_concat(lhs, rhs)?);
                ip += 1;
            }

            // ── Control flow ─────────────────────────────────────────
            Instr::Jump(offset) => {
                ip = (ip as isize + 1 + *offset as isize) as usize;
            }
            Instr::JumpIfFalsy(offset) => {
                let val = stack.pop().unwrap_or(JValue::Undefined);
                if !compiled_boolean(&val)? {
                    ip = (ip as isize + 1 + *offset as isize) as usize;
                } else {
                    ip += 1;
                }
            }
            Instr::JumpIfTruthy(offset) => {
                let val = stack.pop().unwrap_or(JValue::Undefined);
                if compiled_boolean(&val)? {
                    ip = (ip as isize + 1 + *offset as isize) as usize;
                } else {
                    ip += 1;
                }
            }
            Instr::JumpIfUndef(offset) => {
                // Peek (do not pop): jump if TOS is Undefined, keep TOS otherwise
                let is_undef = stack.last().is_none_or(|v| v.is_undefined());
                if is_undef {
                    ip = (ip as isize + 1 + *offset as isize) as usize;
                } else {
                    ip += 1;
                }
            }
            Instr::Pop => {
                stack.pop();
                ip += 1;
            }

            // ── Construction ─────────────────────────────────────────
            Instr::MakeArray(n) => {
                let n = *n as usize;
                let start = stack.len().saturating_sub(n);
                // Explicitly nested constructors use EvalFallback.
                let cap = options.max_sequence_length.unwrap_or(n);
                let mut elems = Vec::with_capacity(n.min(cap));
                for value in stack.drain(start..) {
                    append_array_element(&mut elems, value, false, options)?;
                }
                stack.push(JValue::array(elems));
                ip += 1;
            }
            Instr::MakeObject(n) => {
                let n = *n as usize;
                let start = stack.len().saturating_sub(n * 2);
                let mut obj = indexmap::IndexMap::with_capacity(n);
                {
                    let mut iter = stack.drain(start..);
                    while let (Some(k), Some(val)) = (iter.next(), iter.next()) {
                        if let JValue::String(key) = k {
                            if !val.is_undefined() {
                                obj.insert(key.to_string(), val);
                            }
                        }
                    }
                }
                stack.push(JValue::object(obj));
                ip += 1;
            }
            Instr::ConstructObject(idx) => {
                // The body leaves the stack as it found it but for the
                // object it pushes, which `run_inner` pops and returns.
                let context = object_context(data);
                let object = crate::value::with_stack(|| {
                    run_inner(
                        &sub_programs[*idx as usize],
                        &context,
                        vars,
                        stack,
                        options,
                        start_time,
                    )
                })?;
                stack.push(object);
                ip += 1;
            }

            // ── Builtins ─────────────────────────────────────────────
            Instr::CallBuiltin {
                name_idx,
                arg_count,
            } => {
                let name = &string_pool[*name_idx as usize];
                let n = *arg_count as usize;
                let start = stack.len().saturating_sub(n);
                let out = dispatch_pure(name, &stack[start..], data, options, start_time)?
                    .unwrap_sequence();
                check_loop_timeout(options, start_time)?;
                stack.truncate(start);
                stack.push(out);
                ip += 1;
            }

            // ── Array filtering ─────────────────────────────────────
            Instr::FilterByBytecode(field_idx, pred_idx) => {
                let field = &string_pool[*field_idx as usize];
                let sub_prog = &sub_programs[*pred_idx as usize];
                let mut sub_stack: Vec<JValue> = Vec::with_capacity(8);

                let filter_one = |src: JValue,
                                  sub_stack: &mut Vec<JValue>|
                 -> Result<JValue, EvaluatorError> {
                    match src {
                        JValue::Array(arr) => {
                            let cap = match options.max_sequence_length {
                                Some(max) => arr.len().min(max),
                                None => arr.len(),
                            };
                            let mut kept: Vec<JValue> = Vec::with_capacity(cap);
                            let len = arr.len();
                            for (index, item) in arr.iter().enumerate() {
                                check_loop_timeout(options, start_time)?;
                                let test = crate::value::with_stack(|| {
                                    run_inner(sub_prog, item, vars, sub_stack, options, start_time)
                                })?;
                                let repeats = match predicate_index_match(
                                    reject_infinite(&test)?,
                                    index,
                                    len,
                                ) {
                                    Some(n) => n,
                                    None => usize::from(compiled_is_truthy(&test)),
                                };
                                if repeats > 0 {
                                    check_sequence_length(
                                        kept.len().saturating_add(repeats),
                                        options,
                                    )?;
                                    for _ in 0..repeats {
                                        kept.push(item.clone());
                                    }
                                }
                            }
                            Ok(match kept.len() {
                                0 => JValue::Undefined,
                                1 => kept.pop().unwrap(),
                                _ => JValue::sequence(kept),
                            })
                        }
                        JValue::Undefined => Ok(JValue::Undefined),
                        other => {
                            check_loop_timeout(options, start_time)?;
                            // A non-array is a singleton sequence: index 0, length 1.
                            let test = crate::value::with_stack(|| {
                                run_inner(sub_prog, &other, vars, sub_stack, options, start_time)
                            })?;
                            let repeats = match predicate_index_match(reject_infinite(&test)?, 0, 1)
                            {
                                Some(n) => n,
                                None => usize::from(compiled_is_truthy(&test)),
                            };
                            if repeats > 0 {
                                check_sequence_length(repeats, options)?;
                            }
                            Ok(if repeats > 1 {
                                JValue::sequence(vec![other; repeats])
                            } else if repeats == 1 {
                                other
                            } else {
                                JValue::Undefined
                            })
                        }
                    }
                };

                let result = if let JValue::Array(arr) = data {
                    if !arr.outer_wrapper {
                        // Non-outer_wrapper array context (e.g. inside an object
                        // constructor over an array): filter each item's field
                        // individually, then combine with the per-item step rule,
                        // matching `compiled_eval_field_path` and jsonata-js.
                        project_items(arr, true, options, start_time, |item| {
                            let value = get_field_cached(
                                item,
                                field,
                                &shape_cache[ip],
                                options,
                                start_time,
                                false,
                            )?;
                            if value.is_undefined() {
                                return Ok(JValue::Undefined);
                            }
                            filter_one(value, &mut sub_stack)
                        })?
                    } else {
                        let src = get_field_cached(
                            data,
                            field,
                            &shape_cache[ip],
                            options,
                            start_time,
                            false,
                        )?;
                        filter_one(src, &mut sub_stack)?
                    }
                } else {
                    let src =
                        get_field_cached(data, field, &shape_cache[ip], options, start_time, true)?;
                    filter_one(src, &mut sub_stack)?
                };
                stack.push(result);
                ip += 1;
            }

            // ── Fallback ─────────────────────────────────────────────
            Instr::EvalFallback(idx) => {
                let expr = &fallback_exprs[*idx as usize];
                let out = eval_compiled(expr, data, vars, options, start_time)?;
                check_loop_timeout(options, start_time)?;
                stack.push(out);
                ip += 1;
            }

            Instr::Return => {
                break;
            }
        }
    }

    // jsonata-js's generic unwrap of the expression's value.
    Ok(stack.pop().unwrap_or(JValue::Undefined).unwrap_sequence())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

#[inline(always)]
fn push_projected_unbounded(
    results: &mut Vec<JValue>,
    flat: &mut bool,
    per_item: bool,
    value: JValue,
) {
    match value {
        JValue::Array(inner) if !(per_item && inner.cons) => {
            *flat = false;
            results.extend(inner.iter().cloned());
        }
        other => results.push(other),
    }
}

#[inline(always)]
fn push_projected_bounded(
    results: &mut Vec<JValue>,
    flat: &mut bool,
    length: &mut usize,
    limit: usize,
    per_item: bool,
    value: JValue,
) {
    match value {
        JValue::Array(inner) if !(per_item && inner.cons) => {
            *length = length.saturating_add(inner.len());
            if *length <= limit {
                *flat = false;
                results.extend(inner.iter().cloned());
            }
        }
        other => {
            *length = length.saturating_add(1);
            if *length <= limit {
                results.push(other);
            }
        }
    }
}

/// Collect a field step directly into its output. If a plain array is
/// the only defined field, a per-item step returns it unchanged.
#[inline]
fn project_items(
    items: &[JValue],
    per_item: bool,
    options: &EvaluatorOptions,
    start_time: Option<std::time::Instant>,
    mut project: impl FnMut(&JValue) -> Result<JValue, EvaluatorError>,
) -> Result<JValue, EvaluatorError> {
    let check_timeout = options.cancel.is_some() || start_time.is_some();
    let mut iter = items.iter();

    // 1. Find the first defined projection without allocating.
    let first_val = loop {
        let Some(item) = iter.next() else {
            return Ok(JValue::Undefined);
        };
        if check_timeout {
            check_loop_timeout(options, start_time)?;
        }
        let value = project(item)?;
        if !value.is_undefined() {
            break value;
        }
    };

    // 2. If `per_item` and the first defined value is a plain (non-sequence)
    //    array, wait for a second defined value before committing to flattening;
    //    if no other item defines the field, return that plain array unchanged.
    let second_val = if per_item && matches!(&first_val, JValue::Array(a) if !a.sequence) {
        loop {
            let Some(item) = iter.next() else {
                if let JValue::Array(array) = first_val {
                    check_sequence_length(array.len(), options)?;
                    return Ok(JValue::Array(array));
                }
                unreachable!();
            };
            if check_timeout {
                check_loop_timeout(options, start_time)?;
            }
            let value = project(item)?;
            if !value.is_undefined() {
                break Some(value);
            }
        }
    } else {
        None
    };

    // Grow `results` naturally rather than reserving `items.len()` on the first
    // hit so sparse projections (e.g. 1% present) don't allocate an input-sized
    // buffer.
    let mut results = Vec::new();
    let mut flat = true;

    // 3. Steady-state loop (no `first` or `pending` branches).
    if let Some(limit) = options.max_sequence_length {
        // Retain only values that fit. Defer D2015 until all lookups have
        // run so a later conversion or predicate error still takes priority.
        let mut length = 0usize;
        push_projected_bounded(
            &mut results,
            &mut flat,
            &mut length,
            limit,
            per_item,
            first_val,
        );
        if let Some(second) = second_val {
            push_projected_bounded(
                &mut results,
                &mut flat,
                &mut length,
                limit,
                per_item,
                second,
            );
        }
        for item in iter {
            if check_timeout {
                check_loop_timeout(options, start_time)?;
            }
            let value = project(item)?;
            if !value.is_undefined() {
                push_projected_bounded(
                    &mut results,
                    &mut flat,
                    &mut length,
                    limit,
                    per_item,
                    value,
                );
            }
        }
        check_sequence_length(length, options)?;
    } else {
        push_projected_unbounded(&mut results, &mut flat, per_item, first_val);
        if let Some(second) = second_val {
            push_projected_unbounded(&mut results, &mut flat, per_item, second);
        }
        for item in iter {
            if check_timeout {
                check_loop_timeout(options, start_time)?;
            }
            let value = project(item)?;
            if !value.is_undefined() {
                push_projected_unbounded(&mut results, &mut flat, per_item, value);
            }
        }
    }

    Ok(match results.len() {
        0 => JValue::Undefined,
        1 => results.pop().unwrap(),
        _ => JValue::sequence_flat(results, flat),
    })
}

/// Field access with inline shape cache.
///
/// On a cold access, looks up `field` in `obj` normally.
/// On objects with IndexMap storage, caches the positional index so subsequent
/// accesses (for the same object schema) are O(1) positional lookups.
///
/// Over an array, `field` is looked up in each item. With `per_item` set this
/// is jsonata-js `evaluateStep` for a field step: when exactly one item has
/// the field and its value is an array but not a sequence, that array is the
/// result as is (the last-step rule; mid-path it makes no difference, since
/// the next step maps over the array either way), and otherwise the values
/// are flattened one level, constructed arrays excepted. Without it, this is
/// jsonata-js `lookup`, which flattens every value: the rule for nested
/// arrays and for the top-level input. A one-item result is unwrapped here
/// rather than at the end of the path, which gives the same answer: the next
/// step maps over an item and over a one-item sequence alike.
#[inline]
fn get_field_cached(
    val: &JValue,
    field: &str,
    cache: &Cell<Option<usize>>,
    options: &EvaluatorOptions,
    start_time: Option<std::time::Instant>,
    per_item: bool,
) -> Result<JValue, EvaluatorError> {
    match val {
        JValue::Object(obj) => {
            // Try cached positional index first
            if let Some(idx) = cache.get() {
                if let Some(v) = obj.get_index(idx) {
                    if v.0 == field {
                        return Ok(v.1.clone());
                    }
                    // Cache miss (schema changed) — fall through
                }
            }
            // Cold path: single hash lookup retrieving both index and value.
            if let Some((idx, _, v)) = obj.get_full(field) {
                cache.set(Some(idx));
                Ok(v.clone())
            } else {
                Ok(JValue::Undefined)
            }
        }
        #[cfg(feature = "python")]
        JValue::LazyPyDict(lazy) => Ok(lazy.get_field(field)?),
        JValue::Array(arr) => crate::value::with_stack(|| {
            // An array of Python dicts: attach and build the key once for
            // the whole array instead of once per dict. A short array reads
            // per dict, through the per-evaluation key cache.
            #[cfg(feature = "python")]
            if arr.len() >= 8 && matches!(arr.first(), Some(JValue::LazyPyDict(_))) {
                return crate::lazy::with_field_key(field, |py, py_key| {
                    project_items(arr, per_item, options, start_time, |item| match item {
                        JValue::LazyPyDict(lazy) => Ok(lazy.get_field_with_key(py, field, py_key)?),
                        _ => get_field_cached(item, field, cache, options, start_time, false),
                    })
                });
            }
            project_items(arr, per_item, options, start_time, |item| {
                get_field_cached(item, field, cache, options, start_time, false)
            })
        }),
        _ => Ok(JValue::Undefined),
    }
}

// ---------------------------------------------------------------------------
// Task 9: direct VM-path guardrail tests
//
// These live in-crate (rather than in `tests/integration_test.rs`) because
// `Vm`, `Vm::with_options`, `try_compile_expr`, and `BytecodeCompiler::compile`
// are all `pub(crate)` and not reachable from an external test crate, and the
// only external hook (`_bench` facade in `src/lib.rs`, gated on `--features
// bench`) hardcodes `EvaluatorOptions::default()` — extending it is Task 10's
// territory. Constructing the pipeline directly here proves `FilterByBytecode`
// itself (not `eval_compiled_inner`, which Task 8 already covers) enforces
// D2015/D1012 once `EvaluatorOptions` reaches it.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::BytecodeCompiler;
    use crate::evaluator::try_compile_expr;
    use crate::parser::parse;

    #[test]
    fn field_paths_use_final_jump_targets() {
        let ast = parse("flag ? user.name : $.fallback").unwrap();
        let prog = BytecodeCompiler::compile(&try_compile_expr(&ast).unwrap()).unwrap();
        assert!(matches!(
            prog.instrs.as_ref(),
            [
                Instr::GetDataField(_),
                Instr::JumpIfFalsy(3),
                Instr::GetDataField(_),
                Instr::GetField(_),
                Instr::Jump(1),
                Instr::GetDataItemsField(_),
                Instr::Return
            ]
        ));
        assert_eq!(prog.shape_cache.len(), prog.instrs.len());
        for (flag, expected) in [(true, "Ada"), (false, "B")] {
            let data = serde_json::json!({
                "flag": flag, "user": {"name": "Ada"}, "fallback": "B"
            })
            .into();
            let actual = Vm::with_options(&prog, EvaluatorOptions::default())
                .run(&data, None)
                .unwrap();
            assert_eq!(actual, JValue::string(expected));
        }
    }

    #[test]
    fn projection_distinguishes_step_arrays_from_lookup_arrays() {
        let items = [JValue::cons(vec![JValue::Null]), JValue::Number(2.0)];
        let options = EvaluatorOptions::default();
        let project =
            |per_item| project_items(&items, per_item, &options, None, |v| Ok(v.clone())).unwrap();
        assert_eq!(project(true), JValue::sequence(items.to_vec()));
        let flat = JValue::sequence(vec![JValue::Null, items[1].clone()]);
        assert_eq!(project(false), flat);
    }

    #[test]
    fn projection_checks_single_and_flattened_lengths() {
        let options = EvaluatorOptions {
            max_sequence_length: Some(1),
            ..Default::default()
        };
        let one = JValue::array(vec![JValue::Null]);
        let two = JValue::array(vec![JValue::Null, JValue::Null]);
        for items in [vec![two], vec![one.clone(), one]] {
            let err = project_items(&items, true, &options, None, |v| Ok(v.clone())).unwrap_err();
            assert!(err.to_string().contains("D2015"));
        }
    }

    /// Compile `expr_src` and assert it produced at least one
    /// `Instr::FilterByBytecode` — guards against the test silently exercising
    /// `EvalFallback` instead (which would test nothing about this file).
    fn compile_and_assert_uses_filter_by_bytecode(expr_src: &str) -> BytecodeProgram {
        let ast = parse(expr_src).expect("parse");
        let compiled = try_compile_expr(&ast).unwrap_or_else(|| {
            panic!("expected `{expr_src}` to compile to a CompiledExpr, got None")
        });
        let prog = BytecodeCompiler::compile(&compiled).expect("compile to bytecode");
        assert!(
            prog.instrs
                .iter()
                .any(|i| matches!(i, Instr::FilterByBytecode(..))),
            "expected `{expr_src}` to compile to Instr::FilterByBytecode, got: {:?}",
            prog.instrs
        );
        prog
    }

    #[test]
    fn test_filter_by_bytecode_raises_d2015() {
        let data: JValue = serde_json::json!({
            "items": (0..1000).collect::<Vec<i32>>()
        })
        .into();
        let prog = compile_and_assert_uses_filter_by_bytecode("items[$ >= 0]");
        let options = EvaluatorOptions {
            max_sequence_length: Some(10),
            ..Default::default()
        };
        let err = Vm::with_options(&prog, options)
            .run(&data, None)
            .expect_err("expected D2015");
        assert!(err.to_string().contains("D2015"), "got: {err}");
    }

    /// Boundary check: `max_sequence_length=0` must raise D2015 even when the
    /// filtered result is a single element, not just when it has 2+. Before this
    /// fix, the `1 => kept.pop().unwrap()` singleton-unwrap arm skipped the
    /// `check_sequence_length` call entirely, so a 1-element result silently
    /// bypassed a `sequence: 0` cap — inconsistent with the 2+ arm and with the
    /// range operator / `MapCall`, which already check unconditionally. Mirrors
    /// upstream: a single-element push against `sequence: 0` still throws there
    /// too, since `0 + 1 > 0`.
    #[test]
    fn test_filter_by_bytecode_raises_d2015_at_zero_with_single_result() {
        let data: JValue = serde_json::json!({
            "items": [1, 2, 3]
        })
        .into();
        // Only one item matches `$ = 2`, so `kept.len() == 1` at the point the
        // guardrail must fire.
        let prog = compile_and_assert_uses_filter_by_bytecode("items[$ = 2]");
        let options = EvaluatorOptions {
            max_sequence_length: Some(0),
            ..Default::default()
        };
        let err = Vm::with_options(&prog, options)
            .run(&data, None)
            .expect_err("expected D2015 for a single-element result against sequence: 0");
        assert!(err.to_string().contains("D2015"), "got: {err}");
    }

    #[test]
    fn test_filter_by_bytecode_unlimited_options_does_not_raise() {
        let data: JValue = serde_json::json!({
            "items": (0..1000).collect::<Vec<i32>>()
        })
        .into();
        let prog = compile_and_assert_uses_filter_by_bytecode("items[$ >= 0]");
        // Default (unlimited) options must not raise — proves the guardrail is
        // opt-in and existing unlimited-usage behavior is unchanged.
        let result = Vm::with_options(&prog, EvaluatorOptions::default()).run(&data, None);
        assert!(result.is_ok(), "expected Ok, got: {result:?}");
    }

    #[test]
    fn test_filter_by_bytecode_raises_d1012_timeout() {
        let data: JValue = serde_json::json!({
            "items": (0..2_000_000).collect::<Vec<i32>>()
        })
        .into();
        let prog = compile_and_assert_uses_filter_by_bytecode("items[$ >= 0]");
        let options = EvaluatorOptions {
            timeout_ms: Some(0),
            ..Default::default()
        };
        let err = Vm::with_options(&prog, options)
            .run(&data, None)
            .expect_err("expected D1012");
        assert!(err.to_string().contains("D1012"), "got: {err}");
    }

    #[test]
    fn test_filter_by_bytecode_raises_u1003_when_cancelled() {
        let data: JValue = serde_json::json!({
            "items": (0..1000).collect::<Vec<i32>>()
        })
        .into();
        let prog = compile_and_assert_uses_filter_by_bytecode("items[$ >= 0]");
        let token = crate::evaluator::CancelToken::new();
        token.cancel();
        let options = EvaluatorOptions {
            cancel: Some(token),
            ..Default::default()
        };
        let err = Vm::with_options(&prog, options)
            .run(&data, None)
            .expect_err("expected U1003");
        assert!(err.to_string().contains("U1003"), "got: {err}");
    }
}
