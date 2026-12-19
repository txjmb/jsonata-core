// Built-in function implementations
// Mirrors functions.js from the reference implementation

#![allow(clippy::explicit_counter_loop)]
#![allow(clippy::approx_constant)]

use crate::value::{with_stack, JValue};
use indexmap::IndexMap;
use std::borrow::Cow;
use thiserror::Error;

/// Function errors
#[derive(Error, Debug)]
pub enum FunctionError {
    #[error("Argument error: {0}")]
    ArgumentError(String),

    #[error("Type error: {0}")]
    TypeError(String),

    #[error("Runtime error: {0}")]
    RuntimeError(String),

    /// Python→JValue conversion failed while comparing/materializing a lazy
    /// element (e.g. inside `$distinct`). Mirrors `EvaluatorError::PyConversionError`
    /// -- `impl From<FunctionError> for EvaluatorError` maps this specific
    /// variant to `EvaluatorError::PyConversionError` (surfacing as Python
    /// `TypeError` at the boundary) instead of the generic `EvaluationError`
    /// (`ValueError`) every other `FunctionError` variant collapses to.
    #[cfg(feature = "python")]
    #[error("Type error: {0}")]
    PyConversionError(String),
}

/// The index `Array.prototype.slice` uses for a start or end argument
/// (jsonata-js `sliceIndex`): truncated toward zero, counted back from the
/// end when negative, and clamped to `0..=length`. NaN stays NaN, as
/// `Math.min(NaN, length)` does in JS (Rust's `f64::min` would drop it).
fn slice_index(index: f64, length: f64) -> f64 {
    if index.is_nan() {
        return f64::NAN;
    }
    let index = index.trunc();
    if index < 0.0 {
        (length + index).max(0.0)
    } else {
        index.min(length)
    }
}

pub mod string {
    use super::*;
    use regex::Regex;
    use std::collections::HashMap;

    /// Helper to detect and extract regex from a JValue
    pub fn extract_regex(value: &JValue) -> Option<(String, String)> {
        match value {
            JValue::Regex { pattern, flags } => Some((pattern.to_string(), flags.to_string())),
            _ => None,
        }
    }

    /// A compiled JSONata regex. The `regex` crate runs everything it can, in
    /// linear time; look-around and backreferences, which JavaScript has and
    /// that crate refuses, go to `fancy_regex`, which backtracks. Both get
    /// the pattern as `js_regex` translates it from JavaScript's syntax.
    #[non_exhaustive]
    pub enum JsRegex {
        Linear(Regex),
        /// A pattern with `^` or `$` under the `m` flag. With the `R` flag
        /// the regex crate's `^` and `$` take `\r` and `\n` as line breaks,
        /// but not U+2028 or U+2029, and match neither between `\r` and
        /// `\n`, as JavaScript's do. Text holding U+2028 or U+2029 is
        /// searched with the backtracking translation, which spells them
        /// out, and so is text holding `\r\n` if the third field is set:
        /// only a match that can be empty or hold `\r` or `\n` can start or
        /// end between the two (see `can_meet_crlf`).
        LinearLines(Regex, fancy_regex::Regex, bool),
        /// shortcut: on both crates a group in a quantified group keeps
        /// what it matched in an earlier iteration, where JavaScript clears
        /// it each time, so `/((a)|b)+\2/` matches all of `"aba"`, not
        /// `"ab"`, and `/(?:(a)|b)+/` on `"ab"` sets the group; upgrade when
        /// a pattern needs the difference.
        Backtracking(fancy_regex::Regex),
    }

    /// The crate that searches a given text with a `JsRegex`.
    #[derive(Clone, Copy)]
    pub(crate) enum Engine<'r> {
        Linear(&'r Regex),
        Backtracking(&'r fancy_regex::Regex),
    }

    /// One match: byte range and the text of each group (`None` if unset).
    pub struct Found<'s> {
        pub start: usize,
        pub end: usize,
        pub groups: Vec<Option<&'s str>>,
    }

    /// Backtracking steps allowed for one search from one start position
    /// (`fancy-regex`'s default). A runaway pattern stops in tens of
    /// milliseconds; see `JsRegex::find_at` for long strings.
    const BACKTRACK_LIMIT: usize = 1_000_000;

    fn backtrack_error(e: fancy_regex::Error) -> FunctionError {
        FunctionError::RuntimeError(format!("Regular expression failed: {}", e))
    }

    fn found<'s>(caps: fancy_regex::Captures<'s, str>) -> Found<'s> {
        let whole = caps.get(0).expect("group 0 is the whole match");
        Found {
            start: whole.start(),
            end: whole.end(),
            groups: (1..caps.len())
                .map(|i| caps.get(i).map(|g| g.as_str()))
                .collect(),
        }
    }

    impl JsRegex {
        /// Whether the regex matches somewhere in `s`.
        pub fn is_match(&self, s: &str) -> Result<bool, FunctionError> {
            let s = crate::surrogate::to_code_units(s);
            match self.engine(&s) {
                Engine::Linear(re) => Ok(re.is_match(&s)),
                engine => Ok(engine.find_at(&s, 0, true)?.is_some()),
            }
        }

        /// The crate to search `s` with.
        pub(crate) fn engine(&self, s: &str) -> Engine<'_> {
            match self {
                JsRegex::Linear(re) => Engine::Linear(re),
                JsRegex::LinearLines(re, lines, crlf) => {
                    if s.contains(['\u{2028}', '\u{2029}']) || (*crlf && s.contains("\r\n")) {
                        Engine::Backtracking(lines)
                    } else {
                        Engine::Linear(re)
                    }
                }
                JsRegex::Backtracking(re) => Engine::Backtracking(re),
            }
        }

        /// The first match at or after byte `start`, with its groups unless
        /// `bounds_only`, which leaves `groups` empty on the linear path.
        /// `s` must hold each astral character as the stand-ins of its two
        /// code units (`crate::surrogate::to_code_units`), as the pattern is
        /// written for them; `RegexMatches` does that.
        pub fn find_at<'s>(
            &self,
            s: &'s str,
            start: usize,
            bounds_only: bool,
        ) -> Result<Option<Found<'s>>, FunctionError> {
            self.engine(s).find_at(s, start, bounds_only)
        }
    }

    impl Engine<'_> {
        fn find_at<'s>(
            self,
            s: &'s str,
            start: usize,
            bounds_only: bool,
        ) -> Result<Option<Found<'s>>, FunctionError> {
            match self {
                Engine::Linear(re) if bounds_only || re.captures_len() == 1 => {
                    // Without groups only the bounds are needed, which the
                    // regex finds faster than its captures.
                    Ok(re.find_at(s, start).map(|m| Found {
                        start: m.start(),
                        end: m.end(),
                        groups: Vec::new(),
                    }))
                }
                Engine::Linear(re) => Ok(re.captures_at(s, start).map(|caps| {
                    let whole = caps.get(0).expect("group 0 is the whole match");
                    Found {
                        start: whole.start(),
                        end: whole.end(),
                        groups: (1..caps.len())
                            .map(|i| caps.get(i).map(|g| g.as_str()))
                            .collect(),
                    }
                })),
                Engine::Backtracking(re) => {
                    check_regex_interrupt()?;
                    let found = match re.captures_from_pos(s, start) {
                        Ok(caps) => caps.map(found),
                        // The backtracking limit counts a whole search, so a
                        // long string can exhaust it with an ordinary pattern.
                        // Search again one start position at a time, each with
                        // the full limit, so only a pattern that runs away at
                        // one position fails, as it would hang in JavaScript.
                        Err(fancy_regex::Error::RuntimeError(
                            fancy_regex::RuntimeError::BacktrackLimitExceeded,
                        )) => Self::find_anchored(re, s, start)?,
                        Err(e) => return Err(backtrack_error(e)),
                    };
                    // A match must not start before the search does (as
                    // fancy-regex's `\K` could); `js_regex` never writes one.
                    if found.as_ref().is_some_and(|f| f.start < start) {
                        return Err(FunctionError::RuntimeError(
                            "Regular expression matched before its start".to_string(),
                        ));
                    }
                    Ok(found)
                }
            }
        }

        fn find_anchored<'s>(
            re: &fancy_regex::Regex,
            s: &'s str,
            start: usize,
        ) -> Result<Option<Found<'s>>, FunctionError> {
            let positions = s[start..]
                .char_indices()
                .map(|(i, _)| start + i)
                .chain(std::iter::once(s.len()));
            for position in positions {
                // The positions together can take a long time on a long
                // string (as in JavaScript), and no evaluator node runs in
                // between, so check the evaluation's timeout and cancel token
                // here.
                check_regex_interrupt()?;
                let input = fancy_regex::RegexInput::new(s)
                    .from_pos(position)
                    .anchored(true);
                if let Some(caps) = re.captures_input(input).map_err(backtrack_error)? {
                    return Ok(Some(found(caps)));
                }
            }
            Ok(None)
        }
    }

    /// What can stop a backtracking search part way: the running
    /// evaluation's cancel token and timeout deadline. A regex builtin has no
    /// evaluator options in reach, so an evaluation installs them for its
    /// length with `RegexInterruptScope`.
    #[derive(Clone, Default)]
    struct RegexInterrupt {
        /// The token of each evaluation in progress on this thread (an
        /// outer one and any nested in a host function), all of which stop
        /// the search.
        cancel: Vec<crate::evaluator::CancelToken>,
        /// The earliest deadline among them, with its `timeout_ms`.
        deadline: Option<(std::time::Instant, u64)>,
    }

    thread_local! {
        static REGEX_INTERRUPT: std::cell::RefCell<Option<RegexInterrupt>> =
            const { std::cell::RefCell::new(None) };
    }

    /// Makes an evaluation's cancel token and timeout reach the regex
    /// fallback until dropped. An evaluation nested in another (a host
    /// function evaluating an expression) adds its own to the enclosing
    /// one's, which is still running.
    pub(crate) struct RegexInterruptScope(Option<RegexInterrupt>);

    impl RegexInterruptScope {
        pub(crate) fn enter(
            options: &crate::evaluator::EvaluatorOptions,
            start_time: Option<std::time::Instant>,
        ) -> Option<Self> {
            let deadline = start_time
                .zip(options.timeout_ms)
                .map(|(start, timeout_ms)| {
                    (
                        start + std::time::Duration::from_millis(timeout_ms),
                        timeout_ms,
                    )
                });
            if options.cancel.is_none() && deadline.is_none() {
                return None;
            }
            let previous = REGEX_INTERRUPT.with(|i| i.borrow().clone());
            let mut interrupt = previous.clone().unwrap_or_default();
            interrupt.cancel.extend(options.cancel.clone());
            interrupt.deadline = match (interrupt.deadline, deadline) {
                (Some(outer), Some(own)) => Some(if own.0 < outer.0 { own } else { outer }),
                (outer, own) => outer.or(own),
            };
            REGEX_INTERRUPT.with(|i| *i.borrow_mut() = Some(interrupt));
            Some(RegexInterruptScope(previous))
        }
    }

    impl Drop for RegexInterruptScope {
        fn drop(&mut self) {
            let previous = self.0.take();
            REGEX_INTERRUPT.with(|i| *i.borrow_mut() = previous);
        }
    }

    /// U1003 or D1012 when the running evaluation was cancelled or ran out
    /// of time, with the evaluator's messages.
    fn check_regex_interrupt() -> Result<(), FunctionError> {
        REGEX_INTERRUPT.with(|i| match &*i.borrow() {
            Some(RegexInterrupt { cancel, .. }) if cancel.iter().any(|t| t.is_cancelled()) => Err(
                FunctionError::RuntimeError("U1003: Evaluation cancelled".to_string()),
            ),
            Some(RegexInterrupt {
                deadline: Some((deadline, timeout_ms)),
                ..
            }) if std::time::Instant::now() > *deadline => {
                Err(FunctionError::RuntimeError(format!(
                    "D1012: Evaluation timeout after {timeout_ms} milliseconds. Check for infinite loop"
                )))
            }
            _ => Ok(()),
        })
    }

    /// Helper to build a Regex from pattern and flags
    ///
    /// Compiling is far costlier than matching and the same literal is
    /// built again on every call (once per element under `$map`), so each
    /// thread keeps what it compiled, keyed by flags and pattern, up to 256.
    /// The result is shared rather than cloned, since a cloned `Regex` would
    /// start with an empty search cache.
    pub fn build_regex(pattern: &str, flags: &str) -> Result<std::rc::Rc<JsRegex>, FunctionError> {
        type Compiled = HashMap<String, HashMap<String, std::rc::Rc<JsRegex>>>;
        thread_local! {
            static COMPILED: std::cell::RefCell<(usize, Compiled)> =
                std::cell::RefCell::new((0, HashMap::new()));
        }
        const COMPILED_LIMIT: usize = 256;
        let cached = COMPILED.with(|c| {
            c.borrow()
                .1
                .get(flags)
                .and_then(|by_pattern| by_pattern.get(pattern))
                .cloned()
        });
        if let Some(re) = cached {
            return Ok(re);
        }
        let re = std::rc::Rc::new(compile_regex(pattern, flags)?);
        COMPILED.with(|c| {
            let (count, compiled) = &mut *c.borrow_mut();
            if *count >= COMPILED_LIMIT {
                compiled.clear();
                *count = 0;
            }
            compiled
                .entry(flags.to_string())
                .or_default()
                .insert(pattern.to_string(), re.clone());
            *count += 1;
        });
        Ok(re)
    }

    /// The repetition maximum past which a pattern that compiles too large
    /// is compiled again with no maximum (see `js_regex::translate`).
    ///
    /// shortcut: a string with more repetitions than this can then match
    /// more of them here than in JavaScript; without it the pattern would
    /// not compile at all.
    const LARGE_REPEAT: u64 = 1000;

    fn compile_regex(pattern: &str, flags: &str) -> Result<JsRegex, FunctionError> {
        // The crates word a pattern that is too large differently, so any
        // failure of a pattern that can hold a repetition count is retried.
        compile_regex_capped(pattern, flags, crate::js_regex::MAX_REPEAT).or_else(|e| {
            if pattern.contains('{') {
                compile_regex_capped(pattern, flags, LARGE_REPEAT).map_err(|_| e)
            } else {
                Err(e)
            }
        })
    }

    fn compile_regex_capped(
        pattern: &str,
        flags: &str,
        repeat_cap: u64,
    ) -> Result<JsRegex, FunctionError> {
        use crate::js_regex::{translate, Target};
        let invalid = |e: String| FunctionError::ArgumentError(format!("Invalid regex: {}", e));
        let case_insensitive = flags.contains('i');
        let multiline = flags.contains('m');
        let linear =
            translate(pattern, multiline, Target::Linear, None, repeat_cap).map_err(invalid)?;

        if !linear.backtracking {
            // Rust inline flags. `R` makes `^` and `$` under `m` treat `\r` as
            // a line break too, as JavaScript does (see `LinearLines`).
            let mut regex_pattern = String::new();
            match (case_insensitive, multiline) {
                (true, true) => regex_pattern.push_str("(?imR)"),
                (true, false) => regex_pattern.push_str("(?i)"),
                (false, true) => regex_pattern.push_str("(?mR)"),
                (false, false) => {}
            }
            let classes = javascript_classes(&linear.pattern);
            if case_insensitive {
                regex_pattern.push_str(&javascript_case_fold(&classes));
            } else {
                regex_pattern.push_str(&classes);
            }
            let re = Regex::new(&regex_pattern).map_err(|e| invalid(e.to_string()))?;
            if linear.line_anchors {
                // Should the backtracking crate refuse what the regex crate
                // took, the regex crate's line breaks are the better answer.
                if let Ok(lines) =
                    compile_backtracking(pattern, case_insensitive, multiline, repeat_cap)
                {
                    let crlf = can_meet_crlf(&regex_pattern);
                    return Ok(JsRegex::LinearLines(re, lines, crlf));
                }
            }
            return Ok(JsRegex::Linear(re));
        }
        compile_backtracking(pattern, case_insensitive, multiline, repeat_cap)
            .map(JsRegex::Backtracking)
            .map_err(invalid)
    }

    /// Whether a match of `pattern`, as the regex crate reads it, can be
    /// empty or hold `\r` or `\n`. Only such a match can start or end
    /// between a `\r` and a `\n`, where JavaScript's `^` and `$` under `m`
    /// match and the regex crate's do not; any other match is the same.
    fn can_meet_crlf(pattern: &str) -> bool {
        use regex_syntax::hir::{Class, Hir, HirKind};
        fn holds(hir: &Hir) -> bool {
            let line_break = |c: u32| c == u32::from(b'\r') || c == u32::from(b'\n');
            match hir.kind() {
                HirKind::Literal(literal) => literal.0.iter().any(|&b| line_break(b.into())),
                HirKind::Class(Class::Unicode(class)) => class.ranges().iter().any(|r| {
                    (r.start() as u32..=r.end() as u32).contains(&u32::from(b'\n'))
                        || (r.start() as u32..=r.end() as u32).contains(&u32::from(b'\r'))
                }),
                HirKind::Class(Class::Bytes(class)) => class
                    .ranges()
                    .iter()
                    .any(|r| (r.start()..=r.end()).any(|b| line_break(b.into()))),
                HirKind::Repetition(repetition) => holds(&repetition.sub),
                HirKind::Capture(capture) => holds(&capture.sub),
                HirKind::Concat(hirs) | HirKind::Alternation(hirs) => hirs.iter().any(holds),
                HirKind::Empty | HirKind::Look(_) => false,
            }
        }
        match regex_syntax::Parser::new().parse(pattern) {
            Ok(hir) => hir.properties().minimum_len() == Some(0) || holds(&hir),
            Err(_) => true,
        }
    }

    fn compile_backtracking(
        pattern: &str,
        case_insensitive: bool,
        multiline: bool,
        repeat_cap: u64,
    ) -> Result<fancy_regex::Regex, String> {
        use crate::js_regex::{translate, Target};
        let fold: Option<fn(&str) -> String> =
            case_insensitive.then_some(|atom| javascript_case_fold(atom).into_owned());
        let translated = translate(pattern, multiline, Target::Backtracking, fold, repeat_cap)?;
        let mut regex_pattern = String::new();
        if case_insensitive {
            regex_pattern.push_str("(?i)");
        }
        regex_pattern.push_str(&translated.pattern);
        fancy_regex::RegexBuilder::new(&regex_pattern)
            // A case-insensitive backreference compares JavaScript's way.
            .backref_fold(Some(javascript_canonical))
            .backtrack_limit(BACKTRACK_LIMIT)
            .build()
            .map_err(|e| e.to_string())
    }

    /// JavaScript's `Canonicalize` for a `RegExp` with `i` and without `u`:
    /// the upper case of `c` when that is one character, except that a
    /// non-ASCII character never becomes an ASCII one. Without `u` a pattern
    /// is UTF-16 code units, so a character outside the BMP, being two
    /// surrogates, is its own canonical form.
    fn javascript_canonical(c: char) -> char {
        if c as u32 > 0xFFFF {
            return c;
        }
        let mut upper = c.to_uppercase();
        match (upper.next(), upper.next()) {
            (Some(u), None) if c.is_ascii() || !u.is_ascii() => u,
            _ => c,
        }
    }

    /// The characters whose case-insensitive matches differ between the
    /// regex crate and JavaScript, each with what it matches in JavaScript.
    ///
    /// The regex crate folds with Unicode simple case folding; JavaScript
    /// matches two characters when their `javascript_canonical` forms are
    /// equal. They part on few characters: the Kelvin sign and `k`, the long
    /// s and `s`, the Ohm sign and `ω`, the Angstrom sign and `å`, `ß` and
    /// `ẞ`, Greek with iota subscript, and every cased character outside the
    /// BMP, which JavaScript does not fold at all without `u`. Built
    /// once, from the characters that have a case mapping, since only those
    /// fold; that takes a few milliseconds on the first `i` regex.
    fn fold_differences() -> &'static HashMap<char, Vec<char>> {
        static DIFFERENCES: std::sync::OnceLock<HashMap<char, Vec<char>>> =
            std::sync::OnceLock::new();
        DIFFERENCES.get_or_init(|| {
            // Every cased character is below U+20000 (the last are Adlam's,
            // at U+1E900).
            let cased: Vec<char> = (0..0x20000_u32)
                .filter_map(char::from_u32)
                .filter(|&c| {
                    c.to_uppercase().ne(std::iter::once(c))
                        || c.to_lowercase().ne(std::iter::once(c))
                })
                .collect();
            let mut by_canonical: HashMap<char, Vec<char>> = HashMap::new();
            for &c in &cased {
                by_canonical
                    .entry(javascript_canonical(c))
                    .or_default()
                    .push(c);
            }
            let javascript_matches = |c: char| -> Vec<char> {
                let canonical = javascript_canonical(c);
                let mut matches = by_canonical.get(&canonical).cloned().unwrap_or_default();
                if javascript_canonical(canonical) == canonical {
                    matches.push(canonical);
                }
                matches.push(c);
                matches.sort_unstable();
                matches.dedup();
                matches
            };
            let regex_matches = |c: char| -> Vec<char> {
                let mut folded = char_class(c);
                folded.case_fold_simple();
                folded.iter().flat_map(|r| r.start()..=r.end()).collect()
            };
            // Anything the regex crate folds is cased, or folds with a
            // cased character.
            let mut candidates: Vec<char> = cased.iter().flat_map(|&c| regex_matches(c)).collect();
            candidates.sort_unstable();
            candidates.dedup();
            candidates
                .into_iter()
                .filter_map(|c| {
                    let matches = javascript_matches(c);
                    (regex_matches(c) != matches).then_some((c, matches))
                })
                .collect()
        })
    }

    /// Rewrites `pattern`, compiled under `(?i)`, so that it matches what a
    /// JavaScript `RegExp` with `i` and without `u` matches, for the
    /// characters in `fold_differences`; the regex crate's own folding is
    /// already JavaScript's for every other character.
    ///
    /// Each of those characters as a literal becomes a group that turns `i`
    /// off and lists what it matches in JavaScript. Each bracketed class is
    /// translated as the regex crate would under `i`, and if its membership
    /// of those characters differs from JavaScript's, the class is replaced
    /// by that translation with them set right, also with `i` off. A pattern
    /// that does not parse is returned unchanged and fails in `Regex::new`
    /// as before.
    fn javascript_case_fold(pattern: &str) -> Cow<'_, str> {
        let ast = match regex_syntax::ast::parse::Parser::new().parse(pattern) {
            Ok(ast) => ast,
            Err(_) => return Cow::Borrowed(pattern),
        };
        let edits = match regex_syntax::ast::visit(&ast, FoldEdits::new(pattern)) {
            Ok(edits) => edits,
            Err(never) => match never {},
        };
        splice(pattern, edits)
    }

    /// `pattern` with each `(span, replacement)` edit made. The spans must
    /// not overlap and be in order.
    fn splice(pattern: &str, edits: Vec<(std::ops::Range<usize>, String)>) -> Cow<'_, str> {
        if edits.is_empty() {
            return Cow::Borrowed(pattern);
        }
        // Splice from the last edit back, so earlier spans stay valid.
        let mut rewritten = pattern.to_string();
        for (span, replacement) in edits.into_iter().rev() {
            rewritten.replace_range(span, &replacement);
        }
        Cow::Owned(rewritten)
    }

    fn char_class(c: char) -> regex_syntax::hir::ClassUnicode {
        use regex_syntax::hir::{ClassUnicode, ClassUnicodeRange};
        ClassUnicode::new([ClassUnicodeRange::new(c, c)])
    }

    fn class_has(class: &regex_syntax::hir::ClassUnicode, c: char) -> bool {
        class.iter().any(|r| r.start() <= c && c <= r.end())
    }

    /// `class` printed as a pattern that matches exactly it with `i` off.
    fn case_sensitive(class: regex_syntax::hir::ClassUnicode) -> String {
        use regex_syntax::hir::{Class, Hir};
        format!("(?-i:{})", Hir::class(Class::Unicode(class)))
    }

    /// Collects the `javascript_case_fold` edits of a parsed pattern.
    struct FoldEdits<'p> {
        pattern: &'p str,
        /// How many `(?-i:…)` groups enclose the node being visited. Only
        /// `javascript_classes` writes them (a jsonata-js pattern cannot hold
        /// a flag group), around a class that is already exact, so what they
        /// hold is left alone.
        case_sensitive_groups: usize,
        edits: Vec<(std::ops::Range<usize>, String)>,
    }

    /// Whether `ast` is a group that turns `i` off.
    fn turns_case_off(ast: &regex_syntax::ast::Ast) -> bool {
        use regex_syntax::ast::{Ast, Flag, FlagsItemKind, GroupKind};
        let Ast::Group(group) = ast else {
            return false;
        };
        let GroupKind::NonCapturing(flags) = &group.kind else {
            return false;
        };
        let mut negated = false;
        flags.items.iter().any(|item| match item.kind {
            FlagsItemKind::Negation => {
                negated = true;
                false
            }
            FlagsItemKind::Flag(Flag::CaseInsensitive) => negated,
            FlagsItemKind::Flag(_) => false,
        })
    }

    impl<'p> FoldEdits<'p> {
        fn new(pattern: &'p str) -> Self {
            FoldEdits {
                pattern,
                case_sensitive_groups: 0,
                edits: Vec::new(),
            }
        }

        /// The regex crate's translation of a bracketed class as a Unicode
        /// class, case-insensitive or not.
        fn translate(
            &self,
            class: &regex_syntax::ast::ClassBracketed,
            case_insensitive: bool,
        ) -> Option<regex_syntax::hir::ClassUnicode> {
            use regex_syntax::hir::{Class, ClassUnicode, ClassUnicodeRange, HirKind};
            let ast = regex_syntax::ast::Ast::ClassBracketed(Box::new(class.clone()));
            let hir = regex_syntax::hir::translate::TranslatorBuilder::new()
                .case_insensitive(case_insensitive)
                .build()
                .translate(self.pattern, &ast)
                .ok()?;
            match hir.into_kind() {
                HirKind::Class(Class::Unicode(class)) => Some(class),
                // A class of one character comes back as its literal.
                HirKind::Literal(literal) => {
                    let text = std::str::from_utf8(&literal.0).ok()?;
                    Some(ClassUnicode::new(
                        text.chars().map(|c| ClassUnicodeRange::new(c, c)),
                    ))
                }
                _ => None,
            }
        }

        /// The class to use for `class`, if the regex crate's own folding of
        /// it gets any character in `fold_differences` wrong.
        fn fold_class(
            &self,
            class: &regex_syntax::ast::ClassBracketed,
        ) -> Option<regex_syntax::hir::ClassUnicode> {
            let mut folded = self.translate(class, true)?;
            // What the class lists, before folding and negation.
            let mut positive = class.clone();
            positive.negated = false;
            let listed = self.translate(&positive, false)?;

            let mut changed = false;
            for (&c, matches) in fold_differences() {
                // In JavaScript a class takes `c` when it lists anything
                // that `c` matches, and a negated one when it lists nothing.
                let wanted = matches.iter().any(|&m| class_has(&listed, m)) != class.negated;
                if class_has(&folded, c) != wanted {
                    if wanted {
                        folded.union(&char_class(c));
                    } else {
                        folded.difference(&char_class(c));
                    }
                    changed = true;
                }
            }
            changed.then_some(folded)
        }
    }

    impl regex_syntax::ast::Visitor for FoldEdits<'_> {
        type Output = Vec<(std::ops::Range<usize>, String)>;
        type Err = std::convert::Infallible;

        fn finish(self) -> Result<Self::Output, Self::Err> {
            Ok(self.edits)
        }

        fn visit_pre(&mut self, ast: &regex_syntax::ast::Ast) -> Result<(), Self::Err> {
            use regex_syntax::ast::Ast;
            use regex_syntax::hir::{ClassUnicode, ClassUnicodeRange};
            if turns_case_off(ast) {
                self.case_sensitive_groups += 1;
            }
            if self.case_sensitive_groups > 0 {
                return Ok(());
            }
            let (span, replacement) = match ast {
                Ast::Literal(literal) => match fold_differences().get(&literal.c) {
                    Some(matches) => (
                        &literal.span,
                        case_sensitive(ClassUnicode::new(
                            matches.iter().map(|&m| ClassUnicodeRange::new(m, m)),
                        )),
                    ),
                    None => return Ok(()),
                },
                Ast::ClassBracketed(class) => match self.fold_class(class) {
                    Some(folded) => (&class.span, case_sensitive(folded)),
                    None => return Ok(()),
                },
                _ => return Ok(()),
            };
            self.edits
                .push((span.start.offset..span.end.offset, replacement));
            Ok(())
        }

        fn visit_post(&mut self, ast: &regex_syntax::ast::Ast) -> Result<(), Self::Err> {
            if turns_case_off(ast) {
                self.case_sensitive_groups -= 1;
            }
            Ok(())
        }
    }

    use crate::js_regex::JS_SPACE;

    /// Rewrites `\d`, `\w`, `\s`, `\b` and their negations to the meaning a
    /// JavaScript `RegExp` without the `u` flag gives them: ASCII digits and
    /// word characters, and ECMAScript's whitespace. The regex crate reads
    /// them as Unicode classes, so `\d` would match `٣`. A pattern that does
    /// not parse is returned unchanged and fails in `Regex::new` as before.
    fn javascript_classes(pattern: &str) -> Cow<'_, str> {
        let ast = match regex_syntax::ast::parse::Parser::new().parse(pattern) {
            Ok(ast) => ast,
            Err(_) => return Cow::Borrowed(pattern),
        };
        let edits = match regex_syntax::ast::visit(&ast, ClassEdits::new(pattern)) {
            Ok(edits) => edits,
            Err(never) => match never {},
        };
        splice(pattern, edits)
    }

    /// Collects the byte span and JavaScript replacement of each Perl class
    /// and word boundary in a parsed pattern.
    struct ClassEdits<'p> {
        pattern: &'p str,
        edits: Vec<(std::ops::Range<usize>, String)>,
    }

    impl<'p> ClassEdits<'p> {
        fn new(pattern: &'p str) -> Self {
            ClassEdits {
                pattern,
                edits: Vec::new(),
            }
        }

        fn push(&mut self, span: &regex_syntax::ast::Span, replacement: String) {
            self.edits
                .push((span.start.offset..span.end.offset, replacement));
        }
    }

    impl regex_syntax::ast::Visitor for ClassEdits<'_> {
        type Output = Vec<(std::ops::Range<usize>, String)>;
        type Err = std::convert::Infallible;

        fn finish(self) -> Result<Self::Output, Self::Err> {
            Ok(self.edits)
        }

        fn visit_pre(&mut self, ast: &regex_syntax::ast::Ast) -> Result<(), Self::Err> {
            use regex_syntax::ast::{AssertionKind, Ast, ClassPerlKind};
            match ast {
                Ast::ClassPerl(class) => {
                    let replacement = match (&class.kind, class.negated) {
                        (ClassPerlKind::Digit, false) => "[0-9]".to_string(),
                        (ClassPerlKind::Digit, true) => "[^0-9]".to_string(),
                        // ASCII mode keeps case folding under `i` to ASCII, so
                        // `\w` does not reach U+017F or U+212A.
                        (ClassPerlKind::Word, false) => r"(?-u:\w)".to_string(),
                        // `(?-u:\W)` could match invalid UTF-8; without `i`,
                        // folding cannot pull U+017F and U+212A out of `\W`.
                        (ClassPerlKind::Word, true) => "(?-i:[^0-9A-Za-z_])".to_string(),
                        (ClassPerlKind::Space, false) => format!("[{}]", JS_SPACE),
                        (ClassPerlKind::Space, true) => format!("[^{}]", JS_SPACE),
                    };
                    self.push(&class.span, replacement);
                }
                Ast::Assertion(assertion) => match assertion.kind {
                    AssertionKind::WordBoundary => {
                        self.push(&assertion.span, r"(?-u:\b)".to_string())
                    }
                    AssertionKind::NotWordBoundary => {
                        self.push(&assertion.span, r"(?-u:\B)".to_string())
                    }
                    // JavaScript reads `\b{start}` as `\b` and then the
                    // braces as literal text.
                    AssertionKind::WordBoundaryStart
                    | AssertionKind::WordBoundaryEnd
                    | AssertionKind::WordBoundaryStartHalf
                    | AssertionKind::WordBoundaryEndHalf => {
                        let span = &assertion.span;
                        let braces = &self.pattern[span.start.offset + 2..span.end.offset];
                        let literal = braces.replace('{', r"\{").replace('}', r"\}");
                        self.push(span, format!(r"(?-u:\b){}", literal));
                    }
                    _ => {}
                },
                _ => {}
            }
            Ok(())
        }

        fn visit_class_set_item_pre(
            &mut self,
            item: &regex_syntax::ast::ClassSetItem,
        ) -> Result<(), Self::Err> {
            use regex_syntax::ast::{ClassPerlKind, ClassSetItem};
            if let ClassSetItem::Perl(class) = item {
                let members = match class.kind {
                    ClassPerlKind::Digit => "0-9",
                    ClassPerlKind::Word => "0-9A-Za-z_",
                    ClassPerlKind::Space => JS_SPACE,
                };
                // A negated class nests, as `[^…]` inside the bracket.
                let replacement = if class.negated {
                    format!("[^{}]", members)
                } else {
                    members.to_string()
                };
                self.push(&class.span, replacement);
            }
            Ok(())
        }
    }

    /// $string(value, prettify) - Convert value to string
    ///
    /// - undefined inputs return undefined (but this is handled at call site)
    /// - strings returned unchanged
    /// - functions/lambdas return empty string
    /// - non-finite numbers (Infinity, NaN) throw error D3001
    /// - other values use JSON.stringify with number precision
    /// - prettify=true uses 2-space indentation
    pub fn string(value: &JValue, prettify: Option<bool>) -> Result<JValue, FunctionError> {
        // Check if this is undefined or a function first
        if value.is_undefined() {
            return Ok(JValue::Undefined);
        }
        if value.is_function() {
            return Ok(JValue::string(""));
        }

        let result = match value {
            JValue::String(s) => s.to_string(),
            JValue::Number(n) => {
                let f = *n;
                // Check for non-finite numbers (Infinity, NaN)
                if !f.is_finite() {
                    return Err(FunctionError::RuntimeError(format!(
                        "D3001: Attempting to invoke string function with non-finite number: {}",
                        f
                    )));
                }

                // Format numbers like JavaScript does: integers print as
                // the shortest round-trip decimal; non-integers are rounded
                // to 15 significant digits first (jsonata-js's replacer:
                // `Number.isInteger(val) ? val : Number(val.toPrecision(15))`)
                format_stringified_number(f)
            }
            JValue::Bool(b) => b.to_string(),
            JValue::Null => {
                // Explicit null goes through JSON.stringify to become "null"
                // Undefined variables are handled at the evaluator level
                "null".to_string()
            }
            JValue::Array(_) | JValue::Object(_) => {
                // JSON.stringify with optional prettification
                // Uses custom serialization to handle numbers and functions correctly
                let indent = if prettify.unwrap_or(false) {
                    Some(2)
                } else {
                    None
                };
                stringify_value_custom(value, indent)?
            }
            #[cfg(feature = "python")]
            JValue::LazyPyDict(_) => {
                let indent = if prettify.unwrap_or(false) {
                    Some(2)
                } else {
                    None
                };
                stringify_value_custom(value, indent)?
            }
            _ => String::new(),
        };
        Ok(JValue::string(result))
    }

    /// Round to 15 significant digits, the way jsonata-js's `$string`
    /// replacer treats every non-integer number
    /// (`Number(val.toPrecision(15))`). `{:.14e}` (1 leading digit + 14
    /// decimals) is exactly `toPrecision(15)`; the round-trip parse yields
    /// the normalized rounded value.
    fn round_to_precision_15(f: f64) -> f64 {
        format!("{:.14e}", f).parse().unwrap_or(f)
    }

    /// Print one finite number for `$string`/stringification: integers keep
    /// full (shortest round-trip) precision, non-integers are rounded to 15
    /// significant digits first, and both print via the shared JS number
    /// printer (exponential outside [1e-6, 1e21), `+` on positive exponents,
    /// `-0` as `0`).
    fn format_stringified_number(f: f64) -> String {
        if f.fract() == 0.0 {
            crate::value::js_number_to_string(f)
        } else {
            crate::value::js_number_to_string(round_to_precision_15(f))
        }
    }

    /// Reject a non-finite number anywhere in the value.
    ///
    /// jsonata-js serializes through `isNumeric`, which throws D1001 for
    /// Infinity or NaN. Without this the number becomes JSON `null` and
    /// `$string({"inf": 1/0})` quietly returns `{"inf":null}`. The scalar case
    /// raises D3001 earlier, matching the reference.
    fn reject_non_finite(value: &JValue) -> Result<(), FunctionError> {
        match value {
            JValue::Number(n) if !n.is_finite() => Err(FunctionError::RuntimeError(format!(
                "D1001: Number out of range: {}",
                n
            ))),
            JValue::Array(arr) => with_stack(|| arr.iter().try_for_each(reject_non_finite)),
            JValue::Object(obj) => with_stack(|| obj.values().try_for_each(reject_non_finite)),
            _ => Ok(()),
        }
    }

    /// Stringify a value the way jsonata-js's `$string` does
    /// (`JSON.stringify` with the function-to-"" / non-integer-toPrecision(15)
    /// replacer). Hand-rolled rather than routed through serde so numbers
    /// print with JavaScript's exact rules — integers above 2^53 print as the
    /// float's shortest round-trip decimal, not the exact i64 digits serde
    /// would emit.
    fn stringify_value_custom(
        value: &JValue,
        indent: Option<usize>,
    ) -> Result<String, FunctionError> {
        reject_non_finite(value)?;
        let mut out = String::new();
        write_stringified(value, indent, 0, &mut out);
        Ok(out)
    }

    /// Recursive writer for `stringify_value_custom`. `indent` = Some(width)
    /// pretty-prints exactly like `JSON.stringify(v, replacer, width)` (and
    /// serde_json's pretty printer): items one per line, `": "` after keys,
    /// empty containers stay `{}`/`[]`.
    fn write_stringified(value: &JValue, indent: Option<usize>, depth: usize, out: &mut String) {
        let (open_sep, close_sep, item_sep, key_sep): (String, String, &str, &str) = match indent {
            Some(w) => (
                format!("\n{}", " ".repeat(w * (depth + 1))),
                format!("\n{}", " ".repeat(w * depth)),
                ",",
                ": ",
            ),
            None => (String::new(), String::new(), ",", ":"),
        };
        match value {
            // JSON.stringify turns undefined into null in array position; an
            // undefined-valued object key never gets here (construction drops
            // it), so mapping the whole variant to null preserves both.
            JValue::Null | JValue::Undefined => out.push_str("null"),
            JValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            JValue::Number(n) => out.push_str(&format_stringified_number(*n)),
            JValue::String(s) => write_json_escaped(s, out),
            // The replacer maps functions, regexes included, to "" wherever
            // they appear.
            JValue::Lambda { .. } | JValue::Builtin { .. } | JValue::Regex { .. } => {
                out.push_str("\"\"")
            }
            JValue::Array(arr) => {
                if arr.is_empty() {
                    out.push_str("[]");
                    return;
                }
                out.push('[');
                for (i, v) in arr.iter().enumerate() {
                    if i > 0 {
                        out.push_str(item_sep);
                    }
                    out.push_str(&open_sep);
                    with_stack(|| write_stringified(v, indent, depth + 1, out));
                }
                out.push_str(&close_sep);
                out.push(']');
            }
            JValue::Object(obj) => {
                if obj.is_empty() {
                    out.push_str("{}");
                    return;
                }
                out.push('{');
                for (i, (k, v)) in obj.iter().enumerate() {
                    if i > 0 {
                        out.push_str(item_sep);
                    }
                    out.push_str(&open_sep);
                    write_json_escaped(k, out);
                    out.push_str(key_sep);
                    with_stack(|| write_stringified(v, indent, depth + 1, out));
                }
                out.push_str(&close_sep);
                out.push('}');
            }
            #[cfg(feature = "python")]
            JValue::LazyPyDict(lazy) => match lazy.to_object_ref() {
                Some(obj) => {
                    write_stringified(&JValue::object(obj.clone()), indent, depth, out);
                }
                None => out.push_str("null"),
            },
        }
    }

    /// Append the JSON string literal (quotes and escapes included) for `s`.
    fn write_json_escaped(s: &str, out: &mut String) {
        // serde_json's string escaping is JSON.stringify's, apart from an
        // unpaired surrogate, which JSON.stringify writes as `\udXXX`.
        let json = serde_json::to_string(s).expect("string serialization is infallible");
        out.push_str(&crate::surrogate::escape_in_json(json));
    }

    /// $length() - Get string length with proper Unicode support
    /// Returns the number of Unicode characters (not bytes)
    pub fn length(s: &str) -> Result<JValue, FunctionError> {
        Ok(JValue::Number(s.chars().count() as f64))
    }

    /// $uppercase() - Convert to uppercase
    pub fn uppercase(s: &str) -> Result<JValue, FunctionError> {
        Ok(JValue::string(s.to_uppercase()))
    }

    /// $lowercase() - Convert to lowercase
    pub fn lowercase(s: &str) -> Result<JValue, FunctionError> {
        Ok(JValue::string(s.to_lowercase()))
    }

    /// $substring(str, start, length) - Extract substring
    ///
    /// The integer form of [`substring_js`], kept for crate users who call it.
    pub fn substring(s: &str, start: i64, length: Option<i64>) -> Result<JValue, FunctionError> {
        Ok(substring_js(s, start as f64, length.map(|l| l as f64)))
    }

    /// $substring(str, start, length) with jsonata-js's own numbers
    ///
    /// Counts Unicode characters (code points), as jsonata-js does. Since
    /// jsonata-js 2.3.2 (GHSA-5x6m-5jx3-q68p) the reference no longer builds
    /// an array of the string's characters, and neither does this: it walks
    /// the string once to count, and once to find the byte offsets of the
    /// slice, so the only allocation is the result.
    ///
    /// `start` and `length` are the JavaScript numbers, unconverted:
    /// jsonata-js computes the end of the slice from them before truncating
    /// either, so `$substring('abcd', 1.5, 1.5)` ends at 3 and is `"bc"`. An
    /// undefined `start` is NaN here, as `strLength + undefined` is in
    /// jsonata-js, and gives `""`.
    pub fn substring_js(s: &str, start: f64, length: Option<f64>) -> JValue {
        let str_len = s.chars().count() as f64;

        // JS: if (strLength + start < 0) { start = 0; }
        let start = if str_len + start < 0.0 { 0.0 } else { start };

        let mut end = str_len;
        if let Some(len) = length {
            // `<=` is false for NaN, so a NaN length falls through, as in JS.
            if len <= 0.0 {
                return JValue::string("");
            }
            end = if start >= 0.0 {
                start + len
            } else {
                str_len + start + len
            };
        }

        let from = slice_index(start, str_len);
        let to = slice_index(end, str_len);
        // `from < to` is false in JS when either is NaN.
        if from.is_nan() || to.is_nan() || from >= to {
            return JValue::string("");
        }
        let (from, to) = (from as usize, to as usize);
        let mut offsets = s
            .char_indices()
            .map(|(offset, _)| offset)
            .chain(std::iter::once(s.len()));
        let begin = offsets.nth(from).unwrap_or(s.len());
        let finish = offsets.nth(to - from - 1).unwrap_or(s.len());
        JValue::string(&s[begin..finish])
    }

    /// $substringBefore(str, separator) - Get substring before separator
    pub fn substring_before(s: &str, separator: &str) -> Result<JValue, FunctionError> {
        if separator.is_empty() {
            return Ok(JValue::string(""));
        }

        let result = s.split(separator).next().unwrap_or(s).to_string();
        Ok(JValue::string(result))
    }

    /// $substringAfter(str, separator) - Get substring after separator
    pub fn substring_after(s: &str, separator: &str) -> Result<JValue, FunctionError> {
        if separator.is_empty() {
            return Ok(JValue::string(s));
        }

        if let Some(pos) = s.find(separator) {
            let result = s[pos + separator.len()..].to_string();
            Ok(JValue::string(result))
        } else {
            // If separator not found, return the original string
            Ok(JValue::string(s))
        }
    }

    /// $trim(str) - Normalize and trim whitespace
    ///
    /// Normalizes runs of `[ \t\n\r]` to a single ASCII space and strips
    /// leading and trailing `[ \t\n\r]`, matching jsonata-js (`functions.js`).
    pub fn trim(s: &str) -> Result<JValue, FunctionError> {
        let is_ws = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r');
        let trimmed = s.trim_matches(is_ws);
        let mut out = String::with_capacity(trimmed.len());
        let mut in_ws = false;
        for c in trimmed.chars() {
            if is_ws(c) {
                if !in_ws {
                    out.push(' ');
                    in_ws = true;
                }
            } else {
                out.push(c);
                in_ws = false;
            }
        }
        Ok(JValue::string(out))
    }

    /// $contains(str, pattern) - Check if string contains substring or matches regex
    pub fn contains(s: &str, pattern: &JValue) -> Result<JValue, FunctionError> {
        // Check if pattern is a regex
        if let Some((pat, flags)) = extract_regex(pattern) {
            let re = build_regex(&pat, &flags)?;
            return Ok(JValue::Bool(re.is_match(s)?));
        }

        // Handle string pattern
        let pat = match pattern {
            JValue::String(s) => &**s,
            _ => {
                return Err(FunctionError::TypeError(
                    "contains() requires string arguments".to_string(),
                ))
            }
        };

        Ok(JValue::Bool(s.contains(pat)))
    }

    /// $split(str, separator, limit) - Split string into array
    /// separator can be a string or a regex object
    pub fn split(
        s: &str,
        separator: &JValue,
        limit: Option<usize>,
    ) -> Result<JValue, FunctionError> {
        split_with_limits(s, separator, limit, None)
    }

    /// $split with optional `max_sequence_length` enforcement (D2015).
    pub(crate) fn split_with_limits(
        s: &str,
        separator: &JValue,
        limit: Option<usize>,
        max_sequence_length: Option<usize>,
    ) -> Result<JValue, FunctionError> {
        let check_len = |len: usize| -> Result<(), FunctionError> {
            if let Some(max) = max_sequence_length {
                if len > max {
                    return Err(FunctionError::RuntimeError(format!(
                        "D2015: The maximum sequence length of {} was exceeded.",
                        max
                    )));
                }
            }
            Ok(())
        };

        // Check if separator is a regex
        if let Some((pattern, flags)) = extract_regex(separator) {
            let re = build_regex(&pattern, &flags)?;
            // jsonata-js walks the matches as `$match` does, so a later
            // zero-length match is D1004. As there, the match after the last
            // piece within `limit` is still looked for.
            let mut parts = Vec::new();
            if limit != Some(0) {
                let mut matches = RegexMatches::new(&re, s).bounds_only();
                let mut current = matches.next_match()?;
                let mut start = 0;
                let mut count = 0;
                while let Some(found) = current {
                    if limit.is_some_and(|lim| count >= lim) {
                        break;
                    }
                    check_len(parts.len() + 1)?;
                    parts.push(JValue::string(matches.piece(start, found.byte_start)));
                    start = found.byte_end;
                    current = matches.next_match()?;
                    count += 1;
                }
                if limit.is_none_or(|lim| count < lim) {
                    check_len(parts.len() + 1)?;
                    parts.push(JValue::string(matches.piece(start, matches.text().len())));
                }
            }
            return Ok(JValue::array(parts));
        }

        // Handle string separator. The signature `<s-(sf)n?:a<s>>` admits a
        // string or a function, and the regex/function branch is handled
        // above, so anything left here is a plain function used as a matcher
        // that did not produce the expected structure -- T1010 in jsonata-js.
        let sep = match separator {
            JValue::String(s) => &**s,
            _ => {
                return Err(FunctionError::TypeError(
                    "T1010: The matcher function argument passed to function $split does not \
                     return the correct object structure"
                        .to_string(),
                ))
            }
        };

        if sep.is_empty() {
            // Split into individual characters, applying `limit` lazily so we
            // don't materialize millions of chars only to take a prefix.
            let mut buf = [0u8; 4];
            let mut result = Vec::new();
            let iter = s.chars().take(limit.unwrap_or(usize::MAX));
            for c in iter {
                check_len(result.len() + 1)?;
                result.push(JValue::string(c.encode_utf8(&mut buf) as &str));
            }
            return Ok(JValue::array(result));
        }

        let mut result = Vec::new();
        for part in s.split(sep).take(limit.unwrap_or(usize::MAX)) {
            check_len(result.len() + 1)?;
            result.push(JValue::string(part));
        }
        Ok(JValue::array(result))
    }

    /// $join(array, separator) - Join array into string
    pub fn join(arr: &[JValue], separator: Option<&str>) -> Result<JValue, FunctionError> {
        let sep = separator.unwrap_or("");
        // Validate elements and compute exact capacity in one pass for strings,
        // avoiding an intermediate Vec<String> allocation.
        let mut total_bytes = sep.len().saturating_mul(arr.len().saturating_sub(1));
        for v in arr {
            match v {
                JValue::String(s) => total_bytes = total_bytes.saturating_add(s.len()),
                JValue::Number(_) => total_bytes = total_bytes.saturating_add(16),
                JValue::Bool(b) => total_bytes = total_bytes.saturating_add(if *b { 4 } else { 5 }),
                JValue::Null => {}
                _ => {
                    return Err(FunctionError::TypeError(
                        "Cannot join array containing objects or nested arrays".to_string(),
                    ))
                }
            }
        }
        let mut out = String::with_capacity(total_bytes);
        for (i, v) in arr.iter().enumerate() {
            if i > 0 {
                out.push_str(sep);
            }
            match v {
                JValue::String(s) => out.push_str(s),
                JValue::Number(n) => out.push_str(&format_join_number(*n)),
                JValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
                JValue::Null => {}
                _ => unreachable!("validated above"),
            }
        }
        Ok(JValue::string(out))
    }

    /// Format a number for $join. Unreachable through validated dispatch —
    /// the reference raises T0412 for non-string elements — but kept for
    /// unvalidated callers, printing the JS way like everything else.
    fn format_join_number(n: f64) -> String {
        crate::value::js_number_to_string(n)
    }

    /// JavaScript's whitespace (`WhiteSpace` and `LineTerminator`), which
    /// `parseInt`, `Number` and `trim` skip. Unlike `char::is_whitespace`,
    /// it includes U+FEFF and leaves out U+0085.
    pub fn is_js_whitespace(c: char) -> bool {
        matches!(
            c,
            '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
                ..='\u{200a}'
                    | '\u{2028}'
                    | '\u{2029}'
                    | '\u{202f}'
                    | '\u{205f}'
                    | '\u{3000}'
                    | '\u{feff}'
        )
    }

    /// jsonata-js `replace`'s string replacer: appends `replacement` to `out`
    /// with `$$` as `$`, `$0` as the match and `$n` as group `n` of
    /// `group_count`. `group(i)` gives group `i + 1`, and is only asked for
    /// the groups the replacement refers to, as jsonata-js converts only
    /// those; a group that is `None` or doesn't exist gives nothing. As in
    /// jsonata-js, `$` takes at most as many digits as the group count has
    /// (falling back to one fewer when that number is out of range), they are
    /// read with `parseInt`, and a `$` not followed by a number is kept.
    pub fn substitute_capture_groups<'g, E>(
        out: &mut String,
        replacement: &str,
        full_match: &str,
        group_count: usize,
        mut group: impl FnMut(usize) -> Result<Option<Cow<'g, str>>, E>,
    ) -> Result<(), E> {
        let bytes = replacement.as_bytes();
        let mut position = 0;
        let mut index = replacement.find('$');
        while let Some(dollar) = index {
            if position >= bytes.len() {
                break;
            }
            out.push_str(&replacement[position..dollar]);
            position = dollar + 1;
            match bytes.get(position) {
                Some(b'$') => {
                    out.push('$');
                    position += 1;
                }
                Some(b'0') => {
                    out.push_str(full_match);
                    position += 1;
                }
                _ => {
                    let max_digits = if group_count == 0 {
                        1
                    } else {
                        (group_count as f64).log10().floor() as usize + 1
                    };
                    let rest = &replacement[position..];
                    let mut number = js_parse_int(rest, max_digits);
                    if max_digits > 1 && number.is_some_and(|n| n > group_count as i64) {
                        number = js_parse_int(rest, max_digits - 1);
                    }
                    match number {
                        Some(n) => {
                            if n >= 1 && (n as usize) <= group_count {
                                if let Some(text) = group(n as usize - 1)? {
                                    out.push_str(&text);
                                }
                            }
                            // `position += index.toString().length`, in UTF-16
                            // units: the number was read from whitespace, a
                            // sign and digits, each one unit long.
                            position += rest
                                .chars()
                                .take(n.to_string().len())
                                .map(char::len_utf8)
                                .sum::<usize>();
                        }
                        None => out.push('$'),
                    }
                }
            }
            index = replacement[position..].find('$').map(|i| i + position);
        }
        out.push_str(&replacement[position..]);
        Ok(())
    }

    /// JavaScript `parseInt(text.substring(0, max_len), 10)`, where
    /// `max_len` counts UTF-16 units: leading whitespace, an optional sign,
    /// then the digits. `None` is NaN.
    fn js_parse_int(text: &str, max_len: usize) -> Option<i64> {
        let mut units = 0;
        let mut chars = text
            .chars()
            .take_while(|c| {
                units += crate::surrogate::len_utf16(*c);
                units <= max_len
            })
            .skip_while(|c| is_js_whitespace(*c))
            .peekable();
        let negative = match chars.peek() {
            Some('-') => true,
            Some('+') => false,
            _ => return parse_digits(chars),
        };
        chars.next();
        parse_digits(chars).map(|n| if negative { -n } else { n })
    }

    fn parse_digits(chars: impl Iterator<Item = char>) -> Option<i64> {
        let mut digits = chars.map_while(|c| c.to_digit(10)).peekable();
        digits.peek()?;
        digits.try_fold(0i64, |n, d| n.checked_mul(10)?.checked_add(i64::from(d)))
    }

    /// One match of a regex, as jsonata-js's regex closure (`evaluateRegex`)
    /// describes it. `byte_start` and `byte_end` index the text the cursor
    /// searches (see `RegexMatches::piece`); a group that didn't take part
    /// in the match is `None`. `utf16_span` is the match's `start` and `end`
    /// in UTF-16 code units, as JavaScript strings count them, when the
    /// cursor counts them (see `RegexMatches::counting_utf16`).
    pub struct RegexMatch<'s> {
        pub text: Cow<'s, str>,
        pub byte_start: usize,
        pub byte_end: usize,
        pub utf16_span: Option<(usize, usize)>,
        pub groups: Vec<Option<Cow<'s, str>>>,
    }

    impl RegexMatch<'_> {
        /// The `{match, start, end, groups}` object jsonata-js hands a
        /// `$replace` replacement function. jsonata-js also gives it a `next`
        /// function, which only a regex function value's result adds (see
        /// `Evaluator::call_regex`). Needs `utf16_span`.
        pub fn to_object(&self) -> JValue {
            let (start, end) = self.utf16_span.expect("the cursor counts UTF-16 offsets");
            let mut obj = IndexMap::with_capacity(4);
            obj.insert("match".to_string(), JValue::string(&*self.text));
            obj.insert("start".to_string(), JValue::from(start as i64));
            obj.insert("end".to_string(), JValue::from(end as i64));
            obj.insert("groups".to_string(), self.groups_value());
            JValue::object(obj)
        }

        fn groups_value(&self) -> JValue {
            JValue::array(
                self.groups
                    .iter()
                    .map(|group| group.as_deref().map_or(JValue::Undefined, JValue::string))
                    .collect(),
            )
        }
    }

    /// The successive matches of a regex over a string, following
    /// jsonata-js `evaluateRegex`: the first call to `next_match` is the
    /// closure applied to the string, each later one is the previous match's
    /// `next()`. jsonata-js regexes are always global, so a `g` flag changes
    /// nothing. A later match that is zero-length is D1004, since matching
    /// would never move on; the first match may be zero-length.
    ///
    /// A string with an astral character is searched as its code units
    /// (see `crate::js_regex`), so a match can hold half of one, as in
    /// JavaScript; each piece of text taken from it then joins any two
    /// halves that make a pair again.
    pub struct RegexMatches<'r, 's> {
        engine: Engine<'r>,
        s: &'s str,
        /// `s` as code units, when it holds an astral character.
        units: Option<String>,
        /// Where the next search starts (`lastIndex`); `None` before the first.
        from: Option<usize>,
        /// Where the first search starts.
        first_from: usize,
        /// Whether to fill in each match's `utf16_span`.
        count_utf16: bool,
        /// Whether only each match's bounds are needed, not its groups.
        bounds_only: bool,
        /// The UTF-16 offset of byte `counted_to`, kept as the search moves on.
        counted_to: usize,
        utf16_index: usize,
    }

    impl<'r, 's> RegexMatches<'r, 's> {
        pub fn new(re: &'r JsRegex, s: &'s str) -> Self {
            let units = match crate::surrogate::to_code_units(s) {
                Cow::Owned(units) => Some(units),
                Cow::Borrowed(_) => None,
            };
            let engine = re.engine(units.as_deref().unwrap_or(s));
            RegexMatches {
                engine,
                s,
                units,
                from: None,
                first_from: 0,
                count_utf16: false,
                bounds_only: false,
                counted_to: 0,
                utf16_index: 0,
            }
        }

        /// Fill in each match's `utf16_span`, which costs a pass over the
        /// string; only what is visible to an expression needs it.
        pub fn counting_utf16(mut self) -> Self {
            self.count_utf16 = true;
            self
        }

        /// Leave each match's `groups` empty, which the linear regex finds
        /// faster; for callers that only use the bounds.
        pub fn bounds_only(mut self) -> Self {
            self.bounds_only = true;
            self
        }

        /// Start at `from`, in UTF-16 units, as jsonata-js's regex closure
        /// does when called with `fromIndex` (`first`), or as a match's
        /// `next()` does from where that match ended. `None` when `from` is
        /// past the end, where JavaScript finds no match.
        pub fn starting_at(mut self, from: usize, first: bool) -> Option<Self> {
            let mut units = 0;
            let mut byte = self.text().len();
            for (i, c) in self.text().char_indices() {
                if units >= from {
                    byte = i;
                    break;
                }
                units += crate::surrogate::len_utf16(c);
            }
            if units < from {
                return None;
            }
            self.counted_to = byte;
            self.utf16_index = units;
            if first {
                self.first_from = byte;
            } else {
                self.from = Some(byte);
            }
            Some(self)
        }

        /// The text searched: the string, or its code units.
        pub fn text(&self) -> &str {
            self.units.as_deref().unwrap_or(self.s)
        }

        /// The text from byte `start` to byte `end` of `text()`, with two
        /// halves of an astral character joined again.
        pub fn piece(&self, start: usize, end: usize) -> Cow<'s, str> {
            match &self.units {
                None => crate::surrogate::from_code_units(&self.s[start..end]),
                Some(units) => {
                    Cow::Owned(crate::surrogate::from_code_units(&units[start..end]).into_owned())
                }
            }
        }

        /// `text` built from pieces of `text()`, as a string, with two
        /// halves of an astral character joined again, whether they come
        /// from the text, a replacement or both.
        pub fn joined(&self, text: String) -> String {
            match crate::surrogate::from_code_units(&text) {
                Cow::Borrowed(_) => text,
                Cow::Owned(joined) => joined,
            }
        }

        pub fn next_match(&mut self) -> Result<Option<RegexMatch<'s>>, FunctionError> {
            let len = self.text().len();
            let start = match self.from {
                None => self.first_from,
                Some(from) if from >= len => return Ok(None),
                Some(from) => from,
            };
            let text = self.units.as_deref().unwrap_or(self.s);
            let Some(found) = self.engine.find_at(text, start, self.bounds_only)? else {
                self.from = Some(len);
                return Ok(None);
            };
            if self.from.is_some() && found.start == found.end {
                return Err(FunctionError::RuntimeError(
                    "D1004: Regular expression matches zero length string".to_string(),
                ));
            }
            let (byte_start, byte_end) = (found.start, found.end);
            // Each group's byte range, so the pieces can be taken once the
            // search no longer borrows the text.
            let groups: Vec<Option<(usize, usize)>> = found
                .groups
                .iter()
                .map(|g| {
                    g.map(|g| {
                        let at = g.as_ptr() as usize - text.as_ptr() as usize;
                        (at, at + g.len())
                    })
                })
                .collect();
            self.from = Some(byte_end);
            let utf16_span = self.count_utf16.then(|| {
                // A stand-in for an unpaired surrogate (or half of an astral
                // character) is one unit, as the surrogate is in jsonata-js.
                let text = self.units.as_deref().unwrap_or(self.s);
                self.utf16_index += crate::surrogate::utf16_len(&text[self.counted_to..byte_start]);
                self.counted_to = byte_start;
                let end =
                    self.utf16_index + crate::surrogate::utf16_len(&text[byte_start..byte_end]);
                (self.utf16_index, end)
            });
            Ok(Some(RegexMatch {
                text: self.piece(byte_start, byte_end),
                byte_start,
                byte_end,
                utf16_span,
                groups: groups
                    .into_iter()
                    .map(|g| g.map(|(start, end)| self.piece(start, end)))
                    .collect(),
            }))
        }
    }

    /// $match(str, regex, limit) with a regex, following jsonata-js `match`:
    /// every match from the start of the string (see `RegexMatches`), up to
    /// `limit`, each as `{match, index, groups}`, in a sequence. As in
    /// jsonata-js, the next match is looked for after each one, even when the
    /// limit has been reached, so a zero-length match found that way is still
    /// D1004. `index` counts UTF-16 code units.
    pub fn match_regex(
        re: &JsRegex,
        s: &str,
        limit: Option<usize>,
    ) -> Result<JValue, FunctionError> {
        match_regex_with_limits(re, s, limit, None)
    }

    /// `$match` with optional `max_sequence_length` enforcement (D2015) and
    /// per-match timeout/cancellation checks.
    pub(crate) fn match_regex_with_limits(
        re: &JsRegex,
        s: &str,
        limit: Option<usize>,
        max_sequence_length: Option<usize>,
    ) -> Result<JValue, FunctionError> {
        let mut results = Vec::new();
        if limit == Some(0) {
            return Ok(JValue::sequence(results));
        }
        let mut matches = RegexMatches::new(re, s).counting_utf16();
        let mut current = matches.next_match()?;
        while let Some(found) = current {
            check_regex_interrupt()?;
            if let Some(max) = max_sequence_length {
                if results.len() + 1 > max {
                    return Err(FunctionError::RuntimeError(format!(
                        "D2015: The maximum sequence length of {} was exceeded.",
                        max
                    )));
                }
            }
            let (index, _) = found.utf16_span.expect("counting UTF-16 offsets");
            let mut match_obj = IndexMap::with_capacity(3);
            match_obj.insert("match".to_string(), JValue::string(&*found.text));
            match_obj.insert("index".to_string(), JValue::from(index as i64));
            match_obj.insert("groups".to_string(), found.groups_value());
            results.push(JValue::object(match_obj));

            current = matches.next_match()?;
            if limit.is_some_and(|limit| results.len() >= limit) {
                break;
            }
        }
        Ok(JValue::sequence(results))
    }

    /// jsonata-js `replace`'s loop over the matches of a regex: each match,
    /// up to `limit`, is replaced by what `replacer` appends to the result
    /// for it. As in jsonata-js, the next match is looked for after each
    /// replacement, even when the limit has been reached, so a zero-length
    /// match found that way is still D1004.
    pub fn replace_regex<E: From<FunctionError>>(
        mut matches: RegexMatches,
        limit: Option<usize>,
        mut replacer: impl FnMut(&RegexMatch, &mut String) -> Result<(), E>,
    ) -> Result<String, E> {
        if limit == Some(0) {
            return Ok(matches.joined(matches.s.to_string()));
        }
        // Built from pieces of the text searched, and joined once at the
        // end, so that a replacement next to half of an astral character
        // pairs with it as it would in JavaScript.
        let mut result = String::with_capacity(matches.text().len());
        let mut position = 0;
        let mut count = 0;
        let mut current = matches.next_match()?;
        while let Some(found) = current {
            if limit.is_some_and(|limit| count >= limit) {
                break;
            }
            result.push_str(&matches.text()[position..found.byte_start]);
            replacer(&found, &mut result)?;
            position = found.byte_end;
            count += 1;
            current = matches.next_match()?;
        }
        result.push_str(&matches.text()[position..]);
        Ok(matches.joined(result))
    }

    /// $replace(str, pattern, replacement, limit) with a substring or regex
    /// pattern and a replacement string. In the replacement, `$0` is the
    /// match and `$1`... its groups when the pattern is a regex; a substring
    /// pattern's replacement is used as it is, as in jsonata-js.
    pub fn replace(
        s: &str,
        pattern: &JValue,
        replacement: &str,
        limit: Option<usize>,
    ) -> Result<JValue, FunctionError> {
        // Check if pattern is a regex
        if let Some((pat, flags)) = extract_regex(pattern) {
            let re = build_regex(&pat, &flags)?;
            let output = replace_regex(RegexMatches::new(&re, s), limit, |found, out| {
                substitute_capture_groups(out, replacement, &found.text, found.groups.len(), |i| {
                    Ok::<_, FunctionError>(found.groups[i].as_deref().map(Cow::Borrowed))
                })
            })?;
            return Ok(JValue::string(output));
        }

        // Handle string pattern
        let pat = match pattern {
            JValue::String(s) => &**s,
            _ => {
                return Err(FunctionError::TypeError(
                    "replace() requires string arguments".to_string(),
                ))
            }
        };

        if pat.is_empty() {
            return Err(FunctionError::RuntimeError(
                "D3010: Pattern cannot be empty".to_string(),
            ));
        }

        let result = if let Some(lim) = limit {
            let mut remaining = s;
            let mut output = String::new();
            let mut count = 0;

            while count < lim {
                if let Some(pos) = remaining.find(pat) {
                    output.push_str(&remaining[..pos]);
                    output.push_str(replacement);
                    remaining = &remaining[pos + pat.len()..];
                    count += 1;
                } else {
                    output.push_str(remaining);
                    break;
                }
            }
            if count == lim {
                output.push_str(remaining);
            }
            output
        } else {
            s.replace(pat, replacement)
        };

        Ok(JValue::string(result))
    }
}

/// Built-in boolean functions
pub mod boolean {
    use super::*;

    /// $boolean(value) - Convert value to boolean
    ///
    /// Conversion rules:
    /// - boolean: unchanged
    /// - string: zero-length -> false; otherwise -> true
    /// - number: 0 -> false; otherwise -> true
    /// - null -> false
    /// - array: empty -> false; single element -> recursive; multi-element -> any truthy
    /// - object: empty -> false; non-empty -> true
    /// - function -> false
    ///
    /// An infinite number anywhere the cast reads raises D1001, as in
    /// jsonata-js. The one rule is `evaluator::compiled_boolean`.
    pub fn boolean(value: &JValue) -> Result<JValue, FunctionError> {
        crate::evaluator::compiled_boolean(value)
            .map(JValue::Bool)
            .map_err(|e| match e {
                #[cfg(feature = "python")]
                crate::evaluator::EvaluatorError::PyConversionError(m) => {
                    FunctionError::PyConversionError(m)
                }
                other => FunctionError::RuntimeError(other.message().to_string()),
            })
    }
}

/// Exact decimal arithmetic on the digits of a double, mirroring
/// `decimalDigits`, `roundDecimalDigits` and `decimalDigitsToString` in
/// jsonata-js's utils.js (2.3.0, #868).
///
/// XPath F&O 3.1 section 4.7.5 formats the decimal with the fewest digits that
/// converts back to the double, and rounds that decimal. Working on those
/// digits rather than on the double keeps scaling a mantissa by a power of ten
/// and rounding it exact: `1.1` with twenty decimal places is
/// `1.10000000000000000000`, not the binary value's `1.10000000000000008882`.
pub(crate) mod decimal {
    /// A decimal number: `digits` times ten to the power `exponent`. The
    /// digits have no leading zeros, and zero is `"0"`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) struct DecimalDigits {
        pub digits: String,
        pub exponent: i64,
    }

    /// The shortest round-trip decimal digits of a finite number, ignoring
    /// its sign. Rust's `{:e}` gives the same digits as JavaScript's
    /// `Number.prototype.toString`; only the trailing zeros, which don't
    /// change the value, can differ.
    ///
    /// A non-finite number gives the text JavaScript's `toString` gives it,
    /// `Infinity` or `NaN`, as its "digits", which is what jsonata-js's
    /// `$formatInteger` then writes out.
    pub(crate) fn decimal_digits(value: f64) -> DecimalDigits {
        if !value.is_finite() {
            return DecimalDigits {
                digits: if value.is_nan() { "NaN" } else { "Infinity" }.to_string(),
                exponent: 0,
            };
        }
        let text = format!("{:e}", value.abs());
        let (mantissa, exp) = text.split_once('e').unwrap_or((text.as_str(), "0"));
        let exp: i64 = exp.parse().unwrap_or(0);
        let (int_part, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let digits = format!("{int_part}{fraction}");
        let digits = digits.trim_start_matches('0');
        if digits.is_empty() {
            return DecimalDigits {
                digits: "0".to_string(),
                exponent: 0,
            };
        }
        DecimalDigits {
            digits: digits.to_string(),
            exponent: exp - fraction.len() as i64,
        }
    }

    /// Round half-to-even to `dp` decimal places.
    pub(crate) fn round_decimal_digits(number: &DecimalDigits, dp: i64) -> DecimalDigits {
        let drop_count = -number.exponent - dp;
        if drop_count <= 0 {
            return number.clone();
        }
        let drop_count = drop_count as usize;
        let digits = format!(
            "{}{}",
            "0".repeat(drop_count.saturating_sub(number.digits.len())),
            number.digits
        );
        let (kept, dropped) = digits.split_at(digits.len() - drop_count);
        let last_kept = kept.bytes().last().map_or(0, |b| b - b'0');
        let first_dropped = dropped.as_bytes()[0];
        let round_up = first_dropped > b'5'
            || (first_dropped == b'5'
                && (dropped[1..].bytes().any(|b| b != b'0') || last_kept % 2 == 1));
        let mut kept = kept.to_string();
        if round_up {
            // Add one to the kept digits.
            let mut bytes = kept.into_bytes();
            let mut ii = bytes.len();
            while ii > 0 && bytes[ii - 1] == b'9' {
                bytes[ii - 1] = b'0';
                ii -= 1;
            }
            if ii == 0 {
                bytes.insert(0, b'1');
            } else {
                bytes[ii - 1] += 1;
            }
            kept = String::from_utf8(bytes).unwrap_or_default();
        }
        let trimmed = kept.trim_start_matches('0');
        DecimalDigits {
            digits: if trimmed.is_empty() {
                "0".to_string()
            } else {
                trimmed.to_string()
            },
            exponent: -dp,
        }
    }

    /// Write the digits out in full, never in exponent notation, with exactly
    /// `dp` decimal places. The digits must already be rounded to `dp`.
    pub(crate) fn decimal_digits_to_string(number: &DecimalDigits, dp: usize) -> String {
        let (integer_part, mut fractional_part) = if number.exponent >= 0 {
            (
                format!("{}{}", number.digits, "0".repeat(number.exponent as usize)),
                String::new(),
            )
        } else {
            let shift = (-number.exponent) as usize;
            let digits = format!(
                "{}{}",
                "0".repeat(shift.saturating_sub(number.digits.len())),
                number.digits
            );
            let split = digits.len() - shift;
            (digits[..split].to_string(), digits[split..].to_string())
        };
        let integer_part = integer_part.trim_start_matches('0');
        let integer_part = if integer_part.is_empty() {
            "0"
        } else {
            integer_part
        };
        if fractional_part.len() < dp {
            fractional_part.push_str(&"0".repeat(dp - fractional_part.len()));
        }
        if dp > 0 {
            format!("{integer_part}.{fractional_part}")
        } else {
            integer_part.to_string()
        }
    }
}

/// Built-in numeric functions
pub mod numeric {
    use super::*;

    /// $number(value) - Convert value to number
    /// Supports decimal, hex (0x), octal (0o), and binary (0b) formats
    pub fn number(value: &JValue) -> Result<JValue, FunctionError> {
        match value {
            // Already a number: jsonata-js returns it as it is, NaN and
            // Infinity included.
            JValue::Number(n) => Ok(JValue::Number(*n)),
            JValue::String(s) => {
                let trimmed = s.trim();

                // Try hex, octal, or binary format first (0x, 0o, 0b).
                // Reject '+'/'-' after the prefix (unlike i64::from_str_radix)
                // to match JS Number("0x+10") -> NaN -> D3030, and parse into
                // u128 so large hex literals (> i64::MAX) work.
                let parse_prefixed =
                    |stripped: &str, radix: u32| -> Result<JValue, FunctionError> {
                        if stripped.is_empty() || !stripped.chars().all(|c| c.is_digit(radix)) {
                            return Err(FunctionError::RuntimeError(format!(
                                "D3030: Cannot convert '{}' to number",
                                s
                            )));
                        }
                        let val = if let Ok(n) = u128::from_str_radix(stripped, radix) {
                            n as f64
                        } else {
                            // Overflowed u128: accumulate as f64
                            let r = radix as f64;
                            let mut acc = 0.0_f64;
                            for c in stripped.chars() {
                                acc = acc * r + c.to_digit(radix).unwrap_or(0) as f64;
                            }
                            acc
                        };
                        if !val.is_finite() {
                            return Err(FunctionError::RuntimeError(format!(
                                "D3030: Cannot convert '{}' to number",
                                s
                            )));
                        }
                        Ok(JValue::Number(val))
                    };

                if let Some(stripped) = trimmed
                    .strip_prefix("0x")
                    .or_else(|| trimmed.strip_prefix("0X"))
                {
                    return parse_prefixed(stripped, 16);
                } else if let Some(stripped) = trimmed
                    .strip_prefix("0o")
                    .or_else(|| trimmed.strip_prefix("0O"))
                {
                    return parse_prefixed(stripped, 8);
                } else if let Some(stripped) = trimmed
                    .strip_prefix("0b")
                    .or_else(|| trimmed.strip_prefix("0B"))
                {
                    return parse_prefixed(stripped, 2);
                }

                // Try decimal format
                match trimmed.parse::<f64>() {
                    Ok(n) => {
                        // Validate the number is finite
                        if !n.is_finite() {
                            return Err(FunctionError::RuntimeError(format!(
                                "D3030: Cannot convert '{}' to number",
                                s
                            )));
                        }
                        Ok(JValue::Number(n))
                    }
                    Err(_) => Err(FunctionError::RuntimeError(format!(
                        "D3030: Cannot convert '{}' to number",
                        s
                    ))),
                }
            }
            JValue::Bool(true) => Ok(JValue::Number(1.0)),
            JValue::Bool(false) => Ok(JValue::Number(0.0)),
            JValue::Null => Err(FunctionError::RuntimeError(
                "D3030: Cannot convert null to number".to_string(),
            )),
            _ => Err(FunctionError::RuntimeError(
                "D3030: Cannot convert array or object to number".to_string(),
            )),
        }
    }

    /// $sum(array) - Sum array of numbers
    pub fn sum(arr: &[JValue]) -> Result<JValue, FunctionError> {
        if arr.is_empty() {
            return Ok(JValue::Number(0.0));
        }

        let mut total = 0.0;
        for value in arr {
            match value {
                JValue::Number(n) => {
                    total += n;
                }
                _ => {
                    return Err(FunctionError::TypeError(format!(
                        "sum() requires all array elements to be numbers, got: {:?}",
                        value
                    )))
                }
            }
        }
        Ok(JValue::Number(total))
    }

    /// $abs(number) - Absolute value
    pub fn abs(n: f64) -> Result<JValue, FunctionError> {
        Ok(JValue::Number(n.abs()))
    }

    /// $floor(number) - Floor
    pub fn floor(n: f64) -> Result<JValue, FunctionError> {
        Ok(JValue::Number(n.floor()))
    }

    /// $ceil(number) - Ceiling
    pub fn ceil(n: f64) -> Result<JValue, FunctionError> {
        Ok(JValue::Number(n.ceil()))
    }

    /// $round(number, precision) - Round to precision using "round half to even" (banker's rounding)
    ///
    /// This implements the same rounding behavior as JSONata's JavaScript implementation,
    /// which rounds .5 values to the nearest even number.
    ///
    /// precision can be:
    /// - positive: round to that many decimal places (e.g., 2 -> 0.01)
    /// - zero or omitted: round to nearest integer
    /// - negative: round to powers of 10 (e.g., -2 -> nearest 100)
    pub fn round(n: f64, precision: Option<i32>) -> Result<JValue, FunctionError> {
        let prec = precision.unwrap_or(0);

        // Shift decimal place for precision (works for both positive and negative)
        let multiplier = 10_f64.powi(prec);
        let scaled = n * multiplier;

        // Implement round-half-to-even (banker's rounding)
        let floor_val = scaled.floor();
        let frac = scaled - floor_val;

        // Use a small epsilon for floating point comparison
        let epsilon = 1e-10;
        let result = if (frac - 0.5).abs() < epsilon {
            // Exactly at .5 (within tolerance) - round to even
            let floor_int = floor_val as i64;
            if floor_int % 2 == 0 {
                floor_val // floor is even, stay there
            } else {
                floor_val + 1.0 // floor is odd, round up to even
            }
        } else if frac > 0.5 {
            floor_val + 1.0 // round up
        } else {
            floor_val // round down
        };

        // Shift back
        let final_result = result / multiplier;

        Ok(JValue::Number(final_result))
    }

    /// $sqrt(number) - Square root
    pub fn sqrt(n: f64) -> Result<JValue, FunctionError> {
        if n < 0.0 {
            return Err(FunctionError::ArgumentError(format!(
                "D3060: The sqrt function cannot be applied to a negative number: {}",
                n
            )));
        }
        Ok(JValue::Number(n.sqrt()))
    }

    /// $power(base, exponent) - Power
    pub fn power(base: f64, exponent: f64) -> Result<JValue, FunctionError> {
        let result = base.powf(exponent);
        if result.is_nan() || result.is_infinite() {
            return Err(FunctionError::RuntimeError(format!(
                "D3061: The power function has resulted in a value that cannot be \
                 represented as a JSON number: base={}, exponent={}",
                base, exponent
            )));
        }
        Ok(JValue::Number(result))
    }

    /// $formatNumber(value, picture, options) - Format number with picture string
    /// Implements XPath F&O number formatting specification
    pub fn format_number(
        value: f64,
        picture: &str,
        options: Option<&JValue>,
    ) -> Result<JValue, FunctionError> {
        // Default format properties (can be overridden by options)
        let mut decimal_separator = '.';
        let mut grouping_separator = ',';
        let mut zero_digit = '0';
        let mut percent_symbol = "%".to_string();
        let mut per_mille_symbol = "\u{2030}".to_string();
        let mut nan_symbol = "NaN".to_string();
        let mut infinity_symbol = "Infinity".to_string();
        let digit_char = '#';
        let pattern_separator = ';';

        // Parse options if provided
        if let Some(JValue::Object(opts)) = options {
            if let Some(JValue::String(s)) = opts.get("decimal-separator") {
                decimal_separator = s.chars().next().unwrap_or('.');
            }
            if let Some(JValue::String(s)) = opts.get("grouping-separator") {
                grouping_separator = s.chars().next().unwrap_or(',');
            }
            if let Some(JValue::String(s)) = opts.get("zero-digit") {
                zero_digit = s.chars().next().unwrap_or('0');
            }
            if let Some(JValue::String(s)) = opts.get("percent") {
                percent_symbol = s.to_string();
            }
            if let Some(JValue::String(s)) = opts.get("per-mille") {
                per_mille_symbol = s.to_string();
            }
            if let Some(JValue::String(s)) = opts.get("NaN") {
                nan_symbol = s.to_string();
            }
            if let Some(JValue::String(s)) = opts.get("infinity") {
                infinity_symbol = s.to_string();
            }
        }

        // Split picture into sub-pictures (positive and negative patterns)
        let sub_pictures: Vec<&str> = picture.split(pattern_separator).collect();
        if sub_pictures.len() > 2 {
            return Err(FunctionError::ArgumentError(
                "D3080: Too many pattern separators in picture string".to_string(),
            ));
        }

        // Parse and analyze every sub-picture before formatting: jsonata-js
        // raises a bad picture's error (D3080-D3093) whatever the value.
        let mut pictures = Vec::with_capacity(sub_pictures.len());
        for sub_picture in &sub_pictures {
            pictures.push(parse_picture(
                sub_picture,
                decimal_separator,
                grouping_separator,
                zero_digit,
                digit_char,
                &percent_symbol,
                &per_mille_symbol,
            )?);
        }

        // Bullet 1: JSON can't hold NaN, but a caller's binding can. It is the
        // NaN property alone, with no prefix or suffix.
        if value.is_nan() {
            return Ok(JValue::string(nan_symbol));
        }

        // Bullet 2: a negative number uses the second sub-picture, or the
        // first with a minus sign before its prefix.
        let is_negative = value < 0.0;
        let (parts, minus) = match (is_negative, pictures.get(1)) {
            (true, Some(neg_parts)) => (neg_parts, ""),
            (true, None) => (&pictures[0], "-"),
            (false, _) => (&pictures[0], ""),
        };

        // Bullet 3: the chosen sub-picture's percent or per-mille scaling.
        let mut abs_value = value.abs();
        if parts.has_percent {
            abs_value *= 100.0;
        } else if parts.has_per_mille {
            abs_value *= 1000.0;
        }

        let formatted = apply_number_picture(
            abs_value,
            parts,
            decimal_separator,
            grouping_separator,
            zero_digit,
            &infinity_symbol,
        )?;
        let result = format!("{}{}{}{}", minus, parts.prefix, formatted, parts.suffix);

        Ok(JValue::string(result))
    }

    /// Helper to check if a character is in the digit family (0-9 or custom zero-digit family)
    fn is_digit_in_family(c: char, zero_digit: char) -> bool {
        if c.is_ascii_digit() {
            return true;
        }
        // Check if c is in custom digit family (zero_digit to zero_digit+9)
        let zero_code = zero_digit as u32;
        let c_code = c as u32;
        c_code >= zero_code && c_code < zero_code + 10
    }

    /// Parse a picture string into its components
    fn parse_picture(
        picture: &str,
        decimal_sep: char,
        grouping_sep: char,
        zero_digit: char,
        digit_char: char,
        percent_symbol: &str,
        per_mille_symbol: &str,
    ) -> Result<PictureParts, FunctionError> {
        // Work with character vectors to avoid UTF-8 byte boundary issues
        let chars: Vec<char> = picture.chars().collect();

        // Find prefix (chars before any active char)
        // Active chars for prefix/suffix: decimal sep, grouping sep, digit char, or digit family members
        // NOTE: 'e'/'E' are NOT included here to avoid treating them as exponent markers in prefix/suffix
        let prefix_end = chars
            .iter()
            .position(|&c| {
                c == decimal_sep
                    || c == grouping_sep
                    || c == digit_char
                    || is_digit_in_family(c, zero_digit)
            })
            // No active character at all means there is no prefix -- the whole
            // sub-picture is the active part, which is what makes `"k"` a
            // D3086 (a passive character in the active part) rather than
            // vanishing into a prefix. jsonata-js's prefix scan returns "" when
            // its loop finds nothing.
            .unwrap_or(0);
        let prefix: String = chars[..prefix_end].iter().collect();

        // Find suffix (chars after last active char)
        let suffix_start = chars
            .iter()
            .rposition(|&c| {
                c == decimal_sep
                    || c == grouping_sep
                    || c == digit_char
                    || is_digit_in_family(c, zero_digit)
            })
            .map(|pos| pos + 1)
            .unwrap_or(chars.len());
        let suffix: String = chars[suffix_start..].iter().collect();

        // Active part (between prefix and suffix)
        let active: String = chars[prefix_end..suffix_start].iter().collect();

        // Check for exponential notation (e.g., "00.000e0")
        let exponent_pos = active.find('e').or_else(|| active.find('E'));
        let (mantissa_part, exponent_part): (String, String) = if let Some(pos) = exponent_pos {
            (active[..pos].to_string(), active[pos + 1..].to_string())
        } else {
            (active.clone(), String::new())
        };

        // Split mantissa into integer and fractional parts using character positions
        let mantissa_chars: Vec<char> = mantissa_part.chars().collect();
        let decimal_pos = mantissa_chars.iter().position(|&c| c == decimal_sep);
        let (integer_part, fractional_part): (String, String) = if let Some(pos) = decimal_pos {
            (
                mantissa_chars[..pos].iter().collect(),
                mantissa_chars[pos + 1..].iter().collect(),
            )
        } else {
            (mantissa_part.clone(), String::new())
        };

        // Picture-string validation, F&O 4.7.3.
        //
        // jsonata-js runs EVERY check in sequence, each assigning to one
        // `error` variable, and raises whatever is left at the end -- so the
        // LAST failing check names the error, not the first. These used to
        // return early, which reported an earlier check's code: `"k"` fails
        // both D3085 (no digit) and D3086 (passive character), and the
        // reference calls it D3086. Order below mirrors the reference's
        // exactly; do not sort it (#135).
        let has_percent = picture.contains(percent_symbol);
        let has_per_mille = picture.contains(per_mille_symbol);
        let has_digit_in_integer = integer_part
            .chars()
            .any(|c| is_digit_in_family(c, zero_digit) || c == digit_char);
        let has_digit_in_fractional = fractional_part
            .chars()
            .any(|c| is_digit_in_family(c, zero_digit) || c == digit_char);

        let mut error: Option<String> = None;

        if active.matches(decimal_sep).count() > 1 {
            error = Some("D3081: Multiple decimal separators in picture".to_string());
        }
        if picture.matches(percent_symbol).count() > 1 {
            error = Some("D3082: Multiple percent signs in picture".to_string());
        }
        if picture.matches(per_mille_symbol).count() > 1 {
            error = Some("D3083: Multiple per-mille signs in picture".to_string());
        }
        if has_percent && has_per_mille {
            error = Some("D3084: Cannot have both percent and per-mille in picture".to_string());
        }
        if !has_digit_in_integer && !has_digit_in_fractional {
            error = Some("D3085: Picture must contain at least one digit".to_string());
        }
        // Every character of the active part must be active. Percent and
        // per-mille are deliberately NOT active characters, which is why a
        // picture of only `%%` ends up here rather than at D3082.
        let valid_chars = [decimal_sep, grouping_sep, zero_digit, digit_char, 'e', 'E'];
        if let Some(c) = active
            .chars()
            .find(|&c| !is_digit_in_family(c, zero_digit) && !valid_chars.contains(&c))
        {
            error = Some(format!("D3086: Invalid character in picture: '{}'", c));
        }
        if let Some(pos) = decimal_pos {
            let adjacent = (pos > 0 && active.chars().nth(pos - 1) == Some(grouping_sep))
                || (pos + 1 < active.chars().count()
                    && active.chars().nth(pos + 1) == Some(grouping_sep));
            if adjacent {
                error = Some("D3087: Grouping separator adjacent to decimal separator".to_string());
            }
        } else if !integer_part.is_empty() && integer_part.ends_with(grouping_sep) {
            error = Some("D3088: Integer part ends with grouping separator".to_string());
        }
        if picture.contains(&format!("{}{}", grouping_sep, grouping_sep)) {
            error = Some("D3089: Consecutive grouping separators in picture".to_string());
        }
        let mut seen_zero_in_integer = false;
        for c in integer_part.chars() {
            if is_digit_in_family(c, zero_digit) {
                seen_zero_in_integer = true;
            } else if c == digit_char && seen_zero_in_integer {
                error = Some("D3090: Optional digit (#) cannot appear after mandatory digit (0) in integer part".to_string());
                break;
            }
        }
        let mut seen_hash_in_fractional = false;
        for c in fractional_part.chars() {
            if c == digit_char {
                seen_hash_in_fractional = true;
            } else if is_digit_in_family(c, zero_digit) && seen_hash_in_fractional {
                error = Some("D3091: Mandatory digit (0) cannot appear after optional digit (#) in fractional part".to_string());
                break;
            }
        }
        let exponent_exists = exponent_pos.is_some();
        if exponent_exists && !exponent_part.is_empty() && (has_percent || has_per_mille) {
            error =
                Some("D3092: Percent/per-mille not allowed with exponential notation".to_string());
        }
        if exponent_exists
            && (exponent_part.is_empty()
                || exponent_part
                    .chars()
                    .any(|c| !is_digit_in_family(c, zero_digit)))
        {
            error = Some("D3093: Exponent must contain only digit characters".to_string());
        }

        if let Some(code) = error {
            return Err(FunctionError::ArgumentError(code));
        }

        // Count minimum integer digits (mandatory digits in digit family)
        let min_integer_digits = integer_part
            .chars()
            .filter(|&c| is_digit_in_family(c, zero_digit))
            .count();

        // Count minimum and maximum fractional digits
        let min_fractional_digits = fractional_part
            .chars()
            .filter(|&c| is_digit_in_family(c, zero_digit))
            .count();
        let max_fractional_digits = fractional_part
            .chars()
            .filter(|&c| is_digit_in_family(c, zero_digit) || c == digit_char)
            .count();

        // F&O 4.7.4's adjustments, which jsonata-js applies verbatim. They are
        // what makes `#` an *optional* integer digit: `"#.#"` leaves
        // `min_integer_digits` at 0, so `$formatNumber(0.25, "#.#")` is ".2"
        // with no leading zero, while the third rule below still guarantees a
        // fractional digit so it is not the empty string.
        //
        // `scaling_factor` is captured from the UNADJUSTED count -- it drives
        // the exponent, and taking it after the adjustments would move the
        // decimal point.
        let scaling_factor = min_integer_digits;
        let exponent_present = exponent_pos.is_some();
        let (mut min_integer_digits, mut min_fractional_digits, mut max_fractional_digits) = (
            min_integer_digits,
            min_fractional_digits,
            max_fractional_digits,
        );
        if min_integer_digits == 0 && max_fractional_digits == 0 {
            if exponent_present {
                min_fractional_digits = 1;
                max_fractional_digits = 1;
            } else {
                min_integer_digits = 1;
            }
        }
        if exponent_present && min_integer_digits == 0 && integer_part.contains(digit_char) {
            min_integer_digits = 1;
        }
        if min_integer_digits == 0 && min_fractional_digits == 0 {
            min_fractional_digits = 1;
        }

        // No invented precision. jsonata-js derives the fractional digit counts
        // solely from the digit characters in the picture's fractional part, so
        // a picture like "0." has ZERO fractional digits -- which means the
        // value is rounded to an integer and no separator is shown:
        // `$formatNumber(1.5, "0.")` is "2", not "1.5" (#136).

        // Find grouping positions in integer part in a single O(N) reverse pass.
        let mut grouping_positions = Vec::new();
        let mut digits_to_right = 0usize;
        for c in integer_part.chars().rev() {
            if c == grouping_sep {
                grouping_positions.push(digits_to_right);
            } else if is_digit_in_family(c, zero_digit) || c == digit_char {
                digits_to_right += 1;
            }
        }
        grouping_positions.reverse();

        // Check if grouping is regular (all multiples 1..=k of GCD).
        let regular_grouping = if grouping_positions.is_empty() {
            0
        } else {
            fn gcd(mut a: usize, mut b: usize) -> usize {
                while b != 0 {
                    let t = b;
                    b = a % b;
                    a = t;
                }
                a
            }
            let factor = grouping_positions.iter().copied().fold(0usize, gcd);
            if factor == 0 {
                0
            } else {
                let pos_set: std::collections::HashSet<usize> =
                    grouping_positions.iter().copied().collect();
                if pos_set.len() == grouping_positions.len()
                    && (1..=grouping_positions.len()).all(|k| pos_set.contains(&(k * factor)))
                {
                    factor
                } else {
                    0 // Irregular grouping
                }
            }
        };

        // Find grouping positions in fractional part in a single O(N) pass.
        let mut fractional_grouping_positions = Vec::new();
        let mut digits_to_left = 0usize;
        for c in fractional_part.chars() {
            if c == grouping_sep {
                fractional_grouping_positions.push(digits_to_left);
            } else if is_digit_in_family(c, zero_digit) || c == digit_char {
                digits_to_left += 1;
            }
        }

        // Process exponent part if present (recognize both ASCII and custom digit families)
        let min_exponent_digits = if !exponent_part.is_empty() {
            exponent_part
                .chars()
                .filter(|&c| is_digit_in_family(c, zero_digit))
                .count()
        } else {
            0
        };

        Ok(PictureParts {
            prefix,
            suffix,
            min_integer_digits,
            min_fractional_digits,
            max_fractional_digits,
            grouping_positions,
            fractional_grouping_positions,
            regular_grouping,
            has_percent,
            has_per_mille,
            min_exponent_digits,
            scaling_factor,
        })
    }

    /// Apply the picture pattern to format a number
    fn apply_number_picture(
        value: f64,
        parts: &PictureParts,
        decimal_sep: char,
        grouping_sep: char,
        zero_digit: char,
        infinity_symbol: &str,
    ) -> Result<String, FunctionError> {
        // Bullet 4: an infinite value, which includes a finite one that
        // overflowed when scaled for a percent or per-mille sign.
        if value.is_infinite() {
            return Ok(infinity_symbol.to_string());
        }
        // Bullets 5 and 6 work on the decimal digits of the number, not on
        // the double, so that scaling the mantissa and rounding it are both
        // exact (jsonata-js #868).
        let mut mantissa = decimal::decimal_digits(value);
        let mut exponent: Option<i64> = None;
        let scaling_factor = parts.scaling_factor as i64;
        if parts.min_exponent_digits > 0 {
            // mantissa * 10^exponent = value, with `scaling_factor` digits
            // before the mantissa's decimal point. Zero keeps exponent 0.
            let e = if mantissa.digits == "0" {
                0
            } else {
                mantissa.digits.len() as i64 + mantissa.exponent - scaling_factor
            };
            mantissa.exponent -= e;
            exponent = Some(e);
        }
        let dp = parts.max_fractional_digits as i64;
        let mut rounded = decimal::round_decimal_digits(&mantissa, dp);
        if let Some(e) = exponent.as_mut() {
            if rounded.digits != "0"
                && rounded.digits.len() as i64 + rounded.exponent > scaling_factor
            {
                // Rounding carried the mantissa up to 10^scaling_factor, so
                // divide it by ten.
                rounded = decimal::round_decimal_digits(
                    &decimal::DecimalDigits {
                        digits: rounded.digits,
                        exponent: rounded.exponent - 1,
                    },
                    dp,
                );
                *e += 1;
            }
        }
        let num_str = decimal::decimal_digits_to_string(&rounded, parts.max_fractional_digits);

        // Split into integer and fractional parts on ASCII '.' before applying
        // `decimal_sep` (which may be a multi-byte UTF-8 character).
        let (int_slice, frac_slice) = match num_str.split_once('.') {
            Some((int_s, frac_s)) => (int_s, frac_s),
            None => (num_str.as_str(), ""),
        };
        let int_trimmed = int_slice.trim_start_matches('0');
        let int_trimmed = if int_trimmed.is_empty() {
            "0"
        } else {
            int_trimmed
        };
        let mut integer_str = if int_trimmed == "0" && parts.min_integer_digits == 0 {
            String::new()
        } else if int_trimmed.len() < parts.min_integer_digits {
            let pad = parts.min_integer_digits - int_trimmed.len();
            let mut s = String::with_capacity(parts.min_integer_digits);
            for _ in 0..pad {
                s.push('0');
            }
            s.push_str(int_trimmed);
            s
        } else {
            int_trimmed.to_string()
        };

        // Strip trailing zeros from fractional part, then pad to minimum size.
        let mut fractional_str = frac_slice.trim_end_matches('0').to_string();
        if fractional_str.len() < parts.min_fractional_digits {
            let pad = parts.min_fractional_digits - fractional_str.len();
            fractional_str.reserve(pad);
            for _ in 0..pad {
                fractional_str.push('0');
            }
        }

        // Add grouping separators to integer part
        if let Some(est_seps) = integer_str.len().checked_div(parts.regular_grouping) {
            // Regular grouping (e.g., every 3 digits for "#,###")
            let chars: Vec<char> = integer_str.chars().collect();
            let mut grouped =
                String::with_capacity(integer_str.len() + est_seps * grouping_sep.len_utf8());
            for (i, &c) in chars.iter().enumerate() {
                grouped.push(c);
                let pos_from_right = chars.len() - i - 1;
                if pos_from_right > 0 && pos_from_right.is_multiple_of(parts.regular_grouping) {
                    grouped.push(grouping_sep);
                }
            }
            integer_str = grouped;
        } else if !parts.grouping_positions.is_empty() {
            // Irregular grouping (e.g., "9,99,999")
            let pos_set: std::collections::HashSet<usize> =
                parts.grouping_positions.iter().copied().collect();
            let chars: Vec<char> = integer_str.chars().collect();
            let mut grouped =
                String::with_capacity(integer_str.len() + pos_set.len() * grouping_sep.len_utf8());
            for (i, &c) in chars.iter().enumerate() {
                grouped.push(c);
                let pos_from_right = chars.len() - i - 1;
                if pos_set.contains(&pos_from_right) {
                    grouped.push(grouping_sep);
                }
            }
            integer_str = grouped;
        }

        // Add grouping separators to fractional part
        if !parts.fractional_grouping_positions.is_empty() {
            let pos_set: std::collections::HashSet<usize> = parts
                .fractional_grouping_positions
                .iter()
                .copied()
                .collect();
            let chars: Vec<char> = fractional_str.chars().collect();
            let mut grouped = String::with_capacity(
                fractional_str.len() + pos_set.len() * grouping_sep.len_utf8(),
            );
            for (i, &c) in chars.iter().enumerate() {
                grouped.push(c);
                // For fractional grouping, positions are counted from the left
                let pos_from_left = i + 1;
                if pos_set.contains(&pos_from_left) {
                    grouped.push(grouping_sep);
                }
            }
            fractional_str = grouped;
        }

        // Combine integer and fractional parts
        // The separator is shown only when there are fractional digits to
        // show -- not merely because the picture contained one.
        let mut result = if !fractional_str.is_empty() {
            format!("{}{}{}", integer_str, decimal_sep, fractional_str)
        } else {
            integer_str
        };

        // Convert digits to custom zero-digit base if needed (mantissa part)
        if zero_digit != '0' {
            let zero_code = zero_digit as u32;
            result = result
                .chars()
                .map(|c| {
                    if c.is_ascii_digit() {
                        let digit_value = c as u32 - '0' as u32;
                        char::from_u32(zero_code + digit_value).unwrap_or(c)
                    } else {
                        c
                    }
                })
                .collect();
        }

        // Append exponent if present
        if let Some(exp) = exponent {
            // Format exponent with minimum digits
            let exp_str = format!("{:0width$}", exp.abs(), width = parts.min_exponent_digits);

            // Convert exponent digits to custom zero-digit base if needed
            let exp_formatted = if zero_digit != '0' {
                let zero_code = zero_digit as u32;
                exp_str
                    .chars()
                    .map(|c| {
                        if c.is_ascii_digit() {
                            let digit_value = c as u32 - '0' as u32;
                            char::from_u32(zero_code + digit_value).unwrap_or(c)
                        } else {
                            c
                        }
                    })
                    .collect()
            } else {
                exp_str
            };

            // Append 'e' and exponent (with sign if negative)
            result.push('e');
            if exp < 0 {
                result.push('-');
            }
            result.push_str(&exp_formatted);
        }

        Ok(result)
    }

    /// Holds parsed picture pattern components
    #[derive(Debug)]
    struct PictureParts {
        prefix: String,
        suffix: String,
        min_integer_digits: usize,
        min_fractional_digits: usize,
        max_fractional_digits: usize,
        grouping_positions: Vec<usize>,
        fractional_grouping_positions: Vec<usize>,
        regular_grouping: usize,
        has_percent: bool,
        has_per_mille: bool,
        min_exponent_digits: usize,
        scaling_factor: usize,
    }

    /// Round a finite f64 to the nearest integer using round-half-to-even
    /// (banker's rounding), matching jsonata-js's `round(n, 0)`.
    pub(crate) fn round_half_even_f64(value: f64) -> f64 {
        let rounded = value.round_ties_even();
        if rounded == 0.0 {
            0.0
        } else {
            rounded
        }
    }

    /// $formatBase(value, radix) - Convert number to string in specified base
    /// radix defaults to 10, must be between 2 and 36
    pub fn format_base(value: f64, radix: Option<i64>) -> Result<JValue, FunctionError> {
        // Default radix is 10
        let radix = radix.unwrap_or(10);

        // Validate radix is between 2 and 36
        if !(2..=36).contains(&radix) {
            return Err(FunctionError::ArgumentError(format!(
                "D3100: Radix must be between 2 and 36, got {}",
                radix
            )));
        }

        if !value.is_finite() {
            return Ok(JValue::string(if value.is_nan() {
                "NaN"
            } else if value.is_sign_negative() {
                "-Infinity"
            } else {
                "Infinity"
            }));
        }

        // Round to nearest integer using banker's rounding (round-half-to-even),
        // matching jsonata-js `functions.js:formatBase`.
        let rounded = round_half_even_f64(value);
        let is_negative = rounded < 0.0;
        let abs_f = rounded.abs();

        // Convert to string in specified base without O(N^2) insert(0, ...)
        // and without i64 saturation for large values.
        const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
        let mut buf: Vec<u8> = Vec::new();

        if abs_f == 0.0 {
            buf.push(b'0');
        } else if abs_f < (1u128 << 127) as f64 {
            let mut val = abs_f as u128;
            let base = radix as u128;
            while val > 0 {
                let digit = (val % base) as usize;
                buf.push(DIGITS[digit]);
                val /= base;
            }
        } else {
            let base = radix as f64;
            let mut val = abs_f;
            while val >= 1.0 {
                let digit = (val % base) as usize;
                buf.push(DIGITS[digit.min(35)]);
                val = (val / base).floor();
            }
        }

        if is_negative {
            buf.push(b'-');
        }
        buf.reverse();
        let result = String::from_utf8(buf).expect("ASCII base digits");
        Ok(JValue::string(result))
    }
}

/// Built-in array functions
pub mod array {
    use super::*;

    /// $count(array) - Count array elements
    pub fn count(arr: &[JValue]) -> Result<JValue, FunctionError> {
        Ok(JValue::Number(arr.len() as f64))
    }

    /// $append(array1, array2) - Append arrays/values
    pub fn append(arr1: &[JValue], val: &JValue) -> Result<JValue, FunctionError> {
        let mut result = arr1.to_vec();
        match val {
            JValue::Array(arr2) => result.extend(arr2.iter().cloned()),
            other => result.push(other.clone()),
        }
        Ok(JValue::array(result))
    }

    /// $reverse(array) - Reverse array
    pub fn reverse(arr: &[JValue]) -> Result<JValue, FunctionError> {
        let mut result = arr.to_vec();
        result.reverse();
        Ok(JValue::array(result))
    }

    /// $sort(array) - Sort array
    pub fn sort(arr: &[JValue]) -> Result<JValue, FunctionError> {
        let mut result = arr.to_vec();

        // Check if all elements are of comparable types
        let all_numbers = result.iter().all(|v| matches!(v, JValue::Number(_)));
        let all_strings = result.iter().all(|v| matches!(v, JValue::String(_)));

        if all_numbers {
            result.sort_by(|a, b| {
                let a_num = a.as_f64().unwrap();
                let b_num = b.as_f64().unwrap();
                // Use total_cmp so NaN values satisfy strict weak ordering and
                // cannot trigger a driftsort comparator-consistency panic.
                a_num.total_cmp(&b_num)
            });
        } else if all_strings {
            result.sort_by(|a, b| {
                let a_str = a.as_str().unwrap();
                let b_str = b.as_str().unwrap();
                a_str.cmp(b_str)
            });
        } else if result.len() < 2 {
            // Nothing to compare, so the element type does not matter:
            // `$sort(true)` is `[true]`. The signature's `a` type wraps a
            // scalar into a singleton before we get here.
        } else {
            return Err(FunctionError::TypeError(
                "D3070: The single argument form of the sort function can only be applied to an \
                 array of strings or an array of numbers.  Use the second argument to specify a \
                 comparison function"
                    .to_string(),
            ));
        }

        Ok(JValue::array(result))
    }

    /// $distinct(array) - Get unique elements
    pub fn distinct(arr: &[JValue]) -> Result<JValue, FunctionError> {
        distinct_checked(arr, || Ok::<(), FunctionError>(()))
    }

    /// A borrowed key for scalar values whose equality can be hashed.
    /// JSONata numbers compare by value, so the two signs of zero share a key.
    #[derive(PartialEq, Eq, Hash)]
    enum ScalarKey<'a> {
        Null,
        Bool(bool),
        Number(u64),
        String(&'a str),
    }

    fn scalar_key(value: &JValue) -> Option<ScalarKey<'_>> {
        match value {
            JValue::Null => Some(ScalarKey::Null),
            JValue::Bool(b) => Some(ScalarKey::Bool(*b)),
            JValue::Number(n) if !n.is_nan() => {
                Some(ScalarKey::Number(if *n == 0.0 { 0 } else { n.to_bits() }))
            }
            JValue::String(s) => Some(ScalarKey::String(s)),
            _ => None,
        }
    }

    /// A long input can still repeat just a few keys. Pay for hashing only
    /// when the number of distinct scalars would make scans expensive.
    enum ScalarIndex<'a> {
        Small(Vec<ScalarKey<'a>>),
        Large(std::collections::HashSet<ScalarKey<'a>>),
    }

    impl<'a> ScalarIndex<'a> {
        fn insert(&mut self, key: ScalarKey<'a>) -> bool {
            match self {
                Self::Large(keys) => keys.insert(key),
                Self::Small(keys) => {
                    if keys.contains(&key) {
                        return false;
                    }
                    keys.push(key);
                    if keys.len() > 16 {
                        let index = keys.drain(..).collect();
                        *self = Self::Large(index);
                    }
                    true
                }
            }
        }
    }

    /// Check cancellation and timeouts before each element, including duplicates.
    pub(crate) fn distinct_checked<E: From<FunctionError>>(
        arr: &[JValue],
        mut check: impl FnMut() -> Result<(), E>,
    ) -> Result<JValue, E> {
        let mut result = Vec::new();
        let mut seen = Vec::new();
        let mut scalars = ScalarIndex::Small(Vec::new());

        for value in arr {
            check()?;
            if let Some(key) = scalar_key(value) {
                if scalars.insert(key) {
                    result.push(value.clone());
                }
                continue;
            }
            // Materialize a lazy element before comparing so an unconvertible
            // Python value raises `TypeError` here instead of being silently
            // treated as "always distinct from everything else" -- `values_equal`'s
            // lazy arms return `false` (not-equal) on conversion failure, by
            // design (see its doc comment), which would let two references to
            // the very same unconvertible value (e.g. two aliases of one
            // Python `set`-valued field) both survive dedup.
            #[cfg(feature = "python")]
            let compare_value = match value {
                JValue::LazyPyDict(lazy) => JValue::Object(
                    lazy.to_object()
                        .map_err(|e| FunctionError::PyConversionError(e.0))?,
                ),
                other => other.clone(),
            };
            #[cfg(not(feature = "python"))]
            let compare_value = value.clone();

            if !seen.iter().any(|v| values_equal(&compare_value, v)) {
                seen.push(compare_value);
                result.push(value.clone());
            }
        }

        Ok(JValue::array(result))
    }

    /// $exists(value) - Check if value exists (not null/undefined)
    pub fn exists(value: &JValue) -> Result<JValue, FunctionError> {
        // Only a *missing* value is absent. An explicit null exists.
        let is_missing = value.is_undefined();
        Ok(JValue::Bool(!is_missing))
    }

    /// Compare two JSON values for deep equality (JSONata semantics)
    ///
    /// Cannot return `Result`, so a lazy-conversion failure in the `LazyPyDict` arms
    /// below is swallowed and yields `false` (not-equal), by design -- callers that need
    /// the failure to surface as a Python `TypeError` (the `=`/`!=`/`in` operators) must
    /// call `evaluator::normalize_lazy` on their operands *before* calling this function.
    pub fn values_equal(a: &JValue, b: &JValue) -> bool {
        match (a, b) {
            (JValue::Null, JValue::Null) => true,
            (JValue::Bool(a), JValue::Bool(b)) => a == b,
            (JValue::Number(a), JValue::Number(b)) => a == b,
            (JValue::String(a), JValue::String(b)) => a == b,
            (JValue::Array(a), JValue::Array(b)) => with_stack(|| {
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| values_equal(x, y))
            }),
            (JValue::Object(a), JValue::Object(b)) => with_stack(|| {
                a.len() == b.len()
                    && a.iter()
                        .all(|(k, v)| b.get(k).is_some_and(|v2| values_equal(v, v2)))
            }),
            #[cfg(feature = "python")]
            (JValue::LazyPyDict(x), JValue::Object(bm)) => x.to_object_ref().is_some_and(|am| {
                am.len() == bm.len()
                    && am
                        .iter()
                        .all(|(k, v)| bm.get(k).is_some_and(|v2| values_equal(v, v2)))
            }),
            #[cfg(feature = "python")]
            (JValue::Object(am), JValue::LazyPyDict(y)) => y.to_object_ref().is_some_and(|bm| {
                am.len() == bm.len()
                    && am
                        .iter()
                        .all(|(k, v)| bm.get(k).is_some_and(|v2| values_equal(v, v2)))
            }),
            #[cfg(feature = "python")]
            (JValue::LazyPyDict(x), JValue::LazyPyDict(y)) => {
                // Pointer-identity fast path (mirrors `PartialEq for JValue`): the same
                // wrapped Python dict is trivially equal to itself without touching any
                // (possibly unconvertible) field content.
                std::rc::Rc::ptr_eq(x, y)
                    || x.same_object(y)
                    || x.to_object_ref().is_some_and(|am| {
                        y.to_object_ref().is_some_and(|bm| {
                            am.len() == bm.len()
                                && am
                                    .iter()
                                    .all(|(k, v)| bm.get(k).is_some_and(|v2| values_equal(v, v2)))
                        })
                    })
            }
            _ => false,
        }
    }

    /// $shuffle(array) - Randomly shuffle array elements
    /// Uses Fisher-Yates (inside-out variant) algorithm
    pub fn shuffle(arr: &[JValue]) -> Result<JValue, FunctionError> {
        if arr.len() <= 1 {
            return Ok(JValue::array(arr.to_vec()));
        }

        use rand::seq::SliceRandom;

        let mut result = arr.to_vec();
        let mut rng = rand::rng();
        result.shuffle(&mut rng);

        Ok(JValue::array(result))
    }
}

/// Built-in object functions
pub mod object {
    use super::*;

    /// $spread(object) - Spread object into array of key-value pairs
    pub fn spread(obj: &IndexMap<String, JValue>) -> Result<JValue, FunctionError> {
        // Each key-value pair becomes a single-key object: {"key": value}
        let pairs: Vec<JValue> = obj
            .iter()
            .map(|(k, v)| {
                let mut pair = IndexMap::new();
                pair.insert(k.clone(), v.clone());
                JValue::object(pair)
            })
            .collect();
        Ok(JValue::array(pairs))
    }

    /// $merge(objects) - Merge multiple objects
    pub fn merge(objects: &[JValue]) -> Result<JValue, FunctionError> {
        let mut result = IndexMap::new();

        for obj in objects {
            #[cfg(feature = "python")]
            if let JValue::LazyPyDict(lazy) = obj {
                match lazy.to_object_ref() {
                    Some(map) => {
                        for (k, v) in map.iter() {
                            result.insert(k.clone(), v.clone());
                        }
                        continue;
                    }
                    None => {
                        return Err(FunctionError::TypeError(
                            "merge() argument could not be converted".to_string(),
                        ))
                    }
                }
            }
            match obj {
                JValue::Object(map) => {
                    for (k, v) in map.iter() {
                        result.insert(k.clone(), v.clone());
                    }
                }
                _ => {
                    return Err(FunctionError::TypeError(
                        "merge() requires all arguments to be objects".to_string(),
                    ))
                }
            }
        }

        Ok(JValue::object(result))
    }
}

/// Encoding/decoding functions
pub mod encoding {
    use super::*;
    use base64::{engine::general_purpose, Engine as _};

    /// Decode base64 the way Node's `Buffer.from(str, 'base64')` does, which
    /// is what jsonata-js delegates to.
    ///
    /// Node never rejects input. It ignores every character outside the
    /// alphabet, stops at the first padding character, accepts the URL-safe
    /// alphabet alongside the standard one, and drops an incomplete trailing
    /// quantum instead of erroring -- so `$base64decode("a")` is "" and
    /// `$base64decode("YQ")` is "a". A strict decoder rejects all of those.
    fn lenient_base64_bytes(s: &str) -> Vec<u8> {
        let sextet = |c: char| -> Option<u8> {
            match c {
                'A'..='Z' => Some(c as u8 - b'A'),
                'a'..='z' => Some(c as u8 - b'a' + 26),
                '0'..='9' => Some(c as u8 - b'0' + 52),
                '+' | '-' => Some(62),
                '/' | '_' => Some(63),
                _ => None,
            }
        };

        let mut out = Vec::new();
        let mut acc: u32 = 0;
        let mut bits = 0u32;
        for c in s.chars() {
            if c == '=' {
                break;
            }
            let Some(v) = sextet(c) else { continue };
            acc = (acc << 6) | u32::from(v);
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push(((acc >> bits) & 0xff) as u8);
            }
        }
        // Whatever is left is an incomplete byte and is discarded, which is
        // why a lone trailing character contributes nothing.
        out
    }

    pub fn base64encode(s: &str) -> Result<JValue, FunctionError> {
        // An unpaired surrogate has no UTF-8 form; encode it as U+FFFD, as a
        // JavaScript UTF-8 encoder does.
        let text = crate::surrogate::replace_lone_surrogates(s);
        let encoded = general_purpose::STANDARD.encode(text.as_bytes());
        Ok(JValue::string(encoded))
    }

    /// $base64decode(string) - Decode base64 string
    pub fn base64decode(s: &str) -> Result<JValue, FunctionError> {
        let bytes = lenient_base64_bytes(s);
        match String::from_utf8(bytes) {
            Ok(decoded) => Ok(JValue::string(decoded)),
            // The decoded bytes are not text. jsonata-js reads them as latin1
            // and always produces *a* string, which round-trips ASCII but
            // mangles everything else -- `$base64decode($base64encode("\u{1f642}"))`
            // is "=B" there. Raising instead is a deliberate divergence; see
            // issue #126 group 3.
            Err(_) => Err(FunctionError::RuntimeError(
                "Invalid UTF-8 in decoded base64".to_string(),
            )),
        }
    }

    /// What JavaScript's `encodeURIComponent` encodes: everything but
    /// letters, digits and `-_.!~*'()`.
    const URI_COMPONENT: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'!')
        .remove(b'~')
        .remove(b'*')
        .remove(b'\'')
        .remove(b'(')
        .remove(b')');

    /// What JavaScript's `encodeURI` encodes: as `encodeURIComponent`, but
    /// keeping the characters that give a URL its structure, `;,/?:@&=+$#`.
    const URI: &percent_encoding::AsciiSet = &URI_COMPONENT
        .remove(b';')
        .remove(b',')
        .remove(b'/')
        .remove(b'?')
        .remove(b':')
        .remove(b'@')
        .remove(b'&')
        .remove(b'=')
        .remove(b'+')
        .remove(b'$')
        .remove(b'#');

    /// $encodeUrlComponent(string) - Encode URL component, as jsonata-js
    /// does with `encodeURIComponent`
    pub fn encode_url_component(s: &str) -> Result<JValue, FunctionError> {
        unpaired_surrogate_is_malformed_url(s, "encodeUrlComponent")?;
        let encoded = percent_encoding::utf8_percent_encode(s, URI_COMPONENT).to_string();
        Ok(JValue::string(encoded))
    }

    /// JavaScript's `encodeURI` and `encodeURIComponent` throw on an unpaired
    /// surrogate, which jsonata-js reports as D3140.
    fn unpaired_surrogate_is_malformed_url(s: &str, function: &str) -> Result<(), FunctionError> {
        if crate::surrogate::contains_lone_surrogate(s) {
            return Err(FunctionError::RuntimeError(format!(
                "D3140: Malformed URL passed to ${}(): \"{}\"",
                function,
                crate::surrogate::escape_lone_surrogates(s)
            )));
        }
        Ok(())
    }

    /// $decodeUrlComponent(string) - Decode URL component
    pub fn decode_url_component(s: &str) -> Result<JValue, FunctionError> {
        match percent_encoding::percent_decode_str(s).decode_utf8() {
            Ok(decoded) => Ok(JValue::string(decoded.to_string())),
            // jsonata-js reports every malformed-URL failure as D3140, naming
            // the function and quoting the offending value.
            Err(_) => Err(FunctionError::RuntimeError(format!(
                "D3140: Malformed URL passed to ${}(): \"{}\"",
                "decodeUrlComponent", s
            ))),
        }
    }

    /// $encodeUrl(string) - Encode a full URL, as jsonata-js does with
    /// `encodeURI`, keeping the characters of its structure
    pub fn encode_url(s: &str) -> Result<JValue, FunctionError> {
        unpaired_surrogate_is_malformed_url(s, "encodeUrl")?;
        let encoded = percent_encoding::utf8_percent_encode(s, URI).to_string();
        Ok(JValue::string(encoded))
    }

    /// $decodeUrl(string) - Decode full URL
    pub fn decode_url(s: &str) -> Result<JValue, FunctionError> {
        match percent_encoding::percent_decode_str(s).decode_utf8() {
            Ok(decoded) => Ok(JValue::string(decoded.to_string())),
            // jsonata-js reports every malformed-URL failure as D3140, naming
            // the function and quoting the offending value.
            Err(_) => Err(FunctionError::RuntimeError(format!(
                "D3140: Malformed URL passed to ${}(): \"{}\"",
                "decodeUrl", s
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod decimal_digits {
        use super::super::decimal::*;

        fn dd(digits: &str, exponent: i64) -> DecimalDigits {
            DecimalDigits {
                digits: digits.to_string(),
                exponent,
            }
        }

        #[test]
        fn shortest_digits() {
            assert_eq!(decimal_digits(0.0), dd("0", 0));
            assert_eq!(decimal_digits(-0.0), dd("0", 0));
            assert_eq!(decimal_digits(123.0), dd("123", 0));
            assert_eq!(decimal_digits(-1.5), dd("15", -1));
            assert_eq!(decimal_digits(1e21), dd("1", 21));
            assert_eq!(decimal_digits(0.1 + 0.2), dd("30000000000000004", -17));
            assert_eq!(decimal_digits(5e-324), dd("5", -324));
            assert_eq!(decimal_digits(f64::INFINITY), dd("Infinity", 0));
            assert_eq!(decimal_digits(f64::NAN), dd("NaN", 0));
        }

        #[test]
        fn rounds_half_to_even() {
            assert_eq!(round_decimal_digits(&dd("25", -2), 1), dd("2", -1));
            assert_eq!(round_decimal_digits(&dd("35", -2), 1), dd("4", -1));
            assert_eq!(round_decimal_digits(&dd("251", -3), 1), dd("3", -1));
            // A carry into a new digit.
            assert_eq!(round_decimal_digits(&dd("99995", -3), 2), dd("10000", -2));
            // Every digit dropped.
            assert_eq!(round_decimal_digits(&dd("5", -7), 6), dd("0", -6));
            assert_eq!(round_decimal_digits(&dd("15", -7), 6), dd("2", -6));
            assert_eq!(round_decimal_digits(&dd("4", -9), 2), dd("0", -2));
            // Nothing to drop.
            assert_eq!(round_decimal_digits(&dd("1", 21), 2), dd("1", 21));
        }

        #[test]
        fn writes_digits_in_full() {
            assert_eq!(
                decimal_digits_to_string(&dd("1", 21), 0),
                "1000000000000000000000"
            );
            assert_eq!(decimal_digits_to_string(&dd("1", 3), 2), "1000.00");
            assert_eq!(decimal_digits_to_string(&dd("5", -3), 3), "0.005");
            assert_eq!(decimal_digits_to_string(&dd("15", -1), 3), "1.500");
            assert_eq!(decimal_digits_to_string(&dd("0", -2), 2), "0.00");
            assert_eq!(decimal_digits_to_string(&dd("0", 0), 0), "0");
        }
    }

    // ===== String Functions Tests =====

    #[test]
    fn test_string_conversion() {
        // String to string
        assert_eq!(
            string::string(&JValue::string("hello"), None).unwrap(),
            JValue::string("hello")
        );

        // Number to string
        assert_eq!(
            string::string(&JValue::Number(42.0), None).unwrap(),
            JValue::string("42")
        );

        // Float to string
        assert_eq!(
            string::string(&JValue::Number(3.14), None).unwrap(),
            JValue::string("3.14")
        );

        // Boolean to string
        assert_eq!(
            string::string(&JValue::Bool(true), None).unwrap(),
            JValue::string("true")
        );

        // Null becomes "null" via JSON.stringify
        assert_eq!(
            string::string(&JValue::Null, None).unwrap(),
            JValue::string("null")
        );

        // Array gets JSON.stringify'd
        assert_eq!(
            string::string(
                &JValue::array(vec![
                    JValue::from(1i64),
                    JValue::from(2i64),
                    JValue::from(3i64)
                ]),
                None
            )
            .unwrap(),
            JValue::string("[1,2,3]")
        );
    }

    #[test]
    fn test_length() {
        assert_eq!(string::length("hello").unwrap(), JValue::Number(5.0));
        assert_eq!(string::length("").unwrap(), JValue::Number(0.0));
        // Unicode support
        assert_eq!(
            string::length("Hello \u{4e16}\u{754c}").unwrap(),
            JValue::Number(8.0)
        );
        assert_eq!(
            string::length("\u{1f389}\u{1f38a}").unwrap(),
            JValue::Number(2.0)
        );
    }

    #[test]
    fn test_uppercase_lowercase() {
        assert_eq!(string::uppercase("hello").unwrap(), JValue::string("HELLO"));
        assert_eq!(string::lowercase("HELLO").unwrap(), JValue::string("hello"));
        assert_eq!(
            string::uppercase("Hello World").unwrap(),
            JValue::string("HELLO WORLD")
        );
    }

    #[test]
    fn test_substring() {
        // Basic substring
        assert_eq!(
            string::substring("hello world", 0, Some(5)).unwrap(),
            JValue::string("hello")
        );

        // From position to end
        assert_eq!(
            string::substring("hello world", 6, None).unwrap(),
            JValue::string("world")
        );

        // Negative start position
        assert_eq!(
            string::substring("hello world", -5, Some(5)).unwrap(),
            JValue::string("world")
        );

        // Unicode support
        assert_eq!(
            string::substring("Hello \u{4e16}\u{754c}", 6, Some(2)).unwrap(),
            JValue::string("\u{4e16}\u{754c}")
        );

        // Negative length returns empty string
        assert_eq!(
            string::substring("hello", 0, Some(-1)).unwrap(),
            JValue::string("")
        );
    }

    #[test]
    fn test_substring_follows_js_arithmetic() {
        // Expected values from jsonata-js 2.3.2: the end is worked out from the
        // untruncated start and length, and NaN (an undefined start) gives "".
        let cases: &[(f64, Option<f64>, &str)] = &[
            (1.5, Some(1.5), "bc"),
            (-1.5, Some(1.0), ""),
            (-2.5, None, "cd"),
            (2.7, None, "cd"),
            (5.0, None, ""),
            (-10.0, Some(2.0), "ab"),
            (1.0, Some(10.0), "bcd"),
            (-3.0, Some(-1.0), ""),
            (f64::NAN, None, ""),
            (f64::NAN, Some(2.0), ""),
            (1.0, Some(f64::NAN), ""),
            (1.0, Some(f64::INFINITY), "bcd"),
            (f64::NEG_INFINITY, None, "abcd"),
        ];
        for &(start, length, expected) in cases {
            assert_eq!(
                string::substring_js("abcd", start, length),
                JValue::string(expected),
                "$substring('abcd', {start}, {length:?})"
            );
        }
        assert_eq!(
            string::substring_js("a\u{1F600}bc", 1.0, Some(2.0)),
            JValue::string("\u{1F600}b")
        );
    }

    #[test]
    fn test_substring_before_after() {
        // substringBefore
        assert_eq!(
            string::substring_before("hello world", " ").unwrap(),
            JValue::string("hello")
        );
        assert_eq!(
            string::substring_before("hello world", "x").unwrap(),
            JValue::string("hello world")
        );
        assert_eq!(
            string::substring_before("hello world", "").unwrap(),
            JValue::string("")
        );

        // substringAfter
        assert_eq!(
            string::substring_after("hello world", " ").unwrap(),
            JValue::string("world")
        );
        // When separator is not found, return the original string
        assert_eq!(
            string::substring_after("hello world", "x").unwrap(),
            JValue::string("hello world")
        );
        assert_eq!(
            string::substring_after("hello world", "").unwrap(),
            JValue::string("hello world")
        );
    }

    #[test]
    fn test_trim() {
        assert_eq!(string::trim("  hello  ").unwrap(), JValue::string("hello"));
        assert_eq!(string::trim("hello").unwrap(), JValue::string("hello"));
        assert_eq!(
            string::trim("\t\nhello\r\n").unwrap(),
            JValue::string("hello")
        );
    }

    #[test]
    fn test_contains() {
        assert_eq!(
            string::contains("hello world", &JValue::string("world")).unwrap(),
            JValue::Bool(true)
        );
        assert_eq!(
            string::contains("hello world", &JValue::string("xyz")).unwrap(),
            JValue::Bool(false)
        );
        assert_eq!(
            string::contains("hello world", &JValue::string("")).unwrap(),
            JValue::Bool(true)
        );
    }

    #[test]
    fn test_split() {
        // Split with separator
        assert_eq!(
            string::split("a,b,c", &JValue::string(","), None).unwrap(),
            JValue::array(vec![
                JValue::string("a"),
                JValue::string("b"),
                JValue::string("c")
            ])
        );

        // Split with limit - truncates to limit number of results
        assert_eq!(
            string::split("a,b,c,d", &JValue::string(","), Some(2)).unwrap(),
            JValue::array(vec![JValue::string("a"), JValue::string("b")])
        );

        // Split with empty separator (split into chars)
        assert_eq!(
            string::split("abc", &JValue::string(""), None).unwrap(),
            JValue::array(vec![
                JValue::string("a"),
                JValue::string("b"),
                JValue::string("c")
            ])
        );
    }

    #[test]
    fn test_join() {
        // Join with separator
        let arr = vec![
            JValue::string("a"),
            JValue::string("b"),
            JValue::string("c"),
        ];
        assert_eq!(
            string::join(&arr, Some(",")).unwrap(),
            JValue::string("a,b,c")
        );

        // Join without separator
        assert_eq!(string::join(&arr, None).unwrap(), JValue::string("abc"));

        // Join with numbers
        let arr = vec![JValue::from(1i64), JValue::from(2i64), JValue::from(3i64)];
        assert_eq!(
            string::join(&arr, Some("-")).unwrap(),
            JValue::string("1-2-3")
        );
    }

    #[test]
    fn test_replace() {
        // Replace all occurrences
        assert_eq!(
            string::replace("hello hello", &JValue::string("hello"), "hi", None).unwrap(),
            JValue::string("hi hi")
        );

        // Replace with limit
        assert_eq!(
            string::replace("hello hello hello", &JValue::string("hello"), "hi", Some(2)).unwrap(),
            JValue::string("hi hi hello")
        );

        // Replace empty pattern returns error D3010
        assert!(string::replace("hello", &JValue::string(""), "x", None).is_err());
    }

    // ===== Numeric Functions Tests =====

    #[test]
    fn test_number_conversion() {
        // Number to number
        assert_eq!(
            numeric::number(&JValue::Number(42.0)).unwrap(),
            JValue::Number(42.0)
        );

        // String to number
        assert_eq!(
            numeric::number(&JValue::string("42")).unwrap(),
            JValue::Number(42.0)
        );
        assert_eq!(
            numeric::number(&JValue::string("3.14")).unwrap(),
            JValue::Number(3.14)
        );
        assert_eq!(
            numeric::number(&JValue::string("  123  ")).unwrap(),
            JValue::Number(123.0)
        );

        // Boolean to number
        assert_eq!(
            numeric::number(&JValue::Bool(true)).unwrap(),
            JValue::Number(1.0)
        );
        assert_eq!(
            numeric::number(&JValue::Bool(false)).unwrap(),
            JValue::Number(0.0)
        );

        // Invalid conversions
        assert!(numeric::number(&JValue::Null).is_err());
        assert!(numeric::number(&JValue::string("not a number")).is_err());
    }

    #[test]
    fn test_sum() {
        // Sum of numbers
        let arr = vec![JValue::from(1i64), JValue::from(2i64), JValue::from(3i64)];
        assert_eq!(numeric::sum(&arr).unwrap(), JValue::Number(6.0));

        // Empty array
        assert_eq!(numeric::sum(&[]).unwrap(), JValue::Number(0.0));

        // Array with non-numbers should error
        let arr = vec![JValue::from(1i64), JValue::string("2")];
        assert!(numeric::sum(&arr).is_err());
    }

    #[test]
    fn test_math_functions() {
        // abs
        assert_eq!(numeric::abs(-5.5).unwrap(), JValue::Number(5.5));
        assert_eq!(numeric::abs(5.5).unwrap(), JValue::Number(5.5));

        // floor
        assert_eq!(numeric::floor(3.7).unwrap(), JValue::Number(3.0));
        assert_eq!(numeric::floor(-3.7).unwrap(), JValue::Number(-4.0));

        // ceil
        assert_eq!(numeric::ceil(3.2).unwrap(), JValue::Number(4.0));
        assert_eq!(numeric::ceil(-3.2).unwrap(), JValue::Number(-3.0));

        // round - whole number results are returned as numbers
        assert_eq!(
            numeric::round(3.14159, Some(2)).unwrap(),
            JValue::Number(3.14)
        );
        assert_eq!(numeric::round(3.14159, None).unwrap(), JValue::Number(3.0));
        // Negative precision is supported (rounds to powers of 10)
        assert_eq!(numeric::round(3.14, Some(-1)).unwrap(), JValue::Number(0.0));

        // sqrt
        assert_eq!(numeric::sqrt(16.0).unwrap(), JValue::Number(4.0));
        assert!(numeric::sqrt(-1.0).is_err());

        // power
        assert_eq!(numeric::power(2.0, 3.0).unwrap(), JValue::Number(8.0));
        assert_eq!(numeric::power(9.0, 0.5).unwrap(), JValue::Number(3.0));
    }

    // ===== Array Functions Tests =====

    #[test]
    fn test_count() {
        let arr = vec![JValue::from(1i64), JValue::from(2i64), JValue::from(3i64)];
        assert_eq!(array::count(&arr).unwrap(), JValue::Number(3.0));
        assert_eq!(array::count(&[]).unwrap(), JValue::Number(0.0));
    }

    #[test]
    fn test_append() {
        let arr1 = vec![JValue::from(1i64), JValue::from(2i64)];

        // Append a single value
        let result = array::append(&arr1, &JValue::from(3i64)).unwrap();
        assert_eq!(
            result,
            JValue::array(vec![
                JValue::from(1i64),
                JValue::from(2i64),
                JValue::from(3i64)
            ])
        );

        // Append an array
        let arr2 = JValue::array(vec![JValue::from(3i64), JValue::from(4i64)]);
        let result = array::append(&arr1, &arr2).unwrap();
        assert_eq!(
            result,
            JValue::array(vec![
                JValue::from(1i64),
                JValue::from(2i64),
                JValue::from(3i64),
                JValue::from(4i64)
            ])
        );
    }

    #[test]
    fn test_reverse() {
        let arr = vec![JValue::from(1i64), JValue::from(2i64), JValue::from(3i64)];
        assert_eq!(
            array::reverse(&arr).unwrap(),
            JValue::array(vec![
                JValue::from(3i64),
                JValue::from(2i64),
                JValue::from(1i64)
            ])
        );
    }

    #[test]
    fn test_sort() {
        // Sort numbers
        let arr = vec![
            JValue::from(3i64),
            JValue::from(1i64),
            JValue::from(4i64),
            JValue::from(2i64),
        ];
        assert_eq!(
            array::sort(&arr).unwrap(),
            JValue::array(vec![
                JValue::from(1i64),
                JValue::from(2i64),
                JValue::from(3i64),
                JValue::from(4i64)
            ])
        );

        // Sort strings
        let arr = vec![
            JValue::string("charlie"),
            JValue::string("alice"),
            JValue::string("bob"),
        ];
        assert_eq!(
            array::sort(&arr).unwrap(),
            JValue::array(vec![
                JValue::string("alice"),
                JValue::string("bob"),
                JValue::string("charlie")
            ])
        );

        // Mixed types should error
        let arr = vec![JValue::from(1i64), JValue::string("a")];
        assert!(array::sort(&arr).is_err());
    }

    #[test]
    fn test_distinct() {
        let arr = vec![
            JValue::from(1i64),
            JValue::from(2i64),
            JValue::from(1i64),
            JValue::from(3i64),
            JValue::from(2i64),
        ];
        assert_eq!(
            array::distinct(&arr).unwrap(),
            JValue::array(vec![
                JValue::from(1i64),
                JValue::from(2i64),
                JValue::from(3i64)
            ])
        );

        // With strings
        let arr = vec![
            JValue::string("a"),
            JValue::string("b"),
            JValue::string("a"),
        ];
        assert_eq!(
            array::distinct(&arr).unwrap(),
            JValue::array(vec![JValue::string("a"), JValue::string("b")])
        );
    }

    #[test]
    fn distinct_preserves_order_and_scalar_equality_on_mixed_inputs() {
        let mut input = vec![
            JValue::Number(-0.0),
            JValue::Number(0.0),
            JValue::Bool(false),
            JValue::Null,
            JValue::string("0"),
            JValue::from(serde_json::json!({"a": 1, "b": 2})),
            JValue::from(serde_json::json!({"b": 2, "a": 1})),
        ];
        // Cross the indexing threshold, then repeat keys from both sides.
        input.extend((1..=20).map(|n| JValue::Number(f64::from(n))));
        input.extend_from_within(..);
        input.extend([JValue::Number(f64::NAN), JValue::Number(f64::NAN)]);
        input.push(JValue::Null);
        let output = array::distinct(&input).unwrap();
        let items = output.as_array().unwrap();
        assert_eq!(items.len(), 27);
        assert!(matches!(items[0], JValue::Number(n) if n.is_sign_negative()));
        assert_eq!(&items[1..5], &input[2..6]);
        assert_eq!(&items[5..25], &input[7..27]);
        assert!(matches!(items[25], JValue::Number(n) if n.is_nan()));
        assert!(matches!(items[26], JValue::Number(n) if n.is_nan()));
    }

    #[test]
    fn test_exists() {
        assert_eq!(
            array::exists(&JValue::Number(42.0)).unwrap(),
            JValue::Bool(true)
        );
        assert_eq!(
            array::exists(&JValue::string("hello")).unwrap(),
            JValue::Bool(true)
        );
        // An explicit null exists; only a *missing* value does not. Verified
        // against jsonata-js: `$exists(null)` is true, `$exists(nothing)` is
        // false. This asserted the opposite (#102).
        assert_eq!(array::exists(&JValue::Null).unwrap(), JValue::Bool(true));
        assert_eq!(
            array::exists(&JValue::Undefined).unwrap(),
            JValue::Bool(false)
        );
    }

    // ===== Object Functions Tests =====

    #[test]
    fn test_spread() {
        let mut obj = IndexMap::new();
        obj.insert("a".to_string(), JValue::from(1i64));
        obj.insert("b".to_string(), JValue::from(2i64));

        let result = object::spread(&obj).unwrap();
        if let JValue::Array(pairs) = result {
            assert_eq!(pairs.len(), 2);
            // Each key-value pair becomes a single-key object: {"key": value}
            for pair in pairs.iter() {
                if let JValue::Object(p) = pair {
                    assert_eq!(
                        p.len(),
                        1,
                        "Each spread element should be a single-key object"
                    );
                } else {
                    panic!("Expected Object in spread result");
                }
            }
            // Verify the actual spread results contain expected keys
            let all_keys: Vec<String> = pairs
                .iter()
                .filter_map(|p| {
                    if let JValue::Object(m) = p {
                        m.keys().next().cloned()
                    } else {
                        None
                    }
                })
                .collect();
            assert!(all_keys.contains(&"a".to_string()));
            assert!(all_keys.contains(&"b".to_string()));
        } else {
            panic!("Expected array of key-value pairs");
        }
    }

    #[test]
    fn test_merge() {
        let mut obj1 = IndexMap::new();
        obj1.insert("a".to_string(), JValue::from(1i64));
        obj1.insert("b".to_string(), JValue::from(2i64));

        let mut obj2 = IndexMap::new();
        obj2.insert("b".to_string(), JValue::from(3i64));
        obj2.insert("c".to_string(), JValue::from(4i64));

        let arr = vec![JValue::object(obj1), JValue::object(obj2)];
        let result = object::merge(&arr).unwrap();

        if let JValue::Object(merged) = result {
            assert_eq!(merged.get("a"), Some(&JValue::from(1i64)));
            assert_eq!(merged.get("b"), Some(&JValue::from(3i64))); // Later value wins
            assert_eq!(merged.get("c"), Some(&JValue::from(4i64)));
        } else {
            panic!("Expected merged object");
        }
    }

    /// $base64 follows jsonata-js in what it *accepts*, not in how it reads
    /// the bytes. Deliberate, and the reasoning is worth keeping because
    /// jsonata's own documentation contradicts itself here.
    ///
    /// `functions.js` delegates to the platform: `window.btoa`/`window.atob`
    /// in a browser, and under Node `Buffer.from(str, 'binary')` /
    /// `.toString('binary')` -- chosen, per its own comment, only to emulate
    /// btoa/atob without pulling in the Buffer polyfill. So latin1 is the
    /// intent, not an accident of Node.
    ///
    /// The docs then say two different things (docs/string-functions.md):
    ///
    ///   $base64encode -- "Each character in the string is treated as a byte
    ///   of binary data. This requires that all characters in the string are
    ///   in the 0x00 to 0xFF range... Unicode characters outside of that range
    ///   are not supported."   -> latin1, out-of-range explicitly unsupported
    ///
    ///   $base64decode -- "Converts base 64 encoded bytes to a string, using a
    ///   UTF-8 Unicode codepage."                                   -> UTF-8
    ///
    /// The decode implementation does not do what the decode docs say. So
    /// there is no reading of the reference that is self-consistent, and
    /// UTF-8 on both sides is the half that matches a documented contract
    /// exactly while also round-tripping.
    ///
    /// Above 0xFF nothing is defined at all: `window.btoa("\u{1f642}")` throws
    /// InvalidCharacterError, while Node truncates each UTF-16 code unit to a
    /// byte and yields "PUI=", which decodes back to "=B". Browser and Node
    /// disagree, so there is no conformance target to hit.
    ///
    /// What this does cost: for 0x80..=0xFF, encode has a documented,
    /// environment-independent answer we do not give --
    /// `$base64encode("h\u{e9}llo")` is "aOlsbG8=" in jsonata-js and
    /// "aMOpbGxv" here. Matching it would require latin1 decode too (or the
    /// round-trip breaks), which would then contradict the decode docs.
    /// See #126 group 3. If this is ever revisited, start here.
    #[test]
    fn base64_round_trips_non_ascii_where_jsonata_js_does_not() {
        for original in [
            "a",
            "hello:world",
            "h\u{e9}llo",
            "\u{65e5}\u{672c}",
            "\u{1f642}",
        ] {
            let JValue::String(encoded) = encoding::base64encode(original).unwrap() else {
                panic!("expected a string");
            };
            let JValue::String(decoded) = encoding::base64decode(&encoded).unwrap() else {
                panic!("expected a string");
            };
            assert_eq!(&*decoded, original, "round-trip failed for {original:?}");
        }

        // The leniency half *is* matched: an incomplete trailing quantum is
        // dropped and characters outside the alphabet are ignored, rather than
        // rejected. See the corpus probes for the full family.
        for (input, want) in [("a", ""), ("YQ", "a"), ("!!!!", ""), ("YQ==YQ==", "a")] {
            let JValue::String(got) = encoding::base64decode(input).unwrap() else {
                panic!("expected a string");
            };
            assert_eq!(&*got, want, "lenient decode of {input:?}");
        }
    }
}
