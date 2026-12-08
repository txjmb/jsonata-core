//! Reads a regex literal the way jsonata-js does, and writes it out for the
//! `regex` or `fancy_regex` crate.
//!
//! jsonata-js hands a literal's pattern straight to `new RegExp(pattern,
//! flags)`, without the `u` flag, so its syntax is ECMAScript's with the web
//! extensions of Annex B: `a{,2}` and a lone `]` or `}` are literal text,
//! `\q` is `q`, `\1` with no group 1 is an octal escape, and so on. The Rust
//! crates read many of these differently (`\h`, `\K`, `\p{L}`, `[a&&b]`,
//! `(?i)`, `a++`), so a pattern is parsed here by the JavaScript grammar,
//! rejected where JavaScript rejects it, and written back with every literal
//! escaped and each construct spelled as the target crate reads it.
//!
//! Shortcut: a JavaScript pattern is matched by UTF-16 code units and these
//! crates match by character, so where JavaScript would match one half of
//! an astral character (such as an emoji), the whole character is matched
//! here, or nothing: `.` and `[^a]` take it whole, a class with either of
//! its units takes it whole (see `ClassSet::render`), and a quantifier
//! after one repeats the whole character. Searching, stripping and
//! counting emoji agree with JavaScript; a pattern that expects to stop
//! between the two halves does not. Upgrade if a pattern needs the
//! difference.

/// Which crate the translation is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    /// The `regex` crate. `\d`, `\w`, `\s` and `\b` are left as they are,
    /// for `javascript_classes` (in `functions.rs`) to rewrite with
    /// `regex-syntax`, and `^`/`$` rely on the caller's `(?mR)` flags.
    Linear,
    /// `fancy_regex`, which backtracks. Everything is spelled out here.
    Backtracking,
}

pub(crate) struct Translation {
    pub pattern: String,
    /// Whether the pattern has look-around or a backreference, which only
    /// the backtracking crate supports.
    pub backtracking: bool,
}

/// ECMAScript's LineTerminator code points, as members of a class.
const LINE_TERMINATORS: &str = r"\n\r\x{2028}\x{2029}";

/// ECMAScript's WhiteSpace and LineTerminator code points, as members of a
/// bracketed class.
pub(crate) const JS_SPACE: &str = r"\t\n\x0B\x0C\r\x20\xA0\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}";

const WORD: &str = "0-9A-Za-z_";

/// A class that matches nothing; valid inside a class too, nested.
const NOTHING: &str = r"[^\x00-\x{10FFFF}]";

/// `\b` and `\B` for the backtracking crate, which refuses `(?-u:\b)`.
const BOUNDARY: &str =
    "(?-i:(?:(?<=[0-9A-Za-z_])(?![0-9A-Za-z_])|(?<![0-9A-Za-z_])(?=[0-9A-Za-z_])))";
const NOT_BOUNDARY: &str =
    "(?-i:(?:(?<=[0-9A-Za-z_])(?=[0-9A-Za-z_])|(?<![0-9A-Za-z_])(?![0-9A-Za-z_])))";

/// Translates `pattern` (a jsonata-js regex literal without its slashes)
/// for `target`. `multiline` is the `m` flag. The error is the reason
/// JavaScript would reject the pattern.
///
/// `fold`, for the backtracking target under `i`, rewrites a literal or a
/// bracketed class (given alone, as a pattern) to fold case JavaScript's
/// way; the linear target has its whole pattern rewritten by the caller.
pub(crate) fn translate(
    pattern: &str,
    multiline: bool,
    target: Target,
    fold: Option<fn(&str) -> String>,
) -> Result<Translation, String> {
    let chars: Vec<char> = pattern.chars().collect();
    let names = group_names(&chars);
    let mut parser = Parser {
        chars,
        pos: 0,
        group_count: names.len(),
        has_named_groups: names.iter().any(Option::is_some),
        names,
        seen_names: Vec::new(),
        multiline,
        target,
        fold,
        backtracking: false,
    };
    let pattern = parser.disjunction(0)?;
    Ok(Translation {
        pattern,
        backtracking: parser.backtracking,
    })
}

/// The name of each capturing group, in order (`None` for an unnamed one).
/// JavaScript counts every group of the pattern before reading a `\N`, so
/// this runs first.
fn group_names(chars: &[char]) -> Vec<Option<String>> {
    let mut names = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 1,
            '[' => {
                // A `]` straight after `[` or `[^` closes the class.
                i += 1;
                if chars.get(i) == Some(&'^') {
                    i += 1;
                }
                while i < chars.len() && chars[i] != ']' {
                    if chars[i] == '\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            '(' if chars.get(i + 1) != Some(&'?') => names.push(None),
            '(' if chars.get(i + 2) == Some(&'<')
                && !matches!(chars.get(i + 3), Some('=' | '!')) =>
            {
                let raw: String = chars[i + 3..].iter().take_while(|&&c| c != '>').collect();
                names.push(Some(decode_name(&raw).unwrap_or(raw)));
            }
            _ => {}
        }
        i += 1;
    }
    names
}

/// A member of a bracketed class.
enum ClassAtom {
    /// One UTF-16 code unit or code point.
    Char(u32),
    /// `\d`, `\w`, `\s` or a negation, already written as class members.
    Set(String),
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
    group_count: usize,
    names: Vec<Option<String>>,
    has_named_groups: bool,
    /// The names of the groups read so far, to refuse a duplicate.
    seen_names: Vec<String>,
    multiline: bool,
    target: Target,
    fold: Option<fn(&str) -> String>,
    backtracking: bool,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn looking_at(&self, text: &str) -> bool {
        text.chars()
            .enumerate()
            .all(|(i, c)| self.peek_at(i) == Some(c))
    }

    fn disjunction(&mut self, depth: usize) -> Result<String, String> {
        let mut out = self.alternative(depth)?;
        while self.peek() == Some('|') {
            self.pos += 1;
            out.push('|');
            out.push_str(&self.alternative(depth)?);
        }
        Ok(out)
    }

    fn alternative(&mut self, depth: usize) -> Result<String, String> {
        let mut out = String::new();
        loop {
            match self.peek() {
                None | Some('|') => break,
                Some(')') if depth > 0 => break,
                Some(')') => return Err("Unmatched ')'".to_string()),
                Some(_) => out.push_str(&self.term(depth)?),
            }
        }
        Ok(out)
    }

    fn term(&mut self, depth: usize) -> Result<String, String> {
        let c = self.peek().expect("term called at a character");
        let atom = match c {
            '^' => {
                self.pos += 1;
                return self.assertion(self.start_anchor());
            }
            '$' => {
                self.pos += 1;
                return self.assertion(self.end_anchor());
            }
            '\\' if matches!(self.peek_at(1), Some('b' | 'B')) => {
                let negated = self.peek_at(1) == Some('B');
                self.pos += 2;
                let text = match (self.target, negated) {
                    (Target::Linear, false) => r"\b",
                    (Target::Linear, true) => r"\B",
                    (Target::Backtracking, false) => BOUNDARY,
                    (Target::Backtracking, true) => NOT_BOUNDARY,
                };
                return self.assertion(text.to_string());
            }
            '(' => return self.group(depth),
            '*' | '+' | '?' => return Err("Nothing to repeat".to_string()),
            '{' if self.braced_quantifier().is_some() => {
                return Err("Nothing to repeat".to_string())
            }
            '[' => {
                let set = self.class_set()?;
                let pair = match &set {
                    set if !set.negated && set.bmp.is_empty() && set.lows.is_empty() => {
                        self.surrogate_pair(&set.highs)
                    }
                    _ => None,
                };
                match pair {
                    Some(pair) => pair,
                    None => self.folded(set.render()),
                }
            }
            '.' => {
                self.pos += 1;
                format!("[^{}]", LINE_TERMINATORS)
            }
            '\\' => self.atom_escape()?,
            _ => {
                // Includes Annex B's lone `]`, `{` and `}`.
                self.pos += 1;
                self.folded(literal(c as u32))
            }
        };
        let quantifier = self.quantifier()?;
        Ok(atom + &quantifier)
    }

    fn start_anchor(&self) -> String {
        match (self.multiline, self.target) {
            (true, Target::Backtracking) => format!("(?:^|(?<=[{}]))", LINE_TERMINATORS),
            _ => "^".to_string(),
        }
    }

    fn end_anchor(&self) -> String {
        match (self.multiline, self.target) {
            (true, Target::Backtracking) => format!("(?:$|(?=[{}]))", LINE_TERMINATORS),
            _ => "$".to_string(),
        }
    }

    /// An assertion that JavaScript does not let a quantifier follow.
    fn assertion(&mut self, text: String) -> Result<String, String> {
        if self.at_quantifier() {
            return Err("Nothing to repeat".to_string());
        }
        Ok(text)
    }

    fn at_quantifier(&self) -> bool {
        matches!(self.peek(), Some('*' | '+' | '?'))
            || (self.peek() == Some('{') && self.braced_quantifier().is_some())
    }

    /// `{n}`, `{n,}` or `{n,m}` at the current position: its bounds and its
    /// length in characters. Anything else starting with `{` is literal text.
    fn braced_quantifier(&self) -> Option<(u64, Option<u64>, usize)> {
        let mut i = 1;
        let digits = |i: &mut usize| -> Option<u64> {
            let start = *i;
            let mut value: u64 = 0;
            while let Some(d) = self.peek_at(*i).and_then(|c| c.to_digit(10)) {
                value = value.saturating_mul(10).saturating_add(d as u64);
                *i += 1;
            }
            (*i > start).then_some(value)
        };
        let min = digits(&mut i)?;
        let max = if self.peek_at(i) == Some(',') {
            i += 1;
            digits(&mut i)
        } else {
            Some(min)
        };
        (self.peek_at(i) == Some('}')).then_some((min, max, i + 1))
    }

    /// The quantifier after an atom, written out, or "" if there is none.
    fn quantifier(&mut self) -> Result<String, String> {
        let mut out = match self.peek() {
            Some(c @ ('*' | '+' | '?')) => {
                self.pos += 1;
                c.to_string()
            }
            Some('{') => match self.braced_quantifier() {
                Some((min, max, len)) => {
                    self.pos += len;
                    match max {
                        Some(max) if max < min => {
                            return Err("numbers out of order in {} quantifier".to_string())
                        }
                        Some(max) if max == min => format!("{{{}}}", min),
                        Some(max) => format!("{{{},{}}}", min, max),
                        None => format!("{{{},}}", min),
                    }
                }
                None => return Ok(String::new()),
            },
            _ => return Ok(String::new()),
        };
        if self.peek() == Some('?') {
            self.pos += 1;
            out.push('?');
        }
        if self.at_quantifier() {
            return Err("Nothing to repeat".to_string());
        }
        Ok(out)
    }

    /// The minimum of the quantifier at the current position, if any,
    /// consuming it.
    fn quantifier_minimum(&mut self) -> Result<Option<u64>, String> {
        let start = self.pos;
        let text = self.quantifier()?;
        if self.pos == start {
            return Ok(None);
        }
        let min = match text.chars().next() {
            Some('+') => 1,
            Some('{') => text[1..]
                .split([',', '}'])
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(u64::MAX),
            _ => 0,
        };
        Ok(Some(min))
    }

    fn group(&mut self, depth: usize) -> Result<String, String> {
        // `(?=` and `(?!` can take a quantifier (Annex B); `(?<=` and `(?<!`
        // cannot.
        let (open, lookahead) = if self.looking_at("(?:") {
            ("(?:", false)
        } else if self.looking_at("(?=") {
            ("(?=", true)
        } else if self.looking_at("(?!") {
            ("(?!", true)
        } else if self.looking_at("(?<=") {
            ("(?<=", false)
        } else if self.looking_at("(?<!") {
            ("(?<!", false)
        } else if self.looking_at("(?<") {
            ("(?<", false)
        } else if self.looking_at("(?") {
            return Err("Invalid group".to_string());
        } else {
            ("(", false)
        };
        self.pos += open.chars().count();
        let out_open = match open {
            "(?<" => {
                self.group_name()?;
                "("
            }
            "(?=" | "(?!" | "(?<=" | "(?<!" => {
                self.backtracking = true;
                open
            }
            _ => open,
        };
        let body = self.disjunction(depth + 1)?;
        if self.peek() != Some(')') {
            return Err("Unterminated group".to_string());
        }
        self.pos += 1;
        let group = format!("{}{})", out_open, body);
        match open {
            "(?<=" | "(?<!" => self.assertion(group),
            _ if lookahead => {
                // A quantified look-ahead: neither crate repeats a group
                // that only asserts. In JavaScript an iteration that matches
                // nothing ends the loop, so one with a minimum of zero never
                // keeps its groups, and any other asserts once.
                match self.quantifier_minimum()? {
                    None => Ok(group),
                    Some(0) => Ok(format!("(?:(?!){}|)", group)),
                    Some(_) => Ok(group),
                }
            }
            // An empty group matches no text either, and `fancy-regex`
            // refuses to repeat it: the same rewrite, with a class that
            // matches nothing, which both crates accept, in place of `(?!)`.
            _ if body.is_empty() => match self.quantifier_minimum()? {
                Some(0) => Ok(format!("(?:{}{}|)", NOTHING, group)),
                _ => Ok(group),
            },
            _ => Ok(group + &self.quantifier()?),
        }
    }

    /// A group name, after the `<`, up to and past `>`, with any `\uXXXX`
    /// or `\u{X}` escape in it decoded.
    fn read_name(&mut self) -> Result<String, String> {
        let invalid = || "Invalid capture group name".to_string();
        let raw: String = self.chars[self.pos..]
            .iter()
            .take_while(|&&c| c != '>')
            .collect();
        let len = raw.chars().count();
        if self.peek_at(len) != Some('>') {
            return Err(invalid());
        }
        let name = decode_name(&raw).ok_or_else(invalid)?;
        let mut chars = name.chars();
        let valid = chars.next().is_some_and(|c| is_name_char(c, true))
            && chars.all(|c| is_name_char(c, false));
        if !valid {
            return Err(invalid());
        }
        self.pos += len + 1;
        Ok(name)
    }

    /// The name of a `(?<name>` group, after the `<`, up to and past `>`.
    fn group_name(&mut self) -> Result<(), String> {
        let name = self.read_name()?;
        if self.seen_names.contains(&name) {
            return Err("Duplicate capture group name".to_string());
        }
        self.seen_names.push(name);
        Ok(())
    }

    /// An escape outside a class, at the `\`.
    fn atom_escape(&mut self) -> Result<String, String> {
        let Some(c) = self.peek_at(1) else {
            return Err("\\ at end of pattern".to_string());
        };
        if let Some(set) = self.shorthand(c, false) {
            self.pos += 2;
            return Ok(set);
        }
        match c {
            '1'..='9' => {
                let digits: String = self.chars[self.pos + 1..]
                    .iter()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                let n: usize = digits.parse().unwrap_or(usize::MAX);
                if n <= self.group_count {
                    self.pos += 1 + digits.len();
                    return Ok(self.backreference(n));
                }
                let literal = literal(self.char_escape()?);
                Ok(self.folded(literal))
            }
            'k' if self.has_named_groups => {
                self.pos += 2;
                if self.peek() != Some('<') {
                    return Err("Invalid named reference".to_string());
                }
                self.pos += 1;
                let name = self
                    .read_name()
                    .map_err(|_| "Invalid named reference".to_string())?;
                let index = self
                    .names
                    .iter()
                    .position(|n| n.as_deref() == Some(name.as_str()))
                    .ok_or_else(|| "Invalid named capture referenced".to_string())?;
                Ok(self.backreference(index + 1))
            }
            'c' if !self.peek_at(2).is_some_and(|l| l.is_ascii_alphabetic()) => {
                // Annex B: a `\` that starts no escape is itself.
                self.pos += 1;
                Ok(literal('\\' as u32))
            }
            _ => {
                let unit = self.char_escape()?;
                let unit = self.join_surrogates(unit);
                if (0xD800..0xDC00).contains(&unit) {
                    if let Some(pair) = self.surrogate_pair(&[(unit, unit)]) {
                        return Ok(pair);
                    }
                }
                Ok(self.folded(literal(unit)))
            }
        }
    }

    fn folded(&self, atom: String) -> String {
        match (self.fold, self.target) {
            (Some(fold), Target::Backtracking) => fold(&atom),
            _ => atom,
        }
    }

    /// A `\N` that refers to group `n`. JavaScript matches the empty string
    /// when the group has not taken part, which the conditional spells.
    fn backreference(&mut self, n: usize) -> String {
        self.backtracking = true;
        format!(r"(?({n})\{n})")
    }

    /// `\d`, `\w`, `\s` and their negations, as JavaScript reads them
    /// without `u`: ASCII digits and word characters, ECMAScript whitespace.
    fn shorthand(&self, c: char, in_class: bool) -> Option<String> {
        let (members, negated) = match c {
            'd' => ("0-9", false),
            'D' => ("0-9", true),
            'w' => (WORD, false),
            'W' => (WORD, true),
            's' => (JS_SPACE, false),
            'S' => (JS_SPACE, true),
            _ => return None,
        };
        if self.target == Target::Linear {
            return Some(format!("\\{}", c));
        }
        // Under `i` the crate would fold `\w` to reach U+017F and U+212A,
        // which JavaScript's folding keeps apart from ASCII.
        let case_sensitive = matches!(c, 'w' | 'W');
        Some(match (in_class, negated) {
            (true, false) => members.to_string(),
            (true, true) => format!("[^{}]", members),
            (false, false) if case_sensitive => format!("(?-i:[{}])", members),
            (false, true) if case_sensitive => format!("(?-i:[^{}])", members),
            (false, false) => format!("[{}]", members),
            (false, true) => format!("[^{}]", members),
        })
    }

    fn join_surrogates(&mut self, unit: u32) -> u32 {
        if (0xD800..0xDC00).contains(&unit) && self.looking_at("\\u") {
            let save = self.pos;
            if let Some(low) = self.hex_escape('u', 4) {
                if (0xDC00..0xE000).contains(&low) {
                    return 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00);
                }
            }
            self.pos = save;
        }
        unit
    }

    /// `\uXXXX` or `\xXX` at the `\`, consumed if it is one.
    fn hex_escape(&mut self, letter: char, len: usize) -> Option<u32> {
        if self.peek() != Some('\\') || self.peek_at(1) != Some(letter) {
            return None;
        }
        let hex: String = (0..len).filter_map(|i| self.peek_at(2 + i)).collect();
        if hex.chars().count() != len || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        self.pos += 2 + len;
        u32::from_str_radix(&hex, 16).ok()
    }

    /// A CharacterEscape (or Annex B legacy escape) at the `\`, as the code
    /// unit it stands for. Shared by atoms and classes.
    fn char_escape(&mut self) -> Result<u32, String> {
        let Some(c) = self.peek_at(1) else {
            return Err("\\ at end of pattern".to_string());
        };
        let unit = match c {
            't' => 0x09,
            'n' => 0x0A,
            'v' => 0x0B,
            'f' => 0x0C,
            'r' => 0x0D,
            'c' => {
                // Only reached with a letter after it (or in a class, where
                // a digit or `_` also counts).
                let letter = self.peek_at(2).expect("checked by the caller");
                self.pos += 3;
                return Ok(letter as u32 % 32);
            }
            'x' | 'u' => {
                let len = if c == 'x' { 2 } else { 4 };
                if let Some(unit) = self.hex_escape(c, len) {
                    return Ok(unit);
                }
                c as u32
            }
            '0'..='7' => {
                // Legacy octal: up to three digits, at most \377.
                let mut value = 0;
                let mut len = 0;
                while let Some(d) = self.peek_at(1 + len).and_then(|c| c.to_digit(8)) {
                    if len == 3 || value * 8 + d > 0o377 {
                        break;
                    }
                    value = value * 8 + d;
                    len += 1;
                }
                self.pos += 1 + len;
                return Ok(value);
            }
            // Identity escapes, `\8` and `\9` included.
            c => c as u32,
        };
        self.pos += 2;
        Ok(unit)
    }

    /// A bracketed class at the `[`, read into its members.
    fn class_set(&mut self) -> Result<ClassSet, String> {
        self.pos += 1;
        let mut set = ClassSet {
            negated: self.peek() == Some('^'),
            ..ClassSet::default()
        };
        if set.negated {
            self.pos += 1;
        }
        loop {
            let first = match self.peek() {
                None => return Err("Unterminated character class".to_string()),
                Some(']') => break,
                Some(_) => self.class_atom()?,
            };
            let is_range = self.peek() == Some('-') && !matches!(self.peek_at(1), None | Some(']'));
            if !is_range {
                set.push_atom(first);
                continue;
            }
            self.pos += 1;
            let second = self.class_atom()?;
            match (first, second) {
                (ClassAtom::Char(a), ClassAtom::Char(b)) => {
                    // An astral character is two code units in JavaScript,
                    // and only the one next to the `-` ends the range; the
                    // other is a member on its own.
                    let (from, to) = (low_unit(a), high_unit(b));
                    if from > to {
                        return Err("Range out of order in character class".to_string());
                    }
                    if a > 0xFFFF {
                        set.push_atom(ClassAtom::Char(high_unit(a)));
                    }
                    set.push_range(from, to);
                    if b > 0xFFFF {
                        set.push_atom(ClassAtom::Char(low_unit(b)));
                    }
                }
                // Annex B: a range with a class at either end is the two
                // ends and a `-`.
                (first, second) => {
                    set.push_atom(first);
                    set.push_atom(ClassAtom::Char('-' as u32));
                    set.push_atom(second);
                }
            }
        }
        self.pos += 1;
        Ok(set)
    }

    /// After an atom that matches only high surrogates (`highs`): if an
    /// atom that matches only low surrogates follows, the two read together
    /// as the astral characters they encode (`\uD83D[\uDE00-\uDE4F]`,
    /// `[\uD800-\uDBFF]+[\uDC00-\uDFFF]`), consumed with their quantifiers
    /// and returned as one class. A string here holds no lone surrogates, so
    /// either half repeated still spells one character; a half that can
    /// match zero times leaves the other half matching on its own.
    /// shortcut: halves split across a group, or after `.`, are not joined.
    fn surrogate_pair(&mut self, highs: &[(u32, u32)]) -> Option<String> {
        if highs.is_empty() {
            return None;
        }
        let save = self.pos;
        let pair = self.read_surrogate_pair(highs);
        if pair.is_none() {
            self.pos = save;
        }
        pair
    }

    fn read_surrogate_pair(&mut self, highs: &[(u32, u32)]) -> Option<String> {
        let (high_min, high_max, high_lazy) = self.quantifier_bounds().ok()?;
        let lows = if self.peek() == Some('[') {
            let set = self.class_set().ok()?;
            if set.negated && set.bmp.is_empty() {
                complement_lows(&set.lows)
            } else if set.bmp.is_empty() && set.highs.is_empty() {
                set.lows
            } else {
                return None;
            }
        } else {
            let unit = self.hex_escape('u', 4)?;
            if !(0xDC00..0xE000).contains(&unit) {
                return None;
            }
            vec![(unit, unit)]
        };
        let (low_min, low_max, low_lazy) = self.quantifier_bounds().ok()?;
        // A string here has no lone surrogates, so a half that must repeat
        // can never match, as in JavaScript; leave those, and a lazy half
        // that may match nothing, which could stop between the halves, to
        // the general rules.
        if lows.is_empty()
            || high_max == Some(0)
            || low_max == Some(0)
            || high_min > 1
            || low_min > 1
            || (high_lazy && high_min == 0)
            || (low_lazy && low_min == 0)
        {
            return None;
        }
        let mut members = astral_pairs(highs, &lows);
        if high_min == 0 {
            members.push_str(&astral_pairs(&[(0xD800, 0xDBFF)], &lows));
        }
        if low_min == 0 {
            members.push_str(&astral_pairs(highs, &[(0xDC00, 0xDFFF)]));
        }
        if members.is_empty() {
            // Past `astral_pairs`'s size cap.
            return None;
        }
        let optional = if high_min == 0 && low_min == 0 {
            "?"
        } else {
            ""
        };
        Some(format!("[{}]{}", members, optional))
    }

    /// The bounds of the quantifier at the current position, consumed, or
    /// one and one when there is none, and whether it is lazy.
    fn quantifier_bounds(&mut self) -> Result<(u64, Option<u64>, bool), String> {
        let text = self.quantifier()?;
        let lazy = text.len() > 1 && text.ends_with('?');
        let (min, max) = match text.chars().next() {
            None => (1, Some(1)),
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('?') => (0, Some(1)),
            _ => {
                let text = text.trim_end_matches('?');
                let inner = &text[1..text.len() - 1];
                let mut parts = inner.splitn(2, ',');
                let min = parts.next().unwrap_or("").parse().unwrap_or(u64::MAX);
                let max = match parts.next() {
                    None => Some(min),
                    Some("") => None,
                    Some(max) => Some(max.parse().unwrap_or(u64::MAX)),
                };
                (min, max)
            }
        };
        Ok((min, max, lazy))
    }

    fn class_atom(&mut self) -> Result<ClassAtom, String> {
        let c = self.peek().expect("class_atom called at a character");
        if c != '\\' {
            self.pos += 1;
            return Ok(ClassAtom::Char(c as u32));
        }
        let Some(next) = self.peek_at(1) else {
            return Err("\\ at end of pattern".to_string());
        };
        if let Some(set) = self.shorthand(next, true) {
            self.pos += 2;
            return Ok(ClassAtom::Set(set));
        }
        match next {
            'b' => {
                self.pos += 2;
                Ok(ClassAtom::Char(0x08))
            }
            // With named groups JavaScript reserves `\k`, in a class too.
            'k' if self.has_named_groups => Err("Invalid escape".to_string()),
            'c' if !self
                .peek_at(2)
                .is_some_and(|l| l.is_ascii_alphanumeric() || l == '_') =>
            {
                // Annex B: the `\` is itself, and `c` is read next.
                self.pos += 1;
                Ok(ClassAtom::Char('\\' as u32))
            }
            _ => {
                let unit = self.char_escape()?;
                Ok(ClassAtom::Char(self.join_surrogates(unit)))
            }
        }
    }
}

/// A group name with its `\uXXXX` (a surrogate pair joined) and `\u{X}`
/// escapes decoded, or `None` if an escape is malformed.
fn decode_name(raw: &str) -> Option<String> {
    let hex_digits = |hex: &str| !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit());
    let chars: Vec<char> = raw.chars().collect();
    // Each code unit or point, and whether it came from a `\uXXXX` escape:
    // only two of those make a surrogate pair.
    let mut units: Vec<(u32, bool)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '\\' {
            units.push((chars[i] as u32, false));
            i += 1;
            continue;
        }
        if chars.get(i + 1) != Some(&'u') {
            return None;
        }
        if chars.get(i + 2) == Some(&'{') {
            let hex: String = chars[i + 3..].iter().take_while(|&&c| c != '}').collect();
            if !hex_digits(&hex) || chars.get(i + 3 + hex.len()) != Some(&'}') {
                return None;
            }
            let point = u32::from_str_radix(&hex, 16)
                .ok()
                .filter(|&u| u <= 0x10FFFF)?;
            units.push((point, false));
            i += 3 + hex.len() + 1;
        } else {
            let hex: String = chars.get(i + 2..i + 6)?.iter().collect();
            if !hex_digits(&hex) {
                return None;
            }
            units.push((u32::from_str_radix(&hex, 16).ok()?, true));
            i += 6;
        }
    }
    let mut name = String::new();
    let mut i = 0;
    while i < units.len() {
        let (unit, pairs) = units[i];
        let (next, next_pairs) = units.get(i + 1).copied().unwrap_or((0, false));
        if pairs
            && next_pairs
            && (0xD800..0xDC00).contains(&unit)
            && (0xDC00..0xE000).contains(&next)
        {
            name.push(char::from_u32(
                0x10000 + ((unit - 0xD800) << 10) + (next - 0xDC00),
            )?);
            i += 2;
        } else {
            // A lone surrogate is not a character, and not a valid name.
            name.push(char::from_u32(unit)?);
            i += 1;
        }
    }
    Some(name)
}

/// Whether `c` can be in a group name (at its start if `first`).
fn is_name_char(c: char, first: bool) -> bool {
    c == '$'
        || c == '_'
        || if first {
            c.is_alphabetic()
        } else {
            c.is_alphanumeric()
        }
}

fn is_surrogate(unit: u32) -> bool {
    (0xD800..0xE000).contains(&unit)
}

/// The high surrogate of an astral character, or a code unit itself.
fn high_unit(c: u32) -> u32 {
    if c > 0xFFFF {
        0xD800 + ((c - 0x10000) >> 10)
    } else {
        c
    }
}

/// The low surrogate of an astral character, or a code unit itself.
fn low_unit(c: u32) -> u32 {
    if c > 0xFFFF {
        0xDC00 + ((c - 0x10000) & 0x3FF)
    } else {
        c
    }
}

fn astral(high: u32, low: u32) -> u32 {
    0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00)
}

fn class_range(from: u32, to: u32) -> String {
    format!(r"\x{{{:X}}}-\x{{{:X}}}", from, to)
}

/// The astral characters `from..=to` as a class member, leaving out the
/// stand-ins for unpaired surrogates (see `crate::surrogate`), which are not
/// astral characters in jsonata-js. Empty when nothing is left.
fn astral_range(from: u32, to: u32) -> String {
    let last_astral = crate::surrogate::stand_in(0xD800) as u32 - 1;
    let to = to.min(last_astral);
    if from > to {
        String::new()
    } else {
        class_range(from, to)
    }
}

/// The astral characters made of a high surrogate in `highs` and a low one
/// in `lows`, as class members.
fn astral_pairs(highs: &[(u32, u32)], lows: &[(u32, u32)]) -> String {
    /// Past this many ranges the pairs are left out, so a class of many
    /// scattered surrogates does not compile to a huge one.
    /// shortcut: such a class then matches no astral character by its
    /// surrogates (a negated one excludes none); upgrade if a pattern needs it.
    const LIMIT: u32 = 8192;
    let mut out = String::new();
    if covers_all_lows(lows) {
        for &(from, to) in highs {
            out.push_str(&astral_range(astral(from, 0xDC00), astral(to, 0xDFFF)));
        }
        return out;
    }
    let high_count: u32 = highs.iter().map(|&(from, to)| to - from + 1).sum();
    if high_count.saturating_mul(lows.len() as u32) > LIMIT {
        return out;
    }
    for &(from, to) in highs {
        for high in from..=to {
            for &(low_from, low_to) in lows {
                out.push_str(&astral_range(astral(high, low_from), astral(high, low_to)));
            }
        }
    }
    out
}

/// The low surrogates that are not in `lows`.
fn complement_lows(lows: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut sorted = lows.to_vec();
    sorted.sort_unstable();
    let mut out = Vec::new();
    let mut next = 0xDC00;
    for (from, to) in sorted {
        if from > next {
            out.push((next, from - 1));
        }
        next = next.max(to + 1);
    }
    if next <= 0xDFFF {
        out.push((next, 0xDFFF));
    }
    out
}

fn covers_all_lows(lows: &[(u32, u32)]) -> bool {
    let mut sorted = lows.to_vec();
    sorted.sort_unstable();
    let mut next = 0xDC00;
    for (from, to) in sorted {
        if from > next {
            return false;
        }
        next = next.max(to + 1);
    }
    next > 0xDFFF
}

/// One code point as a literal for either crate: ASCII letters, digits and
/// `_`, and printable non-ASCII characters as they are, anything else as a
/// `\x{…}` escape, which neither crate gives another meaning. A lone
/// surrogate is the class of just it (see `ClassSet`).
fn literal(unit: u32) -> String {
    if is_surrogate(unit) {
        let mut set = ClassSet::default();
        set.push_atom(ClassAtom::Char(unit));
        return set.render();
    }
    let c = char::from_u32(unit).expect("not a surrogate");
    if c.is_ascii_alphanumeric()
        || c == '_'
        || (!c.is_ascii() && !c.is_control() && !c.is_whitespace())
    {
        c.to_string()
    } else {
        format!(r"\x{{{:X}}}", unit)
    }
}

/// The members of a bracketed class. JavaScript's class holds UTF-16 code
/// units, and an astral character is two of them, so surrogates are kept
/// apart and turned into astral characters when the class is written out.
#[derive(Default)]
struct ClassSet {
    negated: bool,
    /// Members that are characters, written out.
    bmp: String,
    highs: Vec<(u32, u32)>,
    lows: Vec<(u32, u32)>,
}

impl ClassSet {
    fn push_atom(&mut self, atom: ClassAtom) {
        match atom {
            ClassAtom::Char(unit) if unit > 0xFFFF => {
                self.push_range(high_unit(unit), high_unit(unit));
                self.push_range(low_unit(unit), low_unit(unit));
            }
            ClassAtom::Char(unit) => self.push_range(unit, unit),
            ClassAtom::Set(set) => self.bmp.push_str(&set),
        }
    }

    /// The code units `a..=b`.
    fn push_range(&mut self, a: u32, b: u32) {
        let part = |from: u32, to: u32| (from <= to).then_some((from, to));
        if let Some((from, to)) = part(a, b.min(0xD7FF)) {
            if from == to {
                self.bmp.push_str(&literal(from));
            } else {
                self.bmp.push_str(&class_range(from, to));
            }
        }
        if let Some(range) = part(a.max(0xD800), b.min(0xDBFF)) {
            self.highs.push(range);
        }
        if let Some(range) = part(a.max(0xDC00), b.min(0xDFFF)) {
            self.lows.push(range);
        }
        if let Some(range) = part(a.max(0xE000), b) {
            self.bmp.push_str(&class_range(range.0, range.1));
        }
    }

    /// The stand-ins of the surrogates in the class, as class members.
    fn stand_ins(&self) -> String {
        let stand_in = |unit: u32| crate::surrogate::stand_in(unit) as u32;
        self.highs
            .iter()
            .chain(&self.lows)
            .map(|&(from, to)| class_range(stand_in(from), stand_in(to)))
            .collect()
    }

    /// The class as a pattern. An astral character is in the class when
    /// JavaScript's would match either of its code units, so the class
    /// still finds and replaces it (`[\uD800-\uDFFF]` strips emoji); a
    /// negated class leaves it out only when both units are members. Here
    /// the whole character is matched, not half of it.
    ///
    /// A string can also hold an unpaired surrogate, as its stand-in (see
    /// `crate::surrogate`), which the class matches when JavaScript's would
    /// match that surrogate.
    fn render(&self) -> String {
        let mut astral = self.stand_ins();
        astral.push_str(&if self.negated {
            astral_pairs(&self.highs, &self.lows)
        } else if covers_all_lows(&self.lows) {
            astral_range(0x10000, 0x10FFFF)
        } else {
            let mut members = astral_pairs(&self.highs, &[(0xDC00, 0xDFFF)]);
            if !self.lows.is_empty() {
                members.push_str(&astral_pairs(&[(0xD800, 0xDBFF)], &self.lows));
            }
            members
        });
        match (self.negated, self.bmp.is_empty() && astral.is_empty()) {
            (false, true) => NOTHING.to_string(),
            (true, true) => r"[\x00-\x{10FFFF}]".to_string(),
            (negated, false) => {
                format!("[{}{}{}]", if negated { "^" } else { "" }, self.bmp, astral)
            }
        }
    }
}
