// JSONata expression parser
// Mirrors parser.js from the reference implementation

#![allow(clippy::approx_constant)]

use crate::ast::{AstNode, BinaryOp, PathStep, UnaryOp};
use crate::signature::SignatureError;
use thiserror::Error;

/// Parser errors
/// The JSONata code for a token that turned up where an operand was expected.
///
/// jsonata-js splits this two ways: a *recognised* symbol used in prefix
/// position is S0211 ("cannot be used as a unary operator"), while something
/// that is not an operator at all is S0204 ("Unknown operator"). End of input
/// is neither -- it is S0207.
fn unexpected_token_message(token: &str) -> String {
    if token == "Eof" {
        return "S0207: Unexpected end of expression".to_string();
    }
    // A named token variant (`RightParen`, `GreaterThan`, `At`, `Colon`, ...)
    // is a symbol the lexer knows; a bare punctuation character is not.
    if token.chars().next().is_some_and(char::is_alphabetic) {
        format!("S0211: The symbol {token} cannot be used as a unary operator")
    } else {
        format!("S0204: Unknown operator: {token}")
    }
}

/// `\u` needs four hex digits (S0104); any other escape is simply unsupported
/// (S0103).
fn invalid_escape_message(seq: &str) -> String {
    if seq.starts_with('u') || seq.starts_with("\\u") {
        "S0104: The escape sequence \\u must be followed by 4 hex digits".to_string()
    } else {
        format!(
            "S0103: Unsupported escape sequence: \\{}",
            seq.trim_start_matches('\\')
        )
    }
}

/// Running out of input while expecting something is S0203; finding the wrong
/// thing is S0202. A missing *parameter name* is its own code, S0208.
fn expected_message(expected: &str, found: &str) -> String {
    if expected == "parameter name" {
        return "S0208: Parameter of function definition must be a variable name (start with $)"
            .to_string();
    }
    if found == "Eof" {
        format!("S0203: Expected {expected} before end of expression")
    } else {
        format!("S0202: Expected {expected}, got {found}")
    }
}

#[derive(Error, Debug)]
pub enum ParserError {
    #[error("{}", unexpected_token_message(.0))]
    UnexpectedToken(String),

    #[error("S0207: Unexpected end of expression")]
    UnexpectedEnd,

    #[error("Invalid syntax: {0}")]
    InvalidSyntax(String),

    #[error("Invalid number: {0}")]
    InvalidNumber(String),

    #[error("S0101: String literal must be terminated by a matching quote")]
    UnclosedString,

    #[error("{}", invalid_escape_message(.0))]
    InvalidEscape(String),

    /// No longer raised: an unclosed comment is `Coded` S0106, so the code
    /// leads the message. Kept so code matching on this variant still compiles.
    #[error("S0106: Comment has no closing tag")]
    UnclosedComment,

    #[error("S0105: Quoted property name must be terminated with a backquote (`)")]
    UnclosedBacktick,

    #[error("{}", expected_message(expected, found))]
    Expected { expected: String, found: String },

    /// A JSONata-spec-coded parse error (S0214-S0217 for the %/@ operators).
    /// Code is at the start of the message (matching the DateTimeError::Coded
    /// convention from the datetime picture-string engine) so
    /// test_reference_suite.py's extract_error_code() finds it.
    #[error("{code}: {message}")]
    Coded { code: &'static str, message: String },
}

impl ParserError {
    /// The full display-ready message: `Coded` variants (e.g. S0214) are
    /// already exactly "code: message" via `Display`, so they pass
    /// through unchanged; every other variant gets a "Parse error: "
    /// prefix added. Used by both the Python bindings (`src/lib.rs`) and
    /// the `jsonata` CLI.
    pub fn display_message(&self) -> String {
        let msg = self.to_string();
        if matches!(self, ParserError::Coded { .. }) {
            msg
        } else {
            format!("Parse error: {}", msg)
        }
    }
}

#[cfg(test)]
mod parser_error_display_message_tests {
    use super::ParserError;

    #[test]
    fn coded_error_passes_through_unchanged() {
        let e = ParserError::Coded {
            code: "S0214",
            message: "The % operator is invalid outside a path".to_string(),
        };
        assert_eq!(
            e.display_message(),
            "S0214: The % operator is invalid outside a path"
        );
    }

    #[test]
    fn uncoded_error_gets_parse_error_prefix() {
        // `InvalidNumber` is one of the variants that still carries no JSONata
        // code. It used to be `UnexpectedToken`, which now always produces one
        // (S0204/S0207/S0211) and so no longer exercises the uncoded path.
        let e = ParserError::InvalidNumber("1e999".to_string());
        assert_eq!(e.display_message(), "Parse error: Invalid number: 1e999");
    }

    /// The variants that gained codes render them *inside* the message, so the
    /// `Parse error:` prefix still applies -- `display_message` only strips the
    /// prefix for `Coded`, which carries its code structurally.
    #[test]
    fn variant_derived_codes_appear_in_the_message() {
        for (error, expected) in [
            (
                ParserError::UnexpectedToken("Eof".to_string()),
                "Parse error: S0207: Unexpected end of expression",
            ),
            (
                ParserError::UnexpectedToken("At".to_string()),
                "Parse error: S0211: The symbol At cannot be used as a unary operator",
            ),
            (
                ParserError::UnexpectedToken("!".to_string()),
                "Parse error: S0204: Unknown operator: !",
            ),
            (
                ParserError::UnclosedString,
                "Parse error: S0101: String literal must be terminated by a matching quote",
            ),
            (
                ParserError::Expected {
                    expected: "RightParen".to_string(),
                    found: "Eof".to_string(),
                },
                "Parse error: S0203: Expected RightParen before end of expression",
            ),
            (
                ParserError::Expected {
                    expected: "RightBracket".to_string(),
                    found: "Colon".to_string(),
                },
                "Parse error: S0202: Expected RightBracket, got Colon",
            ),
        ] {
            assert_eq!(error.display_message(), expected);
        }
    }
}

/// Token types for the lexer
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    // Literals
    String(String),
    Number(f64),
    True,
    False,
    Null,
    Undefined, // The `undefined` keyword
    Regex {
        pattern: String,
        flags: String,
    }, // /pattern/flags

    // Identifiers and operators
    Identifier(String),
    Variable(String),
    ParentVariable(String), // $$ variables
    /// A lambda opener -- `function` or `λ`. jsonata-js has no such keyword:
    /// its tokenizer emits both as ordinary names and only `parser.js`'s call
    /// handler treats one as a lambda, when it is the callee of a `(`. We keep
    /// a distinct token (the parser needs the distinction one token earlier
    /// than upstream does) but carry the lexeme, so the non-lambda position
    /// can fall back to exactly the name that was written.
    Function(String),

    // Operators
    Plus,
    Minus,
    Star,
    StarStar, // **
    Slash,
    Percent,
    Equal,
    NotEqual,
    LessThan,
    LessThanOrEqual,
    GreaterThan,
    GreaterThanOrEqual,
    And,
    Or,
    In,
    Ampersand,
    Dot,
    DotDot,
    Question,
    QuestionQuestion, // ??
    QuestionColon,    // ?:
    Colon,
    ColonEqual, // :=
    TildeArrow, // ~>

    // Delimiters
    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,
    LeftBrace,
    RightBrace,
    Comma,
    Semicolon,
    Caret, // ^ sort operator
    Pipe,  // | transform operator

    // Special
    Hash, // # index binding operator
    At,   // @ focus binding operator

    // Template strings (jsonata-js #860): `«` or `<<` opens one, carrying
    // the opener; then come text and `{` ... `}` embedded expressions, and
    // the closer that matches the opener ends it.
    TemplateStart(String),
    TemplateText(String),
    TemplateEnd,
    Eof,
}

/// The delimiters of a template string: each opener and the closer it needs.
/// A template ends at its own closer only, so the other form's delimiters
/// are ordinary text inside it (`<<a » b>>`, `«a >> b»`).
const TEMPLATE_DELIMITERS: [(&str, &str); 2] = [("\u{AB}", "\u{BB}"), ("<<", ">>")];

/// The characters that template text may escape as themselves, besides the
/// JSON escapes a string literal takes (jsonata-js `TEMPLATE_ESCAPES`).
const TEMPLATE_ESCAPES: &str = "{}<>\u{AB}\u{BB}";

/// One open template string. `depth` counts the unmatched `{` of the
/// embedded expression being lexed: zero means the lexer is in the template's
/// text, otherwise it is lexing ordinary tokens (jsonata-js keeps the same
/// stack in its tokenizer, so templates can nest inside `{}`).
struct TemplateFrame {
    close: &'static str,
    depth: usize,
}

/// The characters that end a name (or a `$` variable name) in jsonata-js's
/// tokenizer: the whitespace ` \t\n\r\v` and every character that starts
/// an operator, `!` and `~` included. Anything else, `«`, `»` and
/// non-letters among them, is part of the name.
fn ends_name(ch: char) -> bool {
    matches!(
        ch,
        ' ' | '\t'
            | '\n'
            | '\r'
            | '\u{B}'
            | '.'
            | '['
            | ']'
            | '{'
            | '}'
            | '('
            | ')'
            | ','
            | '@'
            | '#'
            | ';'
            | ':'
            | '?'
            | '+'
            | '-'
            | '*'
            | '/'
            | '%'
            | '|'
            | '='
            | '<'
            | '>'
            | '^'
            | '&'
            | '!'
            | '~'
    )
}

/// Lexer for tokenizing JSONata expressions
pub struct Lexer {
    input: Vec<char>,
    position: usize,
    last_token: Option<Token>,
    /// The open template strings, innermost last.
    templates: Vec<TemplateFrame>,
    /// Set by the parser when the token just passed is a binary operator,
    /// so that the next token is lexed where an operand starts. Only the
    /// parser can tell `2 * /a/` (multiplication) from `* / 2` (the
    /// wildcard, divided); see `operand_expected`.
    after_binary_operator: bool,
    /// Where the token last returned by `next_token` starts, in chars
    /// (after any whitespace and comments before it). Read only by
    /// [`trace`], for tools such as syntax highlighters.
    token_start: usize,
}

impl Lexer {
    pub fn new(input: String) -> Self {
        Lexer {
            input: input.chars().collect(),
            position: 0,
            last_token: None,
            templates: Vec::new(),
            after_binary_operator: false,
            token_start: 0,
        }
    }

    fn current(&self) -> Option<char> {
        self.input.get(self.position).copied()
    }

    fn peek(&self, offset: usize) -> Option<char> {
        self.input.get(self.position + offset).copied()
    }

    fn advance(&mut self) {
        if self.position < self.input.len() {
            self.position += 1;
        }
    }

    fn skip_whitespace(&mut self) {
        while self.current().is_some_and(|ch| ch.is_whitespace()) {
            self.advance();
        }
    }

    fn skip_comment(&mut self) -> Result<(), ParserError> {
        // We're at '/', check if next is '*'
        if self.peek(1) == Some('*') {
            self.advance(); // skip '/'
            self.advance(); // skip '*'

            // Find closing */
            loop {
                match self.current() {
                    None => {
                        return Err(ParserError::Coded {
                            code: "S0106",
                            message: "Comment has no closing tag".to_string(),
                        })
                    }
                    Some('*') if self.peek(1) == Some('/') => {
                        self.advance(); // skip '*'
                        self.advance(); // skip '/'
                        break;
                    }
                    Some(_) => self.advance(),
                }
            }
        }
        Ok(())
    }

    fn read_string(&mut self, quote_char: char) -> Result<String, ParserError> {
        let mut result = String::new();
        self.advance(); // skip opening quote

        loop {
            match self.current() {
                None => return Err(ParserError::UnclosedString),
                Some(ch) if ch == quote_char => {
                    self.advance(); // skip closing quote
                    return Ok(result);
                }
                Some('\\') => {
                    self.advance();
                    self.scan_escape("", &mut result)?;
                }
                Some(ch) => {
                    result.push(ch);
                    self.advance();
                }
            }
        }
    }

    /// Read four hex digits at the current position, as `\u` takes them.
    fn read_hex4(&mut self) -> Option<u32> {
        let hex: String = self
            .input
            .get(self.position..self.position + 4)?
            .iter()
            .collect();
        if !hex.chars().all(|h| h.is_ascii_hexdigit()) {
            return None;
        }
        self.position += 4;
        u32::from_str_radix(&hex, 16).ok()
    }

    /// Decode the escape sequence whose `\` has just been passed, appending
    /// it to `out` and moving past it (jsonata-js `scanEscape`, which string
    /// literals and template text share). `extra` lists the characters that
    /// may also be escaped as themselves. `\u` needs exactly four hex digits
    /// (S0104); anything else, the end of the input included, is S0103.
    ///
    /// jsonata-js decodes each `\u` to one UTF-16 unit, so a surrogate pair
    /// written as two escapes makes one character. An unpaired surrogate
    /// can't be held in a Rust string, so it is stored as its stand-in
    /// character (see `crate::surrogate`), which the string functions count
    /// as one character, as jsonata-js does.
    fn scan_escape(&mut self, extra: &str, out: &mut String) -> Result<(), ParserError> {
        let Some(ch) = self.current() else {
            return Err(ParserError::InvalidEscape("\\".to_string()));
        };
        let simple = match ch {
            '"' => Some('"'),
            '\\' => Some('\\'),
            '/' => Some('/'),
            'b' => Some('\u{0008}'),
            'f' => Some('\u{000C}'),
            'n' => Some('\n'),
            'r' => Some('\r'),
            't' => Some('\t'),
            c if extra.contains(c) => Some(c),
            _ => None,
        };
        if let Some(c) = simple {
            out.push(c);
            self.advance();
            return Ok(());
        }
        if ch != 'u' {
            return Err(ParserError::InvalidEscape(format!("\\{}", ch)));
        }
        self.advance(); // skip 'u'
        let bad_unicode = || ParserError::InvalidEscape("\\u".to_string());
        let code = self.read_hex4().ok_or_else(bad_unicode)?;
        if (0xD800..=0xDBFF).contains(&code) {
            // A high surrogate pairs with a low one that follows as another
            // `\u`. Otherwise it is unpaired, and whatever follows is read
            // on its own.
            if self.current() == Some('\\') && self.peek(1) == Some('u') {
                let after_high = self.position;
                self.position += 2;
                match self.read_hex4() {
                    Some(low) if (0xDC00..=0xDFFF).contains(&low) => {
                        let cp = 0x10000 + (code - 0xD800) * 0x400 + (low - 0xDC00);
                        out.push(char::from_u32(cp).ok_or_else(bad_unicode)?);
                        return Ok(());
                    }
                    _ => self.position = after_high,
                }
            }
            out.push(crate::surrogate::stand_in(code));
        } else if (0xDC00..=0xDFFF).contains(&code) {
            out.push(crate::surrogate::stand_in(code));
        } else {
            out.push(char::from_u32(code).ok_or_else(bad_unicode)?);
        }
        Ok(())
    }

    /// Whether the input at the current position starts with `text`.
    fn at(&self, text: &str) -> bool {
        let rest = self.input.get(self.position..).unwrap_or_default();
        text.chars().count() <= rest.len() && text.chars().zip(rest).all(|(c, r)| c == *r)
    }

    /// The next token of the innermost template's text: its closer, or the
    /// literal text up to the next unescaped `{` or the closer (jsonata-js
    /// `nextTemplateToken`). The end of the input is `Eof`, which the parser
    /// reports as an unterminated template (S0107). An unescaped `}` is
    /// S0108, so a stray brace is reported rather than kept as text.
    fn next_template_token(&mut self, close: &'static str) -> Result<Token, ParserError> {
        self.token_start = self.position;
        if self.position >= self.input.len() {
            return self.emit_token(Token::Eof);
        }
        if self.at(close) {
            self.position += close.chars().count();
            self.templates.pop();
            return self.emit_token(Token::TemplateEnd);
        }
        let mut text = String::new();
        while let Some(ch) = self.current() {
            if ch == '{' || self.at(close) {
                break;
            }
            match ch {
                '\\' => {
                    self.advance();
                    self.scan_escape(TEMPLATE_ESCAPES, &mut text)?;
                }
                '}' => {
                    return Err(ParserError::Coded {
                        code: "S0108",
                        message: "A } in template string text must be escaped as \\}".to_string(),
                    })
                }
                _ => {
                    text.push(ch);
                    self.advance();
                }
            }
        }
        self.emit_token(Token::TemplateText(text))
    }

    /// Whether the last token leaves the lexer where an operand starts, so
    /// that a `/` opens a regex and `<<` a template rather than being the
    /// division and less-than operators. jsonata-js asks its parser, which
    /// lexes in infix position only after an operand; this lexer judges
    /// from the token before, except after `*` and `%`. On their own those
    /// are operands (the wildcard and the parent operator), so the parser
    /// says when it has just read one as a binary operator.
    fn operand_expected(&self) -> bool {
        if self.after_binary_operator {
            return true;
        }
        match &self.last_token {
            None => true, // Start of expression
            Some(Token::LeftParen) | Some(Token::LeftBracket) | Some(Token::LeftBrace) => true,
            Some(Token::Comma) | Some(Token::Semicolon) | Some(Token::Colon) => true,
            Some(Token::Equal) | Some(Token::NotEqual) => true,
            Some(Token::LessThan) | Some(Token::LessThanOrEqual) => true,
            Some(Token::GreaterThan) | Some(Token::GreaterThanOrEqual) => true,
            Some(Token::Plus) | Some(Token::Minus) => true,
            Some(Token::Ampersand) | Some(Token::Question) | Some(Token::TildeArrow) => true,
            Some(Token::ColonEqual)
            | Some(Token::QuestionQuestion)
            | Some(Token::QuestionColon) => true,
            Some(Token::Dot) | Some(Token::DotDot) | Some(Token::Pipe) => true,
            Some(Token::And) | Some(Token::Or) | Some(Token::In) => true,
            // Deliberately NOT Token::Function or Token::Identifier("and"|"or"|"in"):
            // binary `and`/`or`/`in` already set `after_binary_operator = true` in
            // `parse_expression_impl`, so reaching here with an identifier means it
            // was parsed as a field name (a value), after which `/` divides.
            _ => false, // After values, an operator
        }
    }

    fn read_number(&mut self) -> Result<f64, ParserError> {
        let start = self.position;

        // Integer part (no minus sign - negation is handled as unary operator)
        if self.current() == Some('0') {
            self.advance();
        } else if self.current().is_some_and(|c| c.is_ascii_digit()) {
            while self.current().is_some_and(|c| c.is_ascii_digit()) {
                self.advance();
            }
        } else {
            return Err(ParserError::InvalidNumber("Expected digit".to_string()));
        }

        // Fractional part and exponent, as jsonata-js's tokenizer regex
        // `/^-?(0|([1-9][0-9]*))(\.[0-9]+)?([Ee][-+]?[0-9]+)?/` reads them:
        // each is taken only when digits follow, and is otherwise left for
        // the next token. So `2.a` is the number `2`, then `.` and `a` (a
        // path whose literal step is S0213), and `2..5` is `2`, `..`, `5`.
        if self.current() == Some('.') && self.peek(1).is_some_and(|c| c.is_ascii_digit()) {
            self.advance();
            while self.current().is_some_and(|c| c.is_ascii_digit()) {
                self.advance();
            }
        }

        if matches!(self.current(), Some('e') | Some('E')) {
            let sign = usize::from(matches!(self.peek(1), Some('+') | Some('-')));
            if self.peek(1 + sign).is_some_and(|c| c.is_ascii_digit()) {
                for _ in 0..=sign {
                    self.advance();
                }
                while self.current().is_some_and(|c| c.is_ascii_digit()) {
                    self.advance();
                }
            }
        }

        let num_str: String = self.input[start..self.position].iter().collect();
        let num: f64 = num_str
            .parse()
            .map_err(|_| ParserError::InvalidNumber(num_str.clone()))?;

        // Check for overflow to infinity
        if num.is_infinite() {
            return Err(ParserError::InvalidNumber(format!(
                "S0102: Number out of range: {}",
                num_str
            )));
        }

        Ok(num)
    }

    fn read_identifier(&mut self) -> String {
        let start = self.position;

        // Up to whitespace or an operator character, as jsonata-js reads a
        // name (`$` is neither, so `a$b` and `$a$b` are single names).
        while let Some(ch) = self.current() {
            if ends_name(ch) {
                break;
            }
            self.advance();
        }

        self.input[start..self.position].iter().collect()
    }

    fn read_backtick_name(&mut self) -> Result<String, ParserError> {
        self.advance(); // skip opening backtick
        let start = self.position;

        while let Some(ch) = self.current() {
            if ch == '`' {
                let name: String = self.input[start..self.position].iter().collect();
                self.advance(); // skip closing backtick
                return Ok(name);
            }
            self.advance();
        }

        Err(ParserError::UnclosedBacktick)
    }

    /// A regex literal, its opening `/` at the current position (jsonata-js
    /// `scanRegex`). The closing `/` is the first one outside brackets --
    /// `(`, `[` and `{` are counted against `)`, `]` and `}`, unless escaped
    /// -- with an even number of backslashes before it, so `/[/]/` is one
    /// regex. An empty pattern is S0301, a missing closing `/` S0302. Only
    /// `i` and `m` are flags; a letter after them is the next token.
    fn read_regex(&mut self) -> Result<Token, ParserError> {
        self.advance(); // skip opening /
        let start = self.position;
        let mut depth: i64 = 0;
        while let Some(ch) = self.current() {
            if ch == '/' && depth == 0 {
                let backslashes = self.input[start..self.position]
                    .iter()
                    .rev()
                    .take_while(|&&c| c == '\\')
                    .count();
                if backslashes % 2 == 0 {
                    let pattern: String = self.input[start..self.position].iter().collect();
                    if pattern.is_empty() {
                        return Err(ParserError::Coded {
                            code: "S0301",
                            message: "Empty regular expressions are not allowed".to_string(),
                        });
                    }
                    self.advance(); // skip closing /
                    let mut flags = String::new();
                    while let Some(flag @ ('i' | 'm')) = self.current() {
                        flags.push(flag);
                        self.advance();
                    }
                    return Ok(Token::Regex { pattern, flags });
                }
            }
            let escaped = self.position > 0 && self.input[self.position - 1] == '\\';
            match ch {
                '(' | '[' | '{' if !escaped => depth += 1,
                ')' | ']' | '}' if !escaped => depth -= 1,
                _ => {}
            }
            self.advance();
        }
        Err(ParserError::Coded {
            code: "S0302",
            message: "No terminating / in regular expression".to_string(),
        })
    }

    fn emit_token(&mut self, token: Token) -> Result<Token, ParserError> {
        self.after_binary_operator = false;
        self.last_token = Some(token.clone());
        Ok(token)
    }

    pub fn next_token(&mut self) -> Result<Token, ParserError> {
        // Inside a template's text, a `{` is lexed below as an operator,
        // starting an embedded expression; anything else is text.
        if let Some(frame) = self.templates.last() {
            if frame.depth == 0 && self.current() != Some('{') {
                let close = frame.close;
                return self.next_template_token(close);
            }
        }
        loop {
            self.skip_whitespace();
            self.token_start = self.position;

            // The start of a template string: `«`, or `<<` where an operand
            // starts (elsewhere `<` is less-than, so `"a"<<<b>>` is
            // `"a" < <<b>>`). Before the two-character operators, so that
            // `<<=` opens a template.
            if let Some(&(open, close)) = TEMPLATE_DELIMITERS
                .iter()
                .find(|(open, _)| (*open != "<<" || self.operand_expected()) && self.at(open))
            {
                self.position += open.chars().count();
                self.templates.push(TemplateFrame { close, depth: 0 });
                return self.emit_token(Token::TemplateStart(open.to_string()));
            }

            match self.current() {
                None => return Ok(Token::Eof),

                // Comments
                Some('/') if self.peek(1) == Some('*') => {
                    self.skip_comment()?;
                    continue; // Skip whitespace again after comment
                }

                // String literals
                Some('"') => {
                    let s = self.read_string('"')?;
                    return self.emit_token(Token::String(s));
                }
                Some('\'') => {
                    let s = self.read_string('\'')?;
                    return self.emit_token(Token::String(s));
                }

                // Backtick names
                Some('`') => {
                    let name = self.read_backtick_name()?;
                    return self.emit_token(Token::Identifier(name));
                }

                // Numbers (positive only - negation handled as unary operator)
                Some(ch) if ch.is_ascii_digit() => {
                    let num = self.read_number()?;
                    return self.emit_token(Token::Number(num));
                }

                // Variables (start with $). jsonata-js reads everything after
                // the leading `$` up to a delimiter as the variable name, `$`
                // included: `$$` is the variable named `$` (the input), `$$a`
                // is the variable named `$a` -- not a field lookup on the
                // parent (#201) -- and `$a$b` is the variable named `a$b`.
                Some('$') => {
                    self.advance(); // skip the leading $
                    let name = self.read_identifier();
                    if name == "$" {
                        return self.emit_token(Token::ParentVariable(String::new()));
                    }
                    return self.emit_token(Token::Variable(name));
                }

                // Two-character operators
                Some('.') if self.peek(1) == Some('.') => {
                    self.advance();
                    self.advance();
                    return self.emit_token(Token::DotDot);
                }
                Some(':') if self.peek(1) == Some('=') => {
                    self.advance();
                    self.advance();
                    return self.emit_token(Token::ColonEqual);
                }
                Some('!') if self.peek(1) == Some('=') => {
                    self.advance();
                    self.advance();
                    return self.emit_token(Token::NotEqual);
                }
                Some('>') if self.peek(1) == Some('=') => {
                    self.advance();
                    self.advance();
                    return self.emit_token(Token::GreaterThanOrEqual);
                }
                Some('<') if self.peek(1) == Some('=') => {
                    self.advance();
                    self.advance();
                    return self.emit_token(Token::LessThanOrEqual);
                }
                Some('~') if self.peek(1) == Some('>') => {
                    self.advance();
                    self.advance();
                    return self.emit_token(Token::TildeArrow);
                }

                // Single-character operators and delimiters
                Some('(') => {
                    self.advance();
                    return self.emit_token(Token::LeftParen);
                }
                Some(')') => {
                    self.advance();
                    return self.emit_token(Token::RightParen);
                }
                Some('[') => {
                    self.advance();
                    return self.emit_token(Token::LeftBracket);
                }
                Some(']') => {
                    self.advance();
                    return self.emit_token(Token::RightBracket);
                }
                // Inside a template, braces are counted: the `}` that brings
                // the count back to zero ends the embedded expression and
                // resumes the template's text.
                Some('{') => {
                    self.advance();
                    if let Some(frame) = self.templates.last_mut() {
                        frame.depth += 1;
                    }
                    return self.emit_token(Token::LeftBrace);
                }
                Some('}') => {
                    self.advance();
                    if let Some(frame) = self.templates.last_mut() {
                        frame.depth = frame.depth.saturating_sub(1);
                    }
                    return self.emit_token(Token::RightBrace);
                }
                Some(',') => {
                    self.advance();
                    return self.emit_token(Token::Comma);
                }
                Some(';') => {
                    self.advance();
                    return self.emit_token(Token::Semicolon);
                }
                Some(':') => {
                    self.advance();
                    return self.emit_token(Token::Colon);
                }
                Some('?') if self.peek(1) == Some('?') => {
                    self.advance();
                    self.advance();
                    return self.emit_token(Token::QuestionQuestion);
                }
                Some('?') if self.peek(1) == Some(':') => {
                    self.advance();
                    self.advance();
                    return self.emit_token(Token::QuestionColon);
                }
                Some('?') => {
                    self.advance();
                    return self.emit_token(Token::Question);
                }
                Some('λ') => {
                    // Lambda symbol (alternative to "function" keyword).
                    // Recorded via emit_token, like the `function` spelling it
                    // stands in for, so a following `/` is judged against it
                    // rather than against whatever preceded it.
                    self.advance();
                    return self.emit_token(Token::Function("λ".to_string()));
                }
                Some('.') => {
                    self.advance();
                    return self.emit_token(Token::Dot);
                }
                Some('+') => {
                    self.advance();
                    return self.emit_token(Token::Plus);
                }
                Some('-') => {
                    self.advance();
                    return self.emit_token(Token::Minus);
                }
                Some('*') if self.peek(1) == Some('*') => {
                    self.advance();
                    self.advance();
                    return self.emit_token(Token::StarStar);
                }
                Some('*') => {
                    self.advance();
                    return self.emit_token(Token::Star);
                }
                Some('/') => {
                    // A regex literal where an operand starts, otherwise the
                    // division operator (#205: `$f := /a/` and `$string(/a/)`
                    // were read as division).
                    let is_regex = self.operand_expected();

                    if is_regex {
                        let tok = self.read_regex()?;
                        return self.emit_token(tok);
                    } else {
                        self.advance();
                        return self.emit_token(Token::Slash);
                    }
                }
                Some('%') => {
                    self.advance();
                    return self.emit_token(Token::Percent);
                }
                Some('^') => {
                    self.advance();
                    return self.emit_token(Token::Caret);
                }
                Some('#') => {
                    self.advance();
                    return self.emit_token(Token::Hash);
                }
                Some('@') => {
                    self.advance();
                    return self.emit_token(Token::At);
                }
                Some('=') => {
                    self.advance();
                    return self.emit_token(Token::Equal);
                }
                Some('<') => {
                    self.advance();
                    return self.emit_token(Token::LessThan);
                }
                Some('>') => {
                    self.advance();
                    return self.emit_token(Token::GreaterThan);
                }
                Some('&') => {
                    self.advance();
                    return self.emit_token(Token::Ampersand);
                }
                Some('|') => {
                    self.advance();
                    return self.emit_token(Token::Pipe);
                }

                // `!` and `~` on their own are not operators (jsonata-js
                // lexes them only to end a name).
                Some(ch @ ('!' | '~')) => {
                    return Err(ParserError::UnexpectedToken(ch.to_string()));
                }

                // Identifiers and keywords: as in jsonata-js, a name is any
                // run of characters up to whitespace or an operator
                // character, so `»` or `€` is a name too.
                Some(_) => {
                    let ident = self.read_identifier();
                    let tok = match ident.as_str() {
                        "true" => Token::True,
                        "false" => Token::False,
                        "null" => Token::Null,
                        "undefined" => Token::Undefined,
                        "function" => Token::Function(ident),
                        // "and", "or", "in" are now contextual keywords (handled in parser)
                        _ => Token::Identifier(ident),
                    };
                    return self.emit_token(tok);
                }
            }
        }
    }
}

// Same constants `evaluate_internal` (src/evaluator.rs) and
// ast_transform.rs's `resolve_ancestry` use for their analogous
// native-stack safety nets -- see those for the full rationale. Kept as
// separate constants (rather than reused from those modules) since this
// module has no dependency on them and the guards are conceptually
// independent safety nets.
const PARSER_RED_ZONE: usize = 128 * 1024;
const PARSER_GROW_STACK_SIZE: usize = 8 * 1024 * 1024;

// Same ceiling as ast_transform.rs's MAX_TRANSFORM_DEPTH (1000), chosen for
// consistency: a tree that passes THIS guard (enforced earlier, at parse
// construction time) should also comfortably pass ast_transform's guard
// afterward, which stays in place as harmless defense-in-depth. Empirically
// verified (this task, scratch test, 1MB-stack thread, release build) that
// n=999 succeeds and n=1001 fails gracefully with U1002 for BOTH the
// deeply-parenthesized case (real recursive descent per level, the more
// expensive of the two shapes since `stacker::maybe_grow`'s growth still
// costs real stack per `parse_expression` call) and the flat-arithmetic
// loop-driven case -- so 1000 has essentially zero headroom by construction
// (that's the point: it's an exact ceiling match with ast_transform, not an
// independently-tuned one) but is not itself unsafe at that ceiling.
const MAX_PARSE_DEPTH: usize = 1000;

/// Parser for JSONata expressions using Pratt parsing
pub struct Parser {
    lexer: Lexer,
    current_token: Token,
    /// Current expression-nesting depth, shared by two structurally
    /// different growth patterns (see `parse_expression`/
    /// `parse_expression_impl`): recursive descent (parens, unary
    /// operands, array/object elements, function args, blocks -- depth
    /// grows by 1 per actual recursive call to `parse_expression` and
    /// shrinks back on return) and loop-driven left-nesting (flat
    /// `1+1+1+...` chains -- a SINGLE call's `loop { .. }` reassigns `lhs`
    /// to a deeper node every iteration without a new recursive call).
    /// Both must be bounded by this one counter; see `MAX_PARSE_DEPTH`.
    depth: usize,
    /// Set when the input ended where an operand should be; see
    /// `parse_primary`.
    missing_operand: bool,
    /// Every token read, with its span, when built by [`trace`].
    trace: Option<Vec<SpannedToken>>,
}

impl Parser {
    pub fn new(input: String) -> Result<Self, ParserError> {
        let mut lexer = Lexer::new(input);
        let current_token = lexer.next_token()?;
        Ok(Parser {
            lexer,
            current_token,
            depth: 0,
            missing_operand: false,
            trace: None,
        })
    }

    /// The node for calling `lhs` with `args`, where `lhs` is the raw node
    /// before `(` (in a path, `(` binds tighter than `.`, so `a.b()` calls
    /// `b()` in each context item). A name or a `$` variable is a function
    /// call by name; other expressions are evaluated and their value
    /// called; calling a value that isn't a function is T1006 when it is
    /// evaluated, as in jsonata-js.
    fn call_node(lhs: AstNode, args: Vec<AstNode>) -> AstNode {
        match lhs {
            AstNode::Path { steps } => match <[PathStep; 1]>::try_from(steps) {
                Ok(
                    [PathStep {
                        node: AstNode::Name(name),
                        ..
                    }],
                ) => AstNode::Function {
                    name,
                    args,
                    is_builtin: false,
                },
                Ok([step]) => AstNode::Call {
                    procedure: Box::new(AstNode::Path { steps: vec![step] }),
                    args,
                },
                Err(steps) => AstNode::Call {
                    procedure: Box::new(AstNode::Path { steps }),
                    args,
                },
            },
            AstNode::Variable(name) => AstNode::Function {
                name,
                args,
                is_builtin: true,
            },
            procedure => AstNode::Call {
                procedure: Box::new(procedure),
                args,
            },
        }
    }

    fn advance(&mut self) -> Result<(), ParserError> {
        self.current_token = self.lexer.next_token()?;
        if let Some(trace) = self.trace.as_mut() {
            trace.push(SpannedToken {
                token: self.current_token.clone(),
                start: self.lexer.token_start,
                end: self.lexer.position,
            });
        }
        Ok(())
    }

    fn expect(&mut self, expected: Token) -> Result<(), ParserError> {
        if std::mem::discriminant(&self.current_token) == std::mem::discriminant(&expected) {
            self.advance()?;
            Ok(())
        } else {
            Err(ParserError::Expected {
                expected: format!("{:?}", expected),
                found: format!("{:?}", self.current_token),
            })
        }
    }

    /// The rest of a template string, its opener just passed (jsonata-js's
    /// `(template)` nud): literal text and `{expr}` embedded expressions, up
    /// to the closer. An empty `{}` contributes nothing. The input ending
    /// inside the template's text is S0107.
    fn parse_template(&mut self, close: &str) -> Result<AstNode, ParserError> {
        let mut parts = Vec::new();
        loop {
            match &self.current_token {
                Token::TemplateText(text) => {
                    parts.push(AstNode::String(text.clone()));
                    self.advance()?;
                }
                Token::LeftBrace => {
                    self.advance()?;
                    if self.current_token != Token::RightBrace {
                        parts.push(self.parse_expression(0)?);
                    }
                    self.expect(Token::RightBrace)?;
                }
                Token::TemplateEnd => {
                    self.advance()?;
                    return Ok(AstNode::Template(parts));
                }
                Token::Eof => {
                    return Err(ParserError::Coded {
                        code: "S0107",
                        message: format!("Template string must be terminated with {close}"),
                    })
                }
                // The lexer gives nothing else inside a template's text.
                other => return Err(ParserError::UnexpectedToken(format!("{other:?}"))),
            }
        }
    }

    /// Get the binding power (precedence) for the current token
    fn binding_power(&self, token: &Token) -> Option<(u8, u8)> {
        // Returns (left_bp, right_bp) for left and right binding power
        // Higher numbers = higher precedence
        match token {
            // Contextual keywords (treated as operators when in infix position)
            Token::Identifier(name) if name == "or" => Some((25, 26)),
            Token::Identifier(name) if name == "and" => Some((30, 31)),
            Token::Identifier(name) if name == "in" => Some((40, 41)),
            // Regular operators
            Token::Or => Some((25, 26)),
            Token::And => Some((30, 31)),
            Token::Equal
            | Token::NotEqual
            | Token::LessThan
            | Token::LessThanOrEqual
            | Token::GreaterThan
            | Token::GreaterThanOrEqual
            | Token::In => Some((40, 41)),
            Token::Ampersand => Some((50, 51)),
            Token::Plus | Token::Minus => Some((50, 51)),
            Token::Star | Token::Slash | Token::Percent => Some((60, 61)),
            // The path operators bind as in jsonata-js (`operators` in
            // parser.js): `.` is 75, `[`, `(`, `#` and `@` are 80, a
            // group-by `{` is 70 and a sort `^` is 40. So `a.b[0]` is
            // `a.(b[0])` and `a.b{k: v}` is `(a.b){k: v}`, and ast_transform
            // builds the path from them as `processAST` does.
            Token::Dot => Some((75, 76)),
            Token::LeftBracket => Some((80, 81)),
            Token::LeftParen => Some((80, 81)),
            Token::LeftBrace => Some((70, 71)),
            Token::Caret => Some((40, 41)),
            Token::Hash => Some((80, 81)),
            Token::At => Some((80, 81)),
            Token::Question => Some((20, 21)),
            Token::QuestionQuestion => Some((15, 16)), // Coalescing operator
            Token::QuestionColon => Some((15, 16)),    // Default operator
            Token::DotDot => Some((20, 21)),
            Token::ColonEqual => Some((10, 9)), // Right associative
            // Chain/pipe operator: 40 as in jsonata-js, so `"a" & "b" ~> $f` applies
            // $f to "ab".
            Token::TildeArrow => Some((40, 41)),
            _ => None,
        }
    }

    /// Parse a function signature: <param-types:return-type>
    fn parse_signature(&mut self) -> Result<String, ParserError> {
        // Expect <
        if self.current_token != Token::LessThan {
            return Err(ParserError::Expected {
                expected: "<".to_string(),
                found: format!("{:?}", self.current_token),
            });
        }

        // Build signature string by collecting characters until we find >
        let mut signature = String::from("<");
        self.advance()?; // skip <

        // Collect all characters until we find the closing >
        // This is a bit tricky because we need to handle nested <> for array types like a<s>
        let mut depth = 1;

        while depth > 0 && self.current_token != Token::Eof {
            match &self.current_token {
                Token::LessThan => {
                    signature.push('<');
                    depth += 1;
                    self.advance()?;
                }
                Token::GreaterThan => {
                    depth -= 1;
                    if depth > 0 {
                        signature.push('>');
                    }
                    self.advance()?;
                }
                Token::Minus => {
                    signature.push('-');
                    self.advance()?;
                }
                Token::Plus => {
                    signature.push('+');
                    self.advance()?;
                }
                Token::Colon => {
                    signature.push(':');
                    self.advance()?;
                }
                Token::Question => {
                    signature.push('?');
                    self.advance()?;
                }
                Token::QuestionColon => {
                    // ?:  gets tokenized as QuestionColon in signatures like s?:s
                    signature.push('?');
                    signature.push(':');
                    self.advance()?;
                }
                Token::QuestionQuestion => {
                    // ?? (the coalescing operator's token) in a lazy optional
                    // parameter like n?? or n-? (jsonata-js 2.3.3 suite);
                    // parser.js adds each token's text to the signature.
                    signature.push_str("??");
                    self.advance()?;
                }
                Token::Identifier(s) => {
                    signature.push_str(s);
                    self.advance()?;
                }
                Token::LeftParen | Token::RightParen => {
                    // Handle parentheses for union types like (ns)
                    let c = if self.current_token == Token::LeftParen {
                        '('
                    } else {
                        ')'
                    };
                    signature.push(c);
                    self.advance()?;
                }
                _ => {
                    return Err(ParserError::UnexpectedToken(format!(
                        "Unexpected token in signature: {:?}",
                        self.current_token
                    )));
                }
            }
        }

        if depth > 0 {
            return Err(ParserError::Coded {
                code: "S0203",
                message: "Expected \">\" before end of expression".to_string(),
            });
        }

        signature.push('>');

        // jsonata-js validates the signature here, *before* advancing to the
        // body's `{` (parser.js:670), so a bad signature outranks whatever the
        // token stream does next -- which is what makes `<(sa<n>)>>` S0402
        // upstream rather than the S0202 its stray trailing `>` would earn.
        //
        // Only the two codes upstream raises at parse time are escalated.
        // signature.js's parseSignature switch has no default case, so a
        // character it does not recognise is skipped silently; ours rejects
        // it. Escalating the rest would turn every one of those strictness
        // gaps into a new parse failure, so they stay deferred to call time.
        match crate::signature::Signature::parse(&signature) {
            Err(SignatureError::TypeParameterNotAllowed { .. }) => {
                return Err(ParserError::Coded {
                    code: "S0401",
                    message: "Type parameters can only be applied to functions and arrays"
                        .to_string(),
                })
            }
            Err(SignatureError::ChoiceGroupParameterized { .. }) => {
                return Err(ParserError::Coded {
                    code: "S0402",
                    message: "Choice groups containing parameterized types are not supported"
                        .to_string(),
                })
            }
            _ => {}
        }

        Ok(signature)
    }

    /// Parse a primary expression (literals, identifiers, variables, grouping)
    fn parse_primary(&mut self) -> Result<AstNode, ParserError> {
        match &self.current_token {
            // The input ended where an operand should be. jsonata-js's parser
            // takes its end token as the operand and goes on, so whatever
            // expects a token next reports S0203 ("Expected ) before end of
            // expression"); only if nothing does is the end token found in
            // the tree, and that is S0207 (`parse_raw`).
            Token::Eof => {
                self.missing_operand = true;
                Ok(AstNode::Undefined)
            }
            Token::String(s) => {
                let value = s.clone();
                self.advance()?;
                Ok(AstNode::String(value))
            }
            Token::Number(n) => {
                let value = *n;
                self.advance()?;
                Ok(AstNode::Number(value))
            }
            Token::True => {
                self.advance()?;
                Ok(AstNode::Boolean(true))
            }
            Token::False => {
                self.advance()?;
                Ok(AstNode::Boolean(false))
            }
            Token::Null => {
                self.advance()?;
                Ok(AstNode::Null)
            }
            Token::Undefined => {
                self.advance()?;
                Ok(AstNode::Undefined)
            }
            Token::Regex { pattern, flags } => {
                let pat = pattern.clone();
                let flg = flags.clone();
                self.advance()?;
                Ok(AstNode::Regex {
                    pattern: pat,
                    flags: flg,
                })
            }
            Token::Identifier(name) => {
                let name = name.clone();
                self.advance()?;
                Ok(AstNode::Path {
                    steps: vec![PathStep::new(AstNode::Name(name))],
                })
            }
            Token::Variable(name) => {
                let name = name.clone();
                self.advance()?;
                Ok(AstNode::Variable(name))
            }
            Token::TemplateStart(open) => {
                let close = TEMPLATE_DELIMITERS
                    .iter()
                    .find(|(o, _)| o == open)
                    .map_or(">>", |(_, c)| *c);
                self.advance()?;
                self.parse_template(close)
            }
            Token::ParentVariable(name) => {
                let name = name.clone();
                self.advance()?;
                Ok(AstNode::ParentVariable(name))
            }
            Token::LeftParen => {
                self.advance()?; // skip '('

                // Empty parentheses are an empty block, as in jsonata-js: it
                // evaluates to undefined, and as a path step
                // (`Account.Order.().%`) the ancestry pass walks past it.
                if self.current_token == Token::RightParen {
                    self.advance()?;
                    return Ok(AstNode::Block(Vec::new()));
                }

                // Parse block expressions (separated by semicolons)
                // NOTE: Parentheses ALWAYS create a block in JSONata, even with a single expression.
                // This is important for variable scoping - ( $x := value ) creates a new scope.
                let mut expressions = vec![self.parse_expression(0)?];

                while self.current_token == Token::Semicolon {
                    self.advance()?;
                    if self.current_token == Token::RightParen {
                        break;
                    }
                    expressions.push(self.parse_expression(0)?);
                }

                self.expect(Token::RightParen)?;

                // Always create a block, matching JavaScript implementation
                Ok(AstNode::Block(expressions))
            }
            Token::LeftBracket => {
                self.advance()?; // skip '['

                let mut elements = Vec::new();

                if self.current_token != Token::RightBracket {
                    loop {
                        let element = self.parse_expression(0)?;
                        elements.push(element);

                        if self.current_token != Token::Comma {
                            break;
                        }
                        self.advance()?;
                    }
                }

                self.expect(Token::RightBracket)?;
                Ok(AstNode::Array(elements))
            }
            Token::LeftBrace => {
                self.advance()?; // skip '{'

                let mut pairs = Vec::new();

                if self.current_token != Token::RightBrace {
                    loop {
                        let key = self.parse_expression(0)?;
                        self.expect(Token::Colon)?;
                        let value = self.parse_expression(0)?;
                        pairs.push((key, value));

                        if self.current_token != Token::Comma {
                            break;
                        }
                        self.advance()?;
                    }
                }

                self.expect(Token::RightBrace)?;
                Ok(AstNode::Object(pairs))
            }
            Token::Pipe => {
                // Transform operator: |location|update[,delete]|
                self.advance()?; // skip first '|'

                // Parse location expression
                let location = self.parse_expression(0)?;

                // Expect second '|'
                self.expect(Token::Pipe)?;

                // Parse update expression (object constructor)
                let update = self.parse_expression(0)?;

                // Check for optional delete part
                let delete = if self.current_token == Token::Comma {
                    self.advance()?; // skip comma
                    Some(Box::new(self.parse_expression(0)?))
                } else {
                    None
                };

                // Expect final '|'
                self.expect(Token::Pipe)?;

                Ok(AstNode::Transform {
                    location: Box::new(location),
                    update: Box::new(update),
                    delete,
                })
            }
            Token::Minus => {
                self.advance()?;
                // jsonata-js's prefix `-` takes `expression(70)`, which stops
                // at an operator of binding power 70, such as a group-by.
                let operand = self.parse_expression(71)?;
                Ok(AstNode::Unary {
                    op: UnaryOp::Negate,
                    operand: Box::new(operand),
                })
            }
            Token::Star => {
                // Wildcard operator in primary position
                self.advance()?;
                Ok(AstNode::Wildcard)
            }
            Token::StarStar => {
                // Descendant operator in primary position
                self.advance()?;
                Ok(AstNode::Descendant)
            }
            Token::Percent => {
                // Parent operator in primary position. Label is resolved by
                // ast_transform -- this empty string is never observed by
                // the evaluator (ast_transform fills every AstNode::Parent
                // ("") with a real label or errors S0217).
                self.advance()?;
                Ok(AstNode::Parent(String::new()))
            }
            Token::Function(lexeme) => {
                // Parse lambda: function($param1, $param2, ...) { body }
                let lexeme = lexeme.clone();
                self.advance()?; // skip 'function' / 'λ'

                // Only a `(` makes this a lambda. Upstream reaches the same
                // rule from the other side -- `function` is a name there, and
                // parser.js:642 promotes the *call* to a lambda when its
                // callee is that name -- so anything else is an ordinary path
                // step. That is why `unknown(function)` gets as far as
                // evaluating `unknown` and fails T1006, rather than failing on
                // the shape of a lambda nobody wrote.
                if self.current_token != Token::LeftParen {
                    return Ok(AstNode::Path {
                        steps: vec![PathStep::new(AstNode::Name(lexeme))],
                    });
                }
                self.expect(Token::LeftParen)?;

                // Parse parameters
                let mut params = Vec::new();
                if self.current_token != Token::RightParen {
                    loop {
                        match &self.current_token {
                            Token::Variable(name) => {
                                params.push(name.clone());
                                self.advance()?;
                            }
                            // jsonata-js reads the parameters as call
                            // arguments, so at the end of the input it
                            // expects the `)` (S0203) before it checks them.
                            Token::Eof => {
                                return Err(ParserError::Expected {
                                    expected: ")".to_string(),
                                    found: "Eof".to_string(),
                                })
                            }
                            _ => {
                                return Err(ParserError::Expected {
                                    expected: "parameter name".to_string(),
                                    found: format!("{:?}", self.current_token),
                                })
                            }
                        }

                        if self.current_token != Token::Comma {
                            break;
                        }
                        self.advance()?; // skip comma
                    }
                }

                self.expect(Token::RightParen)?;

                // Check for optional signature: <type-type:returntype>
                let signature = if self.current_token == Token::LessThan {
                    Some(self.parse_signature()?)
                } else {
                    None
                };

                self.expect(Token::LeftBrace)?;

                // Parse body
                let body = self.parse_expression(0)?;

                self.expect(Token::RightBrace)?;

                // Apply tail call optimization to the body
                let (optimized_body, is_thunk) = Self::tail_call_optimize(body);

                Ok(AstNode::Lambda {
                    params,
                    body: Box::new(optimized_body),
                    signature,
                    thunk: is_thunk,
                })
            }
            _ => Err(ParserError::UnexpectedToken(format!(
                "{:?}",
                self.current_token
            ))),
        }
    }

    /// Bumps the shared nesting-depth counter and errors out gracefully
    /// (`U1002`) once `MAX_PARSE_DEPTH` is exceeded, instead of letting
    /// either growth pattern (recursive descent or loop-driven
    /// left-nesting -- see `Parser::depth`'s doc comment) overflow the
    /// native stack. New error code `U1002` (no jsonata-js equivalent):
    /// reuses the same code `ast_transform.rs`'s `resolve_ancestry` guard
    /// introduced for the same conceptual guard, enforced earlier in the
    /// pipeline (at raw-parse construction time, before ast_transform ever
    /// runs).
    fn bump_parse_depth(&mut self) -> Result<(), ParserError> {
        self.depth += 1;
        if self.depth > MAX_PARSE_DEPTH {
            return Err(ParserError::Coded {
                code: "U1002",
                message: format!(
                    "Stack overflow - maximum expression nesting depth ({}) exceeded while parsing expression",
                    MAX_PARSE_DEPTH
                ),
            });
        }
        Ok(())
    }

    /// Parse an expression with Pratt parsing.
    ///
    /// Thin wrapper around `parse_expression_impl` that owns the
    /// entry-depth push/pop (matching `evaluate_internal`'s
    /// `stacker::maybe_grow` pattern in src/evaluator.rs): every actual
    /// recursive call to `parse_expression` (parens, unary operands,
    /// array/object elements, function args, blocks, ...) bumps `self.depth`
    /// on entry and restores it to the pre-call value on return, so depth
    /// accumulated while parsing one subtree never leaks into an unrelated
    /// sibling subtree parsed afterward. Loop-driven left-nesting (the flat
    /// `1+1+1+...` case, where `parse_expression_impl`'s own `loop { .. }`
    /// reassigns `lhs` to a deeper node every iteration WITHOUT a new
    /// recursive call) is bounded separately, by additional `bump_parse_depth`
    /// calls at each `lhs = ..` reassignment site inside that loop.
    fn parse_expression(&mut self, min_bp: u8) -> Result<AstNode, ParserError> {
        let entry_depth = self.depth;
        self.bump_parse_depth()?;

        let result = stacker::maybe_grow(PARSER_RED_ZONE, PARSER_GROW_STACK_SIZE, || {
            self.parse_expression_impl(min_bp)
        });

        self.depth = entry_depth;
        result
    }

    fn parse_expression_impl(&mut self, min_bp: u8) -> Result<AstNode, ParserError> {
        let mut lhs = self.parse_primary()?;

        loop {
            // Check for end of expression
            if matches!(
                self.current_token,
                Token::Eof
                    | Token::RightParen
                    | Token::RightBracket
                    | Token::RightBrace
                    | Token::Comma
                    | Token::Semicolon
                    | Token::Colon
            ) {
                break;
            }

            // Get binding power for current operator
            let (left_bp, right_bp) = match self.binding_power(&self.current_token) {
                Some(bp) => bp,
                None => break,
            };

            if left_bp < min_bp {
                break;
            }

            // The path operators `.`, `[`, `{`, `^`, `@` and `#` build raw
            // nodes, as jsonata-js's parser does; ast_transform then turns
            // them into paths, as its `processAST` does, raising their
            // errors in its order.
            match &self.current_token {
                Token::Dot => {
                    self.advance()?;
                    let rhs = self.parse_expression(right_bp)?;
                    self.bump_parse_depth()?;
                    lhs = AstNode::Binary {
                        op: BinaryOp::Map,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    };
                }
                Token::LeftBracket => {
                    self.advance()?;
                    // `[]` is the keepSingleton marker, not the filter `[true]`.
                    let (op, rhs) = if self.current_token == Token::RightBracket {
                        (BinaryOp::KeepArray, AstNode::Undefined)
                    } else {
                        (BinaryOp::Filter, self.parse_expression(0)?)
                    };
                    self.expect(Token::RightBracket)?;
                    self.bump_parse_depth()?;
                    lhs = AstNode::Binary {
                        op,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    };
                }
                Token::LeftParen => {
                    self.advance()?;

                    let mut args = Vec::new();

                    if self.current_token != Token::RightParen {
                        loop {
                            // Check for ? placeholder (partial application)
                            if self.current_token == Token::Question {
                                args.push(AstNode::Placeholder);
                                self.advance()?;
                            } else {
                                args.push(self.parse_expression(0)?);
                            }

                            if self.current_token != Token::Comma {
                                break;
                            }
                            self.advance()?;
                        }
                    }

                    self.expect(Token::RightParen)?;
                    self.bump_parse_depth()?;
                    lhs = Self::call_node(lhs, args);
                }
                Token::Question => {
                    self.advance()?;
                    let then_branch = self.parse_expression(0)?;

                    let else_branch = if self.current_token == Token::Colon {
                        self.advance()?;
                        // Use 0 for right-associativity: a ? b : c ? d : e parses as a ? b : (c ? d : e)
                        Some(Box::new(self.parse_expression(0)?))
                    } else {
                        None
                    };

                    self.bump_parse_depth()?;
                    lhs = AstNode::Conditional {
                        condition: Box::new(lhs),
                        then_branch: Box::new(then_branch),
                        else_branch,
                    };
                }
                Token::LeftBrace => {
                    // A group-by: `lhs{key: value, ...}`.
                    self.advance()?; // skip '{'

                    let mut pairs = Vec::new();

                    if self.current_token != Token::RightBrace {
                        loop {
                            let key = self.parse_expression(0)?;
                            self.expect(Token::Colon)?;
                            let value = self.parse_expression(0)?;
                            pairs.push((key, value));

                            if self.current_token != Token::Comma {
                                break;
                            }
                            self.advance()?; // skip comma
                        }
                    }

                    self.expect(Token::RightBrace)?;

                    self.bump_parse_depth()?;
                    lhs = AstNode::ObjectTransform {
                        input: Box::new(lhs),
                        pattern: pairs,
                    };
                }
                Token::Hash | Token::At => {
                    // `#$var` (index binding) or `@$var` (focus binding). A
                    // missing `$var` is S0214, as in jsonata-js.
                    let (op, symbol) = if self.current_token == Token::Hash {
                        (BinaryOp::IndexBind, "#")
                    } else {
                        (BinaryOp::FocusBind, "@")
                    };
                    self.advance()?;
                    let var_name = match &self.current_token {
                        Token::Variable(name) => name.clone(),
                        _ => {
                            return Err(ParserError::Coded {
                                code: "S0214",
                                message: format!("Expected a variable reference after {symbol}"),
                            });
                        }
                    };
                    self.advance()?; // skip variable

                    self.bump_parse_depth()?;
                    lhs = AstNode::Binary {
                        op,
                        lhs: Box::new(lhs),
                        rhs: Box::new(AstNode::Variable(var_name)),
                    };
                }
                Token::Caret => {
                    // Sort operator: ^(expr) or ^(<expr) or ^(>expr)
                    self.advance()?; // skip '^'
                    self.expect(Token::LeftParen)?;

                    let mut terms = Vec::new();

                    loop {
                        // Check for optional sort direction prefix
                        let ascending = match &self.current_token {
                            Token::LessThan => {
                                self.advance()?;
                                true
                            }
                            Token::GreaterThan => {
                                self.advance()?;
                                false
                            }
                            _ => true, // Default to ascending
                        };

                        // Parse the sort expression
                        let expr = self.parse_expression(0)?;
                        terms.push((expr, ascending));

                        // Check for more sort terms
                        if self.current_token != Token::Comma {
                            break;
                        }
                        self.advance()?; // skip comma
                    }

                    self.expect(Token::RightParen)?;

                    self.bump_parse_depth()?;
                    lhs = AstNode::Sort {
                        input: Box::new(lhs),
                        terms,
                    };
                }
                _ => {
                    // Binary operators
                    let op = match &self.current_token {
                        // Contextual keyword operators
                        Token::Identifier(name) if name == "and" => BinaryOp::And,
                        Token::Identifier(name) if name == "or" => BinaryOp::Or,
                        Token::Identifier(name) if name == "in" => BinaryOp::In,
                        // Regular operators
                        Token::Plus => BinaryOp::Add,
                        Token::Minus => BinaryOp::Subtract,
                        Token::Star => BinaryOp::Multiply,
                        Token::Slash => BinaryOp::Divide,
                        Token::Percent => BinaryOp::Modulo,
                        Token::Equal => BinaryOp::Equal,
                        Token::NotEqual => BinaryOp::NotEqual,
                        Token::LessThan => BinaryOp::LessThan,
                        Token::LessThanOrEqual => BinaryOp::LessThanOrEqual,
                        Token::GreaterThan => BinaryOp::GreaterThan,
                        Token::GreaterThanOrEqual => BinaryOp::GreaterThanOrEqual,
                        Token::And => BinaryOp::And,
                        Token::Or => BinaryOp::Or,
                        Token::In => BinaryOp::In,
                        Token::Ampersand => BinaryOp::Concatenate,
                        Token::DotDot => BinaryOp::Range,
                        Token::ColonEqual => BinaryOp::ColonEqual,
                        Token::QuestionQuestion => BinaryOp::Coalesce,
                        Token::QuestionColon => BinaryOp::Default,
                        Token::TildeArrow => BinaryOp::ChainPipe,
                        _ => {
                            return Err(ParserError::UnexpectedToken(format!(
                                "{:?}",
                                self.current_token
                            )))
                        }
                    };

                    // What follows a binary operator is an operand: a `/`
                    // there is a regex and a `<<` a template, even after
                    // `*` and `%` (`2 * /a/`).
                    self.lexer.after_binary_operator = true;
                    self.advance()?;
                    let rhs = self.parse_expression(right_bp)?;

                    self.bump_parse_depth()?;
                    lhs = AstNode::Binary {
                        op,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    };
                }
            }
        }

        Ok(lhs)
    }

    /// Parse the whole expression into the tree the evaluator runs: the
    /// raw parse (`parse_raw`) after ast_transform's post-parse pass.
    pub fn parse(&mut self) -> Result<AstNode, ParserError> {
        let raw_ast = self.parse_raw()?;
        crate::ast_transform::resolve_ancestry(raw_ast).map_err(ParserError::from)
    }

    /// Parse the whole expression into the raw tree, before ast_transform's
    /// post-parse pass, as jsonata-js's parser leaves it for `processAST`:
    /// the path operators are still `Binary` nodes (`Map`, `Filter`,
    /// `KeepArray`, `FocusBind`, `IndexBind`), `ObjectTransform` and
    /// `Sort`, which the evaluator can't run.
    pub(crate) fn parse_raw(&mut self) -> Result<AstNode, ParserError> {
        let ast = self.parse_expression(0)?;

        // A token left over is S0201 in jsonata-js -- its general "syntax
        // error at this token" -- and it beats every error of the
        // post-parse pass, which only runs on a complete parse.
        if self.current_token != Token::Eof {
            return Err(ParserError::InvalidSyntax(format!(
                "S0201: Syntax error: {:?}",
                self.current_token
            )));
        }
        if self.missing_operand {
            return Err(ParserError::UnexpectedEnd);
        }

        Ok(ast)
    }

    /// Analyze an expression for tail call optimization
    /// Returns (optimized_expr, is_thunk) where:
    /// - optimized_expr is the expression (unchanged)
    /// - is_thunk is true if the expression's tail position is a function call
    ///
    /// A tail position is where a function call's result is directly returned:
    /// - The body itself if it's a function call
    /// - Both branches of a conditional at tail position
    /// - The last expression of a block at tail position
    fn tail_call_optimize(expr: AstNode) -> (AstNode, bool) {
        let is_thunk = Self::is_tail_call(&expr);
        (expr, is_thunk)
    }

    /// Check if an expression is in tail call position
    /// Returns true if the expression is a function call (or contains function calls in all tail positions)
    fn is_tail_call(expr: &AstNode) -> bool {
        match expr {
            // Direct function calls are tail calls
            AstNode::Function { .. } => true,
            AstNode::Call { .. } => true,

            // Conditional: both branches must be tail calls (or at least one if only one branch)
            AstNode::Conditional {
                then_branch,
                else_branch,
                ..
            } => {
                let then_is_tail = Self::is_tail_call(then_branch);
                let else_is_tail = else_branch.as_ref().is_some_and(|e| Self::is_tail_call(e));
                // At least one branch should be a tail call for TCO to be useful
                then_is_tail || else_is_tail
            }

            // Block: last expression is tail position
            AstNode::Block(exprs) => exprs.last().is_some_and(Self::is_tail_call),

            // Variable binding with result: the result expression is tail position
            AstNode::Binary {
                op: BinaryOp::ColonEqual,
                rhs,
                ..
            } => {
                // The rhs (or next expression) could be tail position
                // But typically := is used for assignment within blocks
                // Check if rhs is a block (common pattern)
                Self::is_tail_call(rhs)
            }

            // Anything else is not a tail call
            _ => false,
        }
    }
}

/// Parse a JSONata expression string into an AST
///
/// This is the main entry point for parsing. Runs the post-parse
/// ast_transform pass (ancestor-slot resolution, @/#/% unification)
/// unconditionally, matching jsonata-js's processAST always running
/// immediately after the raw Pratt parse.
pub fn parse(expression: &str) -> Result<AstNode, ParserError> {
    Parser::new(expression.to_string())?.parse()
}

/// A token with the span of source text it was read from, in `char`
/// offsets (not bytes), end exclusive.
#[derive(Debug, Clone, PartialEq)]
pub struct SpannedToken {
    /// The token, as the parser read it.
    pub token: Token,
    /// The offset of its first `char` in the expression.
    pub start: usize,
    /// The offset just past its last `char`.
    pub end: usize,
}

/// What [`trace`] found in an expression.
#[derive(Debug)]
pub struct ParseTrace {
    /// The tokens of the whole expression, in order, as the parser read
    /// them (so context-dependent tokens such as `/` -- divide or regex --
    /// are classified the way the parser classified them). After a syntax
    /// error, lexing continues on its own to the end, or to the first
    /// token that cannot be lexed, so a highlighter can still colour what
    /// follows. The final `Eof` is not included.
    pub tokens: Vec<SpannedToken>,
    /// The raw tree, before the post-parse pass -- the shape jsonata-js's
    /// parser gives its `processAST` step, which follows the source text
    /// more closely than the evaluated tree -- or the syntax error.
    pub raw_ast: Result<AstNode, ParserError>,
    /// For a syntax error, the span of the token the parser stopped at
    /// (an empty span at the end for an unexpected end of input).
    pub error_span: Option<(usize, usize)>,
}

/// The span of the token the lexer failed on: from where it starts to where
/// lexing stopped, and at least one character when there is one.
fn lexer_error_span(lexer: &Lexer) -> (usize, usize) {
    let start = lexer.token_start;
    let end = lexer.position.max(start + 1).min(lexer.input.len());
    (start, end.max(start))
}

/// Parse `expression` for tooling (syntax highlighting, explaining an
/// expression) rather than evaluation: returns its tokens with their source
/// spans and its raw syntax tree. Not used on the evaluation path.
pub fn trace(expression: &str) -> ParseTrace {
    let mut lexer = Lexer::new(expression.to_string());
    let mut tokens = Vec::new();
    let first = match lexer.next_token() {
        Ok(token) => token,
        Err(e) => {
            return ParseTrace {
                tokens,
                raw_ast: Err(e),
                error_span: Some(lexer_error_span(&lexer)),
            };
        }
    };
    tokens.push(SpannedToken {
        token: first.clone(),
        start: lexer.token_start,
        end: lexer.position,
    });
    let mut parser = Parser {
        lexer,
        current_token: first,
        depth: 0,
        missing_operand: false,
        trace: Some(tokens),
    };
    let mut raw_ast = parser.parse_raw();
    let mut tokens = parser.trace.take().unwrap_or_default();
    // Some syntax errors (S0209, S0210, S0213, S0215-S0217) come from the
    // post-parse pass that `parse` runs; run it too, so a tool reports every
    // error `parse` would. It has no position to give, so the whole
    // expression is the error's span.
    let mut whole_expression_error = false;
    if let Ok(ast) = &raw_ast {
        if let Err(e) = crate::ast_transform::resolve_ancestry(ast.clone()) {
            raw_ast = Err(ParserError::from(e));
            whole_expression_error = true;
        }
    }
    let error_span = match &raw_ast {
        Ok(_) => None,
        Err(_) if whole_expression_error => Some((0, parser.lexer.input.len())),
        Err(_) => {
            // A parser error stops at the token last read, which is the
            // trace's last entry; a lexer error stops inside a token that
            // was never pushed, which starts at `token_start`.
            let lexer = &parser.lexer;
            let span = match tokens.last() {
                Some(t) if t.start == lexer.token_start => (t.start, t.end),
                _ => lexer_error_span(lexer),
            };
            // Colour the rest of the text as far as it lexes.
            while let Ok(token) = parser.lexer.next_token() {
                if token == Token::Eof {
                    break;
                }
                tokens.push(SpannedToken {
                    token,
                    start: parser.lexer.token_start,
                    end: parser.lexer.position,
                });
            }
            Some(span)
        }
    };
    tokens.retain(|t| t.token != Token::Eof);
    ParseTrace {
        tokens,
        raw_ast,
        error_span,
    }
}

impl From<crate::ast_transform::AstTransformError> for ParserError {
    fn from(error: crate::ast_transform::AstTransformError) -> Self {
        match error {
            crate::ast_transform::AstTransformError::Coded { code, message } => {
                ParserError::Coded { code, message }
            }
            crate::ast_transform::AstTransformError::Syntax(message) => {
                ParserError::InvalidSyntax(message)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::Stage;

    // Lexer tests
    #[test]
    fn test_lexer_numbers() {
        let mut lexer = Lexer::new("42 3.14 -10 2.5e10 1E-5".to_string());

        assert_eq!(lexer.next_token().unwrap(), Token::Number(42.0));
        assert_eq!(lexer.next_token().unwrap(), Token::Number(3.14));
        // Negation is handled as a unary operator, not part of the number literal
        assert_eq!(lexer.next_token().unwrap(), Token::Minus);
        assert_eq!(lexer.next_token().unwrap(), Token::Number(10.0));
        assert_eq!(lexer.next_token().unwrap(), Token::Number(2.5e10));
        assert_eq!(lexer.next_token().unwrap(), Token::Number(1e-5));
        assert_eq!(lexer.next_token().unwrap(), Token::Eof);
    }

    #[test]
    fn test_lexer_strings() {
        let mut lexer = Lexer::new(r#""hello" 'world' "with\nnewline""#.to_string());

        assert_eq!(
            lexer.next_token().unwrap(),
            Token::String("hello".to_string())
        );
        assert_eq!(
            lexer.next_token().unwrap(),
            Token::String("world".to_string())
        );
        assert_eq!(
            lexer.next_token().unwrap(),
            Token::String("with\nnewline".to_string())
        );
        assert_eq!(lexer.next_token().unwrap(), Token::Eof);
    }

    #[test]
    fn test_lexer_string_escapes() {
        let mut lexer = Lexer::new(r#""a\"b\\c\/d""#.to_string());
        assert_eq!(
            lexer.next_token().unwrap(),
            Token::String("a\"b\\c/d".to_string())
        );
    }

    #[test]
    fn test_lexer_keywords() {
        let mut lexer = Lexer::new("true false null and or in".to_string());

        assert_eq!(lexer.next_token().unwrap(), Token::True);
        assert_eq!(lexer.next_token().unwrap(), Token::False);
        assert_eq!(lexer.next_token().unwrap(), Token::Null);
        // "and", "or", "in" are now contextual keywords - lexer emits them as identifiers
        assert_eq!(
            lexer.next_token().unwrap(),
            Token::Identifier("and".to_string())
        );
        assert_eq!(
            lexer.next_token().unwrap(),
            Token::Identifier("or".to_string())
        );
        assert_eq!(
            lexer.next_token().unwrap(),
            Token::Identifier("in".to_string())
        );
        assert_eq!(lexer.next_token().unwrap(), Token::Eof);
    }

    #[test]
    fn test_lexer_identifiers() {
        let mut lexer = Lexer::new("foo bar_baz test123".to_string());

        assert_eq!(
            lexer.next_token().unwrap(),
            Token::Identifier("foo".to_string())
        );
        assert_eq!(
            lexer.next_token().unwrap(),
            Token::Identifier("bar_baz".to_string())
        );
        assert_eq!(
            lexer.next_token().unwrap(),
            Token::Identifier("test123".to_string())
        );
        assert_eq!(lexer.next_token().unwrap(), Token::Eof);
    }

    #[test]
    fn test_lexer_variables() {
        let mut lexer = Lexer::new("$var $foo_bar".to_string());

        assert_eq!(
            lexer.next_token().unwrap(),
            Token::Variable("var".to_string())
        );
        assert_eq!(
            lexer.next_token().unwrap(),
            Token::Variable("foo_bar".to_string())
        );
        assert_eq!(lexer.next_token().unwrap(), Token::Eof);
    }

    #[test]
    fn test_lexer_operators() {
        // Test non-slash operators first
        let mut lexer = Lexer::new("+ - * % = != < <= > >= & . .. := ".to_string());

        assert_eq!(lexer.next_token().unwrap(), Token::Plus);
        assert_eq!(lexer.next_token().unwrap(), Token::Minus);
        assert_eq!(lexer.next_token().unwrap(), Token::Star);
        assert_eq!(lexer.next_token().unwrap(), Token::Percent);
        assert_eq!(lexer.next_token().unwrap(), Token::Equal);
        assert_eq!(lexer.next_token().unwrap(), Token::NotEqual);
        assert_eq!(lexer.next_token().unwrap(), Token::LessThan);
        assert_eq!(lexer.next_token().unwrap(), Token::LessThanOrEqual);
        assert_eq!(lexer.next_token().unwrap(), Token::GreaterThan);
        assert_eq!(lexer.next_token().unwrap(), Token::GreaterThanOrEqual);
        assert_eq!(lexer.next_token().unwrap(), Token::Ampersand);
        assert_eq!(lexer.next_token().unwrap(), Token::Dot);
        assert_eq!(lexer.next_token().unwrap(), Token::DotDot);
        assert_eq!(lexer.next_token().unwrap(), Token::ColonEqual);
        assert_eq!(lexer.next_token().unwrap(), Token::Eof);

        // Slash is context-dependent: after a value token it's division, otherwise regex.
        // Test slash after a number (value context) to get Token::Slash.
        let mut lexer2 = Lexer::new("42 / 2".to_string());
        assert_eq!(lexer2.next_token().unwrap(), Token::Number(42.0));
        assert_eq!(lexer2.next_token().unwrap(), Token::Slash);
        assert_eq!(lexer2.next_token().unwrap(), Token::Number(2.0));
        assert_eq!(lexer2.next_token().unwrap(), Token::Eof);
    }

    #[test]
    fn test_lexer_delimiters() {
        let mut lexer = Lexer::new("()[]{},:;?".to_string());

        assert_eq!(lexer.next_token().unwrap(), Token::LeftParen);
        assert_eq!(lexer.next_token().unwrap(), Token::RightParen);
        assert_eq!(lexer.next_token().unwrap(), Token::LeftBracket);
        assert_eq!(lexer.next_token().unwrap(), Token::RightBracket);
        assert_eq!(lexer.next_token().unwrap(), Token::LeftBrace);
        assert_eq!(lexer.next_token().unwrap(), Token::RightBrace);
        assert_eq!(lexer.next_token().unwrap(), Token::Comma);
        assert_eq!(lexer.next_token().unwrap(), Token::Colon);
        assert_eq!(lexer.next_token().unwrap(), Token::Semicolon);
        assert_eq!(lexer.next_token().unwrap(), Token::Question);
        assert_eq!(lexer.next_token().unwrap(), Token::Eof);
    }

    #[test]
    fn test_empty_brackets() {
        let ast = parse("foo[]").unwrap();

        // `[]` is the keep-array stage on the step it follows, as in jsonata-js.
        if let AstNode::Path { steps } = ast {
            assert_eq!(steps.len(), 1);
            assert!(matches!(steps[0].node, AstNode::Name(ref s) if s == "foo"));
            assert_eq!(steps[0].stages, vec![Stage::KeepArray]);
        } else {
            panic!("Expected Path, got {:?}", ast);
        }
    }

    /// `[]` and `[true]` are different operators and must not share a node.
    ///
    /// They did until `Stage::KeepArray` split them, which made one of the
    /// two wrong for every input: `foo[]` keeps the array while `foo[true]`
    /// filters and then unwraps a lone result.
    #[test]
    fn test_empty_brackets_differ_from_literal_true_predicate() {
        let ast = parse("foo[true]").unwrap();

        if let AstNode::Path { steps } = ast {
            assert_eq!(steps.len(), 1);
            match steps[0].stages.as_slice() {
                [Stage::Filter(pred)] => assert!(matches!(**pred, AstNode::Boolean(true))),
                other => panic!("Expected a filter stage, got {:?}", other),
            }
        } else {
            panic!("Expected Path, got {:?}", ast);
        }
    }

    /// A postfix predicate filters the step it follows, per input item, as a
    /// stage: `a.b[0]` and `a[0]` alike. On a non-path expression it becomes
    /// the one step of a new path and filters the whole value.
    #[test]
    fn test_postfix_predicate_is_a_stage_of_the_last_step() {
        let ast = parse("a.b[0]").unwrap();
        let AstNode::Path { steps } = ast else {
            panic!("Expected Path")
        };
        assert_eq!(steps.len(), 2);
        assert!(matches!(steps[1].stages.as_slice(), [Stage::Filter(_)]));

        let ast = parse("$x[0][]").unwrap();
        let AstNode::Path { steps } = ast else {
            panic!("Expected Path")
        };
        assert_eq!(steps.len(), 1);
        assert!(matches!(steps[0].node, AstNode::Variable(ref v) if v == "x"));
        assert!(matches!(
            steps[0].stages.as_slice(),
            [Stage::Filter(_), Stage::KeepArray]
        ));
    }

    #[test]
    fn test_lexer_comments() {
        let mut lexer = Lexer::new("foo /* comment */ bar".to_string());

        assert_eq!(
            lexer.next_token().unwrap(),
            Token::Identifier("foo".to_string())
        );
        assert_eq!(
            lexer.next_token().unwrap(),
            Token::Identifier("bar".to_string())
        );
        assert_eq!(lexer.next_token().unwrap(), Token::Eof);
    }

    #[test]
    fn unclosed_comment_reports_s0106() {
        // display_message() is what the bindings, CLI and C API report, and
        // the C API reads the code only from the start of the message.
        let err = parse("1 /* missing terminator").unwrap_err();
        assert_eq!(err.display_message(), "S0106: Comment has no closing tag");
    }

    #[test]
    fn test_lexer_backtick_names() {
        let mut lexer = Lexer::new("`field name` `with-dash`".to_string());

        assert_eq!(
            lexer.next_token().unwrap(),
            Token::Identifier("field name".to_string())
        );
        assert_eq!(
            lexer.next_token().unwrap(),
            Token::Identifier("with-dash".to_string())
        );
        assert_eq!(lexer.next_token().unwrap(), Token::Eof);
    }

    fn lex_all(input: &str) -> Vec<Token> {
        let mut lexer = Lexer::new(input.to_string());
        let mut tokens = Vec::new();
        loop {
            let token = lexer.next_token().unwrap();
            if token == Token::Eof {
                return tokens;
            }
            tokens.push(token);
        }
    }

    #[test]
    fn test_lexer_template_strings() {
        use Token::*;
        let text = |s: &str| TemplateText(s.to_string());
        let name = |s: &str| Identifier(s.to_string());
        assert_eq!(
            lex_all("«a {b} c»"),
            vec![
                TemplateStart("«".to_string()),
                text("a "),
                LeftBrace,
                name("b"),
                RightBrace,
                text(" c"),
                TemplateEnd
            ]
        );
        // Braces inside the embedded expression are counted; whitespace in
        // the text is kept.
        assert_eq!(
            lex_all("« { {} } »"),
            vec![
                TemplateStart("«".to_string()),
                text(" "),
                LeftBrace,
                LeftBrace,
                RightBrace,
                RightBrace,
                text(" "),
                TemplateEnd
            ]
        );
        // A `<<` template ends at the first `>>`; the other form's
        // delimiters are text.
        assert_eq!(
            lex_all("<<a»>>>"),
            vec![
                TemplateStart("<<".to_string()),
                text("a»"),
                TemplateEnd,
                GreaterThan
            ]
        );
        // `<<` opens a template only where an operand starts.
        assert_eq!(
            lex_all("\"a\"<<<b>>"),
            vec![
                String("a".to_string()),
                LessThan,
                TemplateStart("<<".to_string()),
                text("b"),
                TemplateEnd
            ]
        );
        // Escapes in the text, and an unterminated template is Eof.
        assert_eq!(
            lex_all("«\\{\\}\\«\\u00e9"),
            vec![TemplateStart("«".to_string()), text("{}«é")]
        );
    }

    #[test]
    fn test_lexer_template_errors() {
        let error = |input: &str| {
            let mut lexer = Lexer::new(input.to_string());
            loop {
                match lexer.next_token() {
                    Ok(Token::Eof) => panic!("no error for {input}"),
                    Ok(_) => continue,
                    Err(e) => return e.to_string(),
                }
            }
        };
        assert!(error("«a}b»").starts_with("S0108"));
        assert!(error("«a\\qb»").starts_with("S0103"));
        assert!(error("«a\\").starts_with("S0103"));
        assert!(error("«\\u12»").starts_with("S0104"));
        assert!(error("\"a\\").starts_with("S0103"));
    }

    #[test]
    fn test_lexer_names_end_at_whitespace_or_operators() {
        assert_eq!(
            lex_all("a€ bar»+c"),
            vec![
                Token::Identifier("a€".to_string()),
                Token::Identifier("bar»".to_string()),
                Token::Plus,
                Token::Identifier("c".to_string())
            ]
        );
        assert_eq!(lex_all("$x»"), vec![Token::Variable("x»".to_string())]);
    }

    #[test]
    fn test_parse_template() {
        assert_eq!(
            parse("«a{}{b}»").unwrap(),
            AstNode::Template(vec![
                AstNode::String("a".to_string()),
                AstNode::Path {
                    steps: vec![PathStep::new(AstNode::Name("b".to_string()))]
                },
            ])
        );
        let unterminated = parse("«a {b}").unwrap_err().to_string();
        assert_eq!(
            unterminated,
            "S0107: Template string must be terminated with »"
        );
    }

    // Parser tests
    #[test]
    fn test_parse_number() {
        let ast = parse("42").unwrap();
        assert_eq!(ast, AstNode::Number(42.0));
    }

    #[test]
    fn test_parse_string() {
        let ast = parse(r#""hello""#).unwrap();
        assert_eq!(ast, AstNode::String("hello".to_string()));
    }

    #[test]
    fn test_parse_boolean() {
        let ast = parse("true").unwrap();
        assert_eq!(ast, AstNode::Boolean(true));

        let ast = parse("false").unwrap();
        assert_eq!(ast, AstNode::Boolean(false));
    }

    #[test]
    fn test_parse_null() {
        let ast = parse("null").unwrap();
        assert_eq!(ast, AstNode::Null);
    }

    #[test]
    fn test_parse_variable() {
        let ast = parse("$var").unwrap();
        assert_eq!(ast, AstNode::Variable("var".to_string()));
    }

    #[test]
    fn test_parse_identifier() {
        let ast = parse("foo").unwrap();
        assert_eq!(
            ast,
            AstNode::Path {
                steps: vec![PathStep::new(AstNode::Name("foo".to_string()))]
            }
        );
    }

    #[test]
    fn test_parse_addition() {
        let ast = parse("1 + 2").unwrap();
        match ast {
            AstNode::Binary { op, lhs, rhs } => {
                assert_eq!(op, BinaryOp::Add);
                assert_eq!(*lhs, AstNode::Number(1.0));
                assert_eq!(*rhs, AstNode::Number(2.0));
            }
            _ => panic!("Expected Binary node"),
        }
    }

    #[test]
    fn test_parse_precedence() {
        // 1 + 2 * 3 should parse as 1 + (2 * 3)
        let ast = parse("1 + 2 * 3").unwrap();
        match ast {
            AstNode::Binary {
                op: BinaryOp::Add,
                lhs,
                rhs,
            } => {
                assert_eq!(*lhs, AstNode::Number(1.0));
                match *rhs {
                    AstNode::Binary {
                        op: BinaryOp::Multiply,
                        lhs,
                        rhs,
                    } => {
                        assert_eq!(*lhs, AstNode::Number(2.0));
                        assert_eq!(*rhs, AstNode::Number(3.0));
                    }
                    _ => panic!("Expected Binary node for multiplication"),
                }
            }
            _ => panic!("Expected Binary node for addition"),
        }
    }

    #[test]
    fn test_parse_parentheses() {
        // (1 + 2) * 3 should parse as Block([1 + 2]) * 3
        // Parenthesized expressions always create a Block in JSONata
        let ast = parse("(1 + 2) * 3").unwrap();
        match ast {
            AstNode::Binary {
                op: BinaryOp::Multiply,
                lhs,
                rhs,
            } => {
                match *lhs {
                    AstNode::Block(ref exprs) => {
                        assert_eq!(exprs.len(), 1);
                        match &exprs[0] {
                            AstNode::Binary {
                                op: BinaryOp::Add,
                                lhs,
                                rhs,
                            } => {
                                assert_eq!(**lhs, AstNode::Number(1.0));
                                assert_eq!(**rhs, AstNode::Number(2.0));
                            }
                            _ => panic!("Expected Binary node for addition inside block"),
                        }
                    }
                    _ => panic!(
                        "Expected Block node for parenthesized expression, got {:?}",
                        lhs
                    ),
                }
                assert_eq!(*rhs, AstNode::Number(3.0));
            }
            _ => panic!("Expected Binary node for multiplication"),
        }
    }

    #[test]
    fn test_parse_array() {
        let ast = parse("[1, 2, 3]").unwrap();
        match ast {
            AstNode::Array(elements) => {
                assert_eq!(elements.len(), 3);
                assert_eq!(elements[0], AstNode::Number(1.0));
                assert_eq!(elements[1], AstNode::Number(2.0));
                assert_eq!(elements[2], AstNode::Number(3.0));
            }
            _ => panic!("Expected Array node"),
        }
    }

    #[test]
    fn test_parse_object() {
        let ast = parse(r#"{"a": 1, "b": 2}"#).unwrap();
        match ast {
            AstNode::Object(pairs) => {
                assert_eq!(pairs.len(), 2);
                assert_eq!(pairs[0].0, AstNode::String("a".to_string()));
                assert_eq!(pairs[0].1, AstNode::Number(1.0));
                assert_eq!(pairs[1].0, AstNode::String("b".to_string()));
                assert_eq!(pairs[1].1, AstNode::Number(2.0));
            }
            _ => panic!("Expected Object node"),
        }
    }

    #[test]
    fn test_parse_path() {
        let ast = parse("foo.bar").unwrap();
        match ast {
            AstNode::Path { steps } => {
                assert_eq!(steps.len(), 2);
                assert_eq!(steps[0].node, AstNode::Name("foo".to_string()));
                assert_eq!(steps[1].node, AstNode::Name("bar".to_string()));
            }
            _ => panic!("Expected Path node"),
        }
    }

    #[test]
    fn test_parse_function_call() {
        let ast = parse("sum(1, 2, 3)").unwrap();
        match ast {
            AstNode::Function {
                name,
                args,
                is_builtin,
            } => {
                assert_eq!(name, "sum");
                assert_eq!(args.len(), 3);
                assert_eq!(args[0], AstNode::Number(1.0));
                assert_eq!(args[1], AstNode::Number(2.0));
                assert_eq!(args[2], AstNode::Number(3.0));
                assert!(!is_builtin); // Bare function call (no $ prefix)
            }
            _ => panic!("Expected Function node"),
        }
    }

    #[test]
    fn test_parse_conditional() {
        let ast = parse("x > 0 ? 1 : -1").unwrap();
        match ast {
            AstNode::Conditional {
                condition,
                then_branch,
                else_branch,
            } => {
                assert!(matches!(*condition, AstNode::Binary { .. }));
                assert_eq!(*then_branch, AstNode::Number(1.0));
                // Negative numbers are parsed as Unary { Negate, Number(1.0) }
                assert_eq!(
                    else_branch,
                    Some(Box::new(AstNode::Unary {
                        op: UnaryOp::Negate,
                        operand: Box::new(AstNode::Number(1.0)),
                    }))
                );
            }
            _ => panic!("Expected Conditional node"),
        }
    }

    #[test]
    fn test_parse_comparison() {
        let ast = parse("x < 10").unwrap();
        match ast {
            AstNode::Binary { op, .. } => {
                assert_eq!(op, BinaryOp::LessThan);
            }
            _ => panic!("Expected Binary node"),
        }
    }

    #[test]
    fn test_parse_logical_and() {
        let ast = parse("true and false").unwrap();
        match ast {
            AstNode::Binary { op, lhs, rhs } => {
                assert_eq!(op, BinaryOp::And);
                assert_eq!(*lhs, AstNode::Boolean(true));
                assert_eq!(*rhs, AstNode::Boolean(false));
            }
            _ => panic!("Expected Binary node"),
        }
    }

    #[test]
    fn test_parse_string_concatenation() {
        let ast = parse(r#""hello" & " " & "world""#).unwrap();
        match ast {
            AstNode::Binary { op, .. } => {
                assert_eq!(op, BinaryOp::Concatenate);
            }
            _ => panic!("Expected Binary node"),
        }
    }

    #[test]
    fn test_parse_unary_minus() {
        // Negative numbers are parsed as Unary { Negate, Number(5.0) }
        let ast = parse("-5").unwrap();
        assert_eq!(
            ast,
            AstNode::Unary {
                op: UnaryOp::Negate,
                operand: Box::new(AstNode::Number(5.0)),
            }
        );
    }

    #[test]
    fn test_parse_block() {
        let ast = parse("(1; 2; 3)").unwrap();
        match ast {
            AstNode::Block(expressions) => {
                assert_eq!(expressions.len(), 3);
                assert_eq!(expressions[0], AstNode::Number(1.0));
                assert_eq!(expressions[1], AstNode::Number(2.0));
                assert_eq!(expressions[2], AstNode::Number(3.0));
            }
            _ => panic!("Expected Block node"),
        }
    }

    #[test]
    fn test_parse_complex_expression() {
        // Test a more complex expression
        let ast = parse("(a + b) * c.d").unwrap();
        assert!(matches!(ast, AstNode::Binary { .. }));
    }

    #[test]
    fn test_parse_dollar_function_call() {
        // Test $uppercase function
        let ast = parse(r#"$uppercase("hello")"#).unwrap();
        match ast {
            AstNode::Function {
                name,
                args,
                is_builtin,
            } => {
                assert_eq!(name, "uppercase");
                assert_eq!(args.len(), 1);
                assert_eq!(args[0], AstNode::String("hello".to_string()));
                assert!(is_builtin); // $ prefix means builtin
            }
            _ => panic!("Expected Function node"),
        }

        // Test $sum function
        let ast = parse("$sum([1, 2, 3])").unwrap();
        match ast {
            AstNode::Function {
                name,
                args,
                is_builtin,
            } => {
                assert_eq!(name, "sum");
                assert_eq!(args.len(), 1);
                assert!(is_builtin); // $ prefix means builtin
            }
            _ => panic!("Expected Function node"),
        }
    }

    #[test]
    fn test_parse_nested_dollar_functions() {
        // Test nested $function calls
        let ast = parse(r#"$length($lowercase("HELLO"))"#).unwrap();
        match ast {
            AstNode::Function {
                name,
                args,
                is_builtin,
            } => {
                assert_eq!(name, "length");
                assert_eq!(args.len(), 1);
                assert!(is_builtin);
                // Check nested function
                match &args[0] {
                    AstNode::Function {
                        name: inner_name,
                        is_builtin: inner_builtin,
                        ..
                    } => {
                        assert_eq!(inner_name, "lowercase");
                        assert!(inner_builtin);
                    }
                    _ => panic!("Expected nested Function node"),
                }
            }
            _ => panic!("Expected Function node"),
        }
    }

    #[test]
    fn test_signature_with_repeat_modifier_parses() {
        // A lambda literal with a '+' (one-or-more) signature modifier must parse
        // without error. This was rejected before jsonata-js 2.2.1 compatibility work
        // ("Unexpected token in signature: Plus").
        let result = parse("λ($arg1, $arg2)<n+n:o>{{\"a\": $arg1, \"b\": $arg2}}(1, 2, 3)");
        assert!(
            result.is_ok(),
            "expected parse to succeed, got {:?}",
            result
        );
    }

    #[test]
    fn test_parent_operator_parses_as_prefix() {
        // Tests the RAW grammar rule (bare `%` in primary position) in
        // isolation from ast_transform's ancestor resolution, with
        // `parse_raw`: `%.OrderID` alone has no preceding step for `%` to
        // resolve against (that's covered by ast_transform's own S0217
        // tests).
        let mut parser = Parser::new("%.OrderID".to_string()).unwrap();
        let ast = parser.parse_raw().unwrap();
        // The raw parse is a `.` of the parent and the name, as in
        // jsonata-js; ast_transform makes it a path.
        match ast {
            AstNode::Binary {
                op: BinaryOp::Map,
                lhs,
                rhs,
            } => {
                assert!(matches!(*lhs, AstNode::Parent(_)));
                assert!(matches!(*rhs, AstNode::Path { ref steps }
                    if matches!(steps[0].node, AstNode::Name(ref n) if n == "OrderID")));
            }
            other => panic!("expected a `.`, got {:?}", other),
        }
    }

    #[test]
    fn test_percent_still_parses_as_modulo_infix() {
        // Regression: % must still work as binary modulo when NOT in prefix position
        let ast = parse("10 % 3").unwrap();
        assert!(matches!(
            ast,
            AstNode::Binary {
                op: BinaryOp::Modulo,
                ..
            }
        ));
    }

    #[test]
    fn test_focus_bind_parses_as_binary_marker() {
        // Tests the RAW grammar rule in isolation from ast_transform (which
        // `parse()` runs, and which rewrites this into a Path with a
        // `focus` flag instead -- see
        // ast_transform.rs's own real-parser-based tests for that).
        let mut parser = Parser::new("Order@$o".to_string()).unwrap();
        let ast = parser.parse_raw().unwrap();
        match ast {
            AstNode::Binary {
                op: BinaryOp::FocusBind,
                lhs,
                rhs,
            } => {
                // Order is parsed as a Path with a Name step
                if let AstNode::Path { steps } = *lhs {
                    assert_eq!(steps.len(), 1);
                    assert!(matches!(steps[0].node, AstNode::Name(ref n) if n == "Order"));
                } else {
                    panic!("expected lhs to be Path, got {:?}", lhs);
                }
                assert!(matches!(*rhs, AstNode::Variable(ref n) if n == "o"));
            }
            other => panic!("expected Binary{{FocusBind}}, got {:?}", other),
        }
    }

    #[test]
    fn test_index_bind_parses_as_binary_marker() {
        // #$var now reuses the same generic Binary marker shape as @$var
        // (Task 4 retires the dedicated AstNode::IndexBind struct variant).
        let mut parser = Parser::new("arr#$i".to_string()).unwrap();
        let ast = parser.parse_raw().unwrap();
        match ast {
            AstNode::Binary {
                op: BinaryOp::IndexBind,
                lhs,
                rhs,
            } => {
                if let AstNode::Path { steps } = *lhs {
                    assert_eq!(steps.len(), 1);
                    assert!(matches!(steps[0].node, AstNode::Name(ref n) if n == "arr"));
                } else {
                    panic!("expected lhs to be Path, got {:?}", lhs);
                }
                assert!(matches!(*rhs, AstNode::Variable(ref n) if n == "i"));
            }
            other => panic!("expected Binary{{IndexBind}}, got {:?}", other),
        }
    }

    #[test]
    fn test_focus_bind_requires_variable_rhs() {
        // S0214: @'s RHS must be a bare variable reference
        let err = parse("Order@foo").unwrap_err();
        assert!(err.to_string().starts_with("S0214"));
    }

    /// jsonata-js has no `function` keyword: its tokenizer emits `function`
    /// and `λ` as ordinary names, and parser.js only reads a call as a lambda
    /// when the *callee* name is one of those two. So `function` anywhere else
    /// is a path step, which is why `unknown(function)` reaches evaluation and
    /// fails as T1006 rather than as a malformed lambda.
    #[test]
    fn bare_function_keyword_is_a_name() {
        let ast = parse("unknown(function)").unwrap();
        match ast {
            AstNode::Function { name, args, .. } => {
                assert_eq!(name, "unknown");
                assert_eq!(args.len(), 1);
                match &args[0] {
                    AstNode::Path { steps } => {
                        assert_eq!(steps.len(), 1);
                        assert_eq!(steps[0].node, AstNode::Name("function".to_string()));
                    }
                    other => panic!("expected the argument to be a Path, got {other:?}"),
                }
            }
            other => panic!("expected a Function node, got {other:?}"),
        }
    }

    #[test]
    fn bare_lambda_symbol_keeps_its_own_lexeme() {
        // `λ` is a name character upstream, so a bare `λ` looks up the field
        // "λ" -- not the field "function".
        let ast = parse("λ").unwrap();
        match ast {
            AstNode::Path { steps } => {
                assert_eq!(steps.len(), 1);
                assert_eq!(steps[0].node, AstNode::Name("λ".to_string()));
            }
            other => panic!("expected a Path node, got {other:?}"),
        }
    }

    #[test]
    fn function_keyword_before_a_paren_is_still_a_lambda() {
        assert!(matches!(
            parse("function($x){$x}").unwrap(),
            AstNode::Lambda { .. }
        ));
        assert!(matches!(
            parse("λ($x){$x}").unwrap(),
            AstNode::Lambda { .. }
        ));
    }

    /// Upstream validates a lambda's signature *before* looking for the body's
    /// `{`, so S0402 wins over the S0202 that the stray trailing `>` would
    /// otherwise produce. (The `>>` is not a typo -- it is what the reference
    /// suite's case034 carries, and upstream reports S0402 for it too.)
    #[test]
    fn choice_group_with_parameterized_type_is_s0402_at_parse_time() {
        for expr in ["λ($arr)<(sa<n>)>>{$arr}", "λ($arr)<(sa<n>)>{$arr}"] {
            let err = parse(expr).unwrap_err();
            assert!(
                err.to_string().contains("S0402"),
                "{expr}: expected S0402, got {err}"
            );
        }
    }

    #[test]
    fn type_parameter_on_a_non_container_is_s0401_at_parse_time() {
        let err = parse("λ($arg)<n<n>>{$arg}").unwrap_err();
        assert!(err.to_string().contains("S0401"), "got {err}");
    }

    /// A `/` can only follow `function`/`λ` when they are a bare name (a
    /// lambda's next token is always `(`), and a name is a value -- so the `/`
    /// divides rather than opening a regex literal, exactly as upstream reads
    /// `function / 2` as 21.
    #[test]
    fn a_slash_after_a_bare_function_name_divides() {
        for expr in ["function / 2", "λ / 2"] {
            assert!(
                matches!(
                    parse(expr).unwrap(),
                    AstNode::Binary {
                        op: BinaryOp::Divide,
                        ..
                    }
                ),
                "{expr} should divide, not open a regex literal"
            );
        }
    }

    /// signature.js's parseSignature switch has no default case -- a character
    /// it does not recognise is skipped silently. We are stricter, so only the
    /// two codes upstream raises at parse time may be escalated there; every
    /// other complaint has to keep surfacing at call time as it does today.
    #[test]
    fn an_unrecognised_signature_character_does_not_fail_at_parse_time() {
        assert!(matches!(
            parse("function($x)<z>{$x}").unwrap(),
            AstNode::Lambda { .. }
        ));
    }

    fn traced(src: &str) -> (Vec<String>, ParseTrace) {
        let t = trace(src);
        let chars: Vec<char> = src.chars().collect();
        let texts = t
            .tokens
            .iter()
            .map(|tok| chars[tok.start..tok.end].iter().collect())
            .collect();
        (texts, t)
    }

    #[test]
    fn trace_spans_cover_each_token_text() {
        let (texts, t) = traced(r#"$sum(orders[price > 1].qty) /* note */ & "é€""#);
        assert_eq!(
            texts,
            [
                "$sum",
                "(",
                "orders",
                "[",
                "price",
                ">",
                "1",
                "]",
                ".",
                "qty",
                ")",
                "&",
                r#""é€""#
            ]
        );
        assert!(t.raw_ast.is_ok());
        assert_eq!(t.error_span, None);
    }

    #[test]
    fn trace_classifies_slash_like_the_parser() {
        let (_, t) = traced("a / 2");
        assert!(matches!(t.tokens[1].token, Token::Slash));
        let (texts, t) = traced("$match(s, /a+b/i)");
        assert_eq!(texts[4], "/a+b/i");
        assert!(matches!(t.tokens[4].token, Token::Regex { .. }));
    }

    #[test]
    fn trace_reports_error_span_and_keeps_lexing() {
        let (texts, t) = traced("a ] b + 1");
        assert!(t.raw_ast.is_err());
        assert_eq!(t.error_span, Some((2, 3)));
        assert_eq!(texts, ["a", "]", "b", "+", "1"]);

        let t = trace("a +");
        assert!(t.raw_ast.is_err());
        assert_eq!(t.error_span, Some((3, 3)));

        // A lexer error on the first token marks that token only.
        let t = trace("\"open + b");
        assert!(t.raw_ast.is_err());
        assert!(matches!(t.error_span, Some((0, end)) if end >= 1));

        // Errors from the post-parse pass are reported too, as `parse` does.
        let t = trace("%");
        assert!(parse("%").is_err());
        assert!(t.raw_ast.is_err());
        assert_eq!(t.error_span, Some((0, 1)));

        let (texts, t) = traced(r#"a & "open"#);
        assert!(t.raw_ast.is_err());
        assert_eq!(texts, ["a", "&"]);
        assert_eq!(t.error_span.map(|(s, _)| s), Some(4));
    }

    #[test]
    fn trace_template_tokens() {
        let (texts, t) = traced("<<a {b} c>>");
        assert!(t.raw_ast.is_ok(), "{:?}", t.raw_ast);
        assert_eq!(texts.first().map(String::as_str), Some("<<"));
        assert_eq!(texts.last().map(String::as_str), Some(">>"));
    }
}
