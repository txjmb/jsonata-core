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
//! crates match by character. Here a pattern matches an astral character
//! (such as an emoji) only where JavaScript's would match both of its code
//! units: `.` and `[^a]` match it whole, where JavaScript can stop after the
//! first unit, and a lone surrogate (`\uD83D`), which can match half of one
//! in JavaScript, matches nothing. A quantifier after an astral character
//! repeats the whole character. Upgrade if a pattern needs the difference.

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
                let class = self.class()?;
                self.folded(class)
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
                let literal = self.code_unit_literal()?;
                Ok(self.folded(literal))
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

    /// A character escape at the `\`, outside a class, written as a
    /// literal, joining a `\uD83D\uDE00` surrogate pair into its character.
    fn code_unit_literal(&mut self) -> Result<String, String> {
        let unit = self.char_escape()?;
        Ok(literal(self.join_surrogates(unit)))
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

    fn class(&mut self) -> Result<String, String> {
        self.pos += 1;
        let negated = self.peek() == Some('^');
        if negated {
            self.pos += 1;
        }
        if self.peek() == Some(']') {
            self.pos += 1;
            return Ok(if negated {
                r"[\x00-\x{10FFFF}]".to_string()
            } else {
                NOTHING.to_string()
            });
        }
        let mut members = String::new();
        loop {
            let first = match self.peek() {
                None => return Err("Unterminated character class".to_string()),
                Some(']') => break,
                Some(_) => self.class_atom()?,
            };
            let is_range = self.peek() == Some('-') && !matches!(self.peek_at(1), None | Some(']'));
            if !is_range {
                push_class_atom(&mut members, first, negated);
                continue;
            }
            self.pos += 1;
            let second = self.class_atom()?;
            match (first, second) {
                (ClassAtom::Char(a), ClassAtom::Char(b)) => {
                    // An astral character is two code units in JavaScript,
                    // and only the one next to the `-` is in the range.
                    let from = if a > 0xFFFF {
                        0xDC00 + ((a - 0x10000) & 0x3FF)
                    } else {
                        a
                    };
                    let to = if b > 0xFFFF {
                        0xD800 + ((b - 0x10000) >> 10)
                    } else {
                        b
                    };
                    if from > to {
                        return Err("Range out of order in character class".to_string());
                    }
                    // The units on either side of the range are members
                    // too, so an astral end is matched whole.
                    if a > 0xFFFF {
                        push_class_atom(&mut members, ClassAtom::Char(a), negated);
                    }
                    push_range(&mut members, from, to, negated);
                    if b > 0xFFFF {
                        push_class_atom(&mut members, ClassAtom::Char(b), negated);
                    }
                }
                // Annex B: a range with a class at either end is the two
                // ends and a `-`.
                (first, second) => {
                    push_class_atom(&mut members, first, negated);
                    members.push_str(&literal('-' as u32));
                    push_class_atom(&mut members, second, negated);
                }
            }
        }
        self.pos += 1;
        if members.is_empty() {
            // Only low surrogates (or high ones in a negated class), which
            // add nothing here.
            members.push_str(NOTHING);
        }
        Ok(format!("[{}{}]", if negated { "^" } else { "" }, members))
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

/// The astral characters whose high surrogates are `from..=to`, as a class
/// range.
fn astral_block(from: u32, to: u32) -> String {
    format!(
        r"\x{{{:X}}}-\x{{{:X}}}",
        0x10000 + ((from - 0xD800) << 10),
        0x10000 + ((to - 0xD800) << 10) + 0x3FF
    )
}

/// One code point as a literal for either crate: ASCII letters, digits and
/// `_`, and printable non-ASCII characters as they are, anything else as a
/// `\x{…}` escape, which neither crate gives another meaning. A lone
/// surrogate matches nothing (see `push_range`).
fn literal(unit: u32) -> String {
    if is_surrogate(unit) {
        return NOTHING.to_string();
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

/// A class member. JavaScript's class holds code units, and an astral
/// character is two of them. Here a class matches an astral character
/// only where JavaScript's would match both of its code units: so a
/// negated class leaves out every astral character that has either unit
/// among the members (see `push_range`).
fn push_class_atom(members: &mut String, atom: ClassAtom, negated: bool) {
    match atom {
        ClassAtom::Char(unit) if is_surrogate(unit) => push_range(members, unit, unit, negated),
        ClassAtom::Char(unit) if unit > 0xFFFF => {
            members.push_str(&literal(unit));
            if negated {
                let high = 0xD800 + ((unit - 0x10000) >> 10);
                members.push_str(&astral_block(high, high));
            }
        }
        ClassAtom::Char(unit) => members.push_str(&literal(unit)),
        ClassAtom::Set(set) => members.push_str(&set),
    }
}

/// The range `a-b` of code units as class members. Surrogates are not
/// characters, so they stand for the astral characters they encode: in a
/// class that is not negated, those with both units in the range (so the
/// range must hold every low surrogate); in a negated class, those with
/// either unit in it.
fn push_range(members: &mut String, a: u32, b: u32, negated: bool) {
    let mut write = |range: String| members.push_str(&range);
    if a <= b.min(0xD7FF) {
        write(format!(r"\x{{{:X}}}-\x{{{:X}}}", a, b.min(0xD7FF)));
    }
    let all_lows = a <= 0xDC00 && b >= 0xDFFF;
    let (high_from, high_to) = (a.max(0xD800), b.min(0xDBFF));
    if negated && all_lows {
        write(astral_block(0xD800, 0xDBFF));
    } else if high_from <= high_to && (negated || all_lows) {
        write(astral_block(high_from, high_to));
    }
    if a.max(0xE000) <= b {
        write(format!(r"\x{{{:X}}}-\x{{{:X}}}", a.max(0xE000), b));
    }
}
