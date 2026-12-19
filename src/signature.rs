// Function signature validation and type checking
// Mirrors signature.js from the reference implementation

use crate::value::JValue;
use thiserror::Error;

/// Signature validation errors
#[derive(Error, Debug)]
pub enum SignatureError {
    #[error("Invalid signature: {0}")]
    InvalidSignature(String),

    /// jsonata-js has no distinct arity error: too few or too many arguments
    /// both fail the signature match and surface as T0410 against the first
    /// argument that does not fit. Carrying the code matters because callers
    /// branch on it -- and because the differential harness compares codes.
    #[error("T0410: Argument count mismatch: expected {expected}, got {actual}")]
    ArgumentCountMismatch { expected: usize, actual: usize },

    #[error("T0410: Argument {index} must be {expected}")]
    ArgumentTypeMismatch { index: usize, expected: String },

    #[error("T0412: Argument {index} must be an array of {expected}")]
    ArrayTypeMismatch { index: usize, expected: String },

    #[error("T0411: Context value does not match function signature (expected {expected})")]
    ContextTypeMismatch { index: usize, expected: String },

    /// A `<` type parameter applied to anything but `a` or `f`. Upstream
    /// (signature.js:140) raises this while *parsing* the signature, so the
    /// parser escalates it -- which is why it is a variant rather than text
    /// inside `InvalidSignature`.
    #[error("S0401: Type parameters can only be applied to functions and arrays (got {found})")]
    TypeParameterNotAllowed { found: String },

    /// A choice group whose contents include a parameterized type, e.g.
    /// `<(sa<n>)>`. signature.js:118 recognises the shape specifically in
    /// order to reject it; like S0401 it is a parse-time error upstream.
    #[error("S0402: Choice groups containing parameterized types are not supported ({choice})")]
    ChoiceGroupParameterized { choice: String },
}

/// Parameter type
#[derive(Debug, Clone, PartialEq)]
pub enum ParamType {
    String,
    Number,
    Boolean,
    Array(Option<Box<ParamType>>), // Array with optional element type
    Object,
    Function(Option<String>), // Function with optional signature subtype like "n:n"
    Any,
    /// `j` — any JSON type. Like `Any` but excludes functions, matching
    /// jsonata-js's `case 'j'` regex `[asnblom]`.
    Json,
    Null,
    Union(Vec<ParamType>), // Union type like (ns) = number or string
}

impl ParamType {
    /// Parse a single type character
    fn from_char(c: char) -> Option<Self> {
        match c {
            's' => Some(ParamType::String),
            'n' => Some(ParamType::Number),
            'b' => Some(ParamType::Boolean),
            'a' => Some(ParamType::Array(None)),
            'o' => Some(ParamType::Object),
            'f' => Some(ParamType::Function(None)),
            'x' => Some(ParamType::Any),
            'j' => Some(ParamType::Json),
            'l' => Some(ParamType::Null),
            _ => None,
        }
    }

    /// Check if a value matches this type
    pub fn matches(&self, value: &JValue) -> bool {
        match (self, value) {
            (ParamType::Any, _) => true,
            (ParamType::Json, v) => !v.is_function() && !v.is_undefined(),
            (ParamType::Null, JValue::Null) => true,
            (ParamType::String, JValue::String(_)) => true,
            (ParamType::Number, JValue::Number(_)) => true,
            (ParamType::Boolean, JValue::Bool(_)) => true,
            (ParamType::Object, JValue::Object(_)) => true,
            #[cfg(feature = "python")]
            (ParamType::Object, JValue::LazyPyDict(_)) => true,
            (ParamType::Function(_), JValue::Lambda { .. })
            | (ParamType::Function(_), JValue::Builtin { .. })
            | (ParamType::Function(_), JValue::Regex { .. }) => true,
            (ParamType::Array(elem_type), JValue::Array(arr)) => {
                if let Some(expected_elem) = elem_type {
                    // Check all elements match the expected type
                    arr.iter().all(|v| expected_elem.matches(v))
                } else {
                    // Any array
                    true
                }
            }
            (ParamType::Union(types), _) => {
                // Union type matches if value matches any of the types
                types.iter().any(|t| t.matches(value))
            }
            _ => false,
        }
    }
}

/// Map a ParamType back to its single-character signature symbol.
/// Used to rebuild a union type's regex character class from its parsed
/// component types.
fn type_char(t: &ParamType) -> char {
    match t {
        ParamType::String => 's',
        ParamType::Number => 'n',
        ParamType::Boolean => 'b',
        ParamType::Null => 'l',
        ParamType::Object => 'o',
        ParamType::Array(_) => 'a',
        ParamType::Function(_) => 'f',
        ParamType::Any => 'x',
        ParamType::Json => 'j',
        // Unreachable in practice: signature.js does not nest unions inside
        // unions, and our parser never constructs one this way either.
        ParamType::Union(_) => 'x',
    }
}

/// Get the single-character type symbol for a value, mirroring signature.js's
/// getSymbol(): used to build the "supplied signature" string that gets
/// matched against a Signature's atoms.
fn type_symbol(value: &JValue) -> u8 {
    match value {
        JValue::Null => b'l',
        JValue::Bool(_) => b'b',
        JValue::Number(_) => b'n',
        JValue::String(_) => b's',
        JValue::Array(_) => b'a',
        JValue::Object(_) => b'o',
        JValue::Undefined => b'm',
        JValue::Lambda { .. } => b'f',
        JValue::Builtin { .. } => b'f',
        // A regex is a *function* in jsonata-js (a regex literal evaluates to
        // one), so it matches the `f` half of unions like `(sf)` in
        // `$match`/`$replace`/`$split`/`$contains`.
        JValue::Regex { .. } => b'f',
        #[cfg(feature = "python")]
        JValue::LazyPyDict(_) => b'o',
    }
}

/// Function parameter definition
#[derive(Debug, Clone)]
pub struct Parameter {
    pub param_type: ParamType,
    pub optional: bool,
    /// Regex fragment for this parameter, e.g. "[nm]", "[nm]+", "[sm]?".
    /// Read into an atom (`Atom::from_regex`) for `match_atoms`.
    regex: String,
    /// True if this parameter was declared with the '+' (one-or-more) modifier.
    repeatable: bool,
    /// True if this parameter was declared with the '-' modifier: when the
    /// caller omits this argument, substitute the evaluation context value
    /// instead (if its type is compatible).
    context: bool,
    /// Regex fragment (without the '-'-induced trailing '?') used to test
    /// whether the context value's type is compatible, when `context` is true.
    context_regex: Option<String>,
}

impl Parameter {
    /// This parameter's fragment with a context parameter required.
    fn strict_regex(&self) -> &str {
        match (&self.context_regex, self.context) {
            (Some(regex), true) => regex,
            _ => &self.regex,
        }
    }

    /// Whether a context value with this symbol can stand in for this
    /// parameter. signature.js tests the symbol against
    /// `new RegExp(contextRegex)`, unanchored: the same as the class for
    /// `[nm]` or `[nm]+`, but `[nm]?` (from `n?-` or `n--`) matches the
    /// empty string, so it accepts a context of any type.
    fn context_accepts(&self, symbol: u8) -> bool {
        // `parse_params` gives every context parameter a context regex.
        let Some(regex) = &self.context_regex else {
            return true;
        };
        let atom = Atom::from_regex(regex);
        atom.min == 0 || atom.accepts_symbol(symbol)
    }

    /// The base (unquantified) regex character class for a parameter type,
    /// mirroring signature.js's per-symbol regex assignment.
    fn base_regex(param_type: &ParamType) -> String {
        match param_type {
            ParamType::Array(_) => "[asnblfom]".to_string(),
            ParamType::Function(_) => "f".to_string(),
            ParamType::Any => "[asnblfom]".to_string(),
            // Any JSON type: everything except a function.
            ParamType::Json => "[asnblom]".to_string(),
            ParamType::String => "[sm]".to_string(),
            ParamType::Number => "[nm]".to_string(),
            ParamType::Boolean => "[bm]".to_string(),
            ParamType::Null => "[lm]".to_string(),
            ParamType::Object => "[om]".to_string(),
            ParamType::Union(types) => {
                let chars: String = types.iter().map(type_char).collect();
                format!("[{}m]", chars)
            }
        }
    }
}

/// A parameter's regex fragment as signature.js's `toAtom` describes it
/// (jsonata-js 2.3.3, GHSA-rh36-2cjc-63v9): a bitmask of the symbols it
/// accepts, how many it takes, and whether it takes as few as it can (lazy)
/// rather than as many. Matching atoms (`match_atoms`) gives the captures a
/// backtracking regex of the fragments would, without backtracking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Atom {
    mask: u32,
    min: usize,
    max: usize,
    lazy: bool,
}

impl Atom {
    /// Mirrors signature.js's `toAtom`: `[nm]+?` or `f?`.
    fn from_regex(regex: &str) -> Self {
        let bytes = regex.as_bytes();
        let (symbols, quantifier) = if bytes.first() == Some(&b'[') {
            let end = regex.find(']').map_or(bytes.len(), |i| i + 1);
            (&bytes[1..end.saturating_sub(1).max(1)], &bytes[end..])
        } else {
            (&bytes[..bytes.len().min(1)], &bytes[bytes.len().min(1)..])
        };
        Atom {
            mask: symbols.iter().fold(0, |mask, &c| mask | symbol_bit(c)),
            min: usize::from(quantifier.first() != Some(&b'?')),
            max: if quantifier.first() == Some(&b'+') {
                usize::MAX
            } else {
                1
            },
            lazy: quantifier.get(1) == Some(&b'?'),
        }
    }

    fn accepts_symbol(self, symbol: u8) -> bool {
        self.mask & symbol_bit(symbol) != 0
    }

    /// Whether there is a symbol at `position` and this atom accepts it.
    fn accepts(self, symbols: &[u8], position: usize) -> bool {
        symbols
            .get(position)
            .is_some_and(|&symbol| self.accepts_symbol(symbol))
    }
}

/// The bit of a symbol, a lowercase letter, in the bitmasks of atoms.
fn symbol_bit(symbol: u8) -> u32 {
    match symbol {
        b'a'..=b'z' => 1 << (symbol - b'a'),
        _ => 0,
    }
}

/// For each atom, and one more for the end, the positions in the symbols
/// from which that atom and the atoms after it match: signature.js's
/// `fitTable`, one bit per position.
struct FitTable {
    words: usize,
    bits: Vec<u64>,
}

impl FitTable {
    fn get(&self, atom: usize, position: usize) -> bool {
        self.bits[atom * self.words + position / 64] & (1 << (position % 64)) != 0
    }

    fn set(&mut self, atom: usize, position: usize) {
        self.bits[atom * self.words + position / 64] |= 1 << (position % 64);
    }

    /// Mirrors signature.js's `fitTable`.
    fn new(atoms: &[Atom], symbols: &[u8], to_end: bool) -> Self {
        let length = symbols.len();
        let words = length / 64 + 1;
        let mut fits = FitTable {
            words,
            bits: vec![0; (atoms.len() + 1) * words],
        };
        for p in 0..=length {
            if !to_end || p == length {
                fits.set(atoms.len(), p);
            }
        }
        for (i, atom) in atoms.iter().enumerate().rev() {
            let mut run = 0usize;
            let mut next_fit = length + 1;
            let mut next_fit_after;
            for p in (0..=length).rev() {
                next_fit_after = next_fit;
                if fits.get(i + 1, p) {
                    next_fit = p;
                }
                run = if atom.accepts(symbols, p) { run + 1 } else { 0 };
                let reach = if atom.min == 0 {
                    next_fit
                } else {
                    next_fit_after
                };
                if reach <= p + atom.max.min(run) {
                    fits.set(i, p);
                }
            }
        }
        fits
    }
}

/// Matches the symbols of the arguments to atoms as the regex of the atoms
/// would, but without backtracking: each atom takes the longest run of
/// symbols (or the shortest, if it is lazy) that leaves a match for the
/// atoms after it. Returns the range each atom took, or `None` if they
/// don't match. With `to_end`, the atoms must match all of the symbols.
/// Mirrors signature.js's `matchAtoms` (jsonata-js 2.3.3): linear when the
/// first choice of each atom works, else O(atoms x symbols).
fn match_atoms(
    atoms: &[Atom],
    symbols: &[u8],
    to_end: bool,
) -> Option<Vec<std::ops::Range<usize>>> {
    take_runs(atoms, symbols, to_end, None).or_else(|| {
        let fits = FitTable::new(atoms, symbols, to_end);
        if fits.get(0, 0) {
            take_runs(atoms, symbols, to_end, Some(&fits))
        } else {
            None
        }
    })
}

/// Gives each atom in turn the run of symbols that it prefers: the longest,
/// or the shortest if it is lazy, or, given the table of where the atoms
/// fit, the longest or shortest that leaves a match for the atoms after it.
/// Mirrors signature.js's `takeRuns`.
fn take_runs(
    atoms: &[Atom],
    symbols: &[u8],
    to_end: bool,
    fits: Option<&FitTable>,
) -> Option<Vec<std::ops::Range<usize>>> {
    let mut matched = Vec::with_capacity(atoms.len());
    let mut start = 0usize;
    for (i, atom) in atoms.iter().enumerate() {
        let mut longest = start;
        while longest - start < atom.max && atom.accepts(symbols, longest) {
            longest += 1;
        }
        if longest - start < atom.min {
            return None;
        }
        let mut end = if atom.lazy { start + atom.min } else { longest };
        if let Some(fits) = fits {
            // The table holds a fit for this atom from `start`, so one of
            // `start + min ..= longest` leaves a match for the rest.
            while !fits.get(i + 1, end) {
                if atom.lazy {
                    if end == longest {
                        return None;
                    }
                    end += 1;
                } else {
                    if end == start + atom.min {
                        return None;
                    }
                    end -= 1;
                }
            }
        }
        matched.push(start..end);
        start = end;
    }
    (!to_end || start == symbols.len()).then_some(matched)
}

/// The first atom whose prefix of the atoms doesn't match the start of the
/// symbols (`atoms.len()` if all do), and how many symbols the prefix
/// before it takes: signature.js's throwValidationError.
fn first_mismatch(atoms: &[Atom], symbols: &[u8]) -> (usize, usize) {
    let (mut low, mut high) = (0usize, atoms.len());
    while low < high {
        let middle = (low + high) / 2;
        if match_atoms(&atoms[..=middle], symbols, false).is_none() {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    let good_to = match_atoms(&atoms[..low], symbols, false)
        .and_then(|matched| matched.last().map(|range| range.end))
        .unwrap_or(0);
    (low, good_to)
}

/// Function signature
#[derive(Debug, Clone)]
pub struct Signature {
    pub params: Vec<Parameter>,
    /// Each parameter's regex as an atom, matched against a "supplied
    /// signature" type-symbol string such as "nns" (signature.js's `atoms`).
    atoms: Vec<Atom>,
    /// `atoms` with each context parameter (`-`) required, for a call that
    /// takes no argument from the context; `None` without one.
    strict_atoms: Option<Vec<Atom>>,
}

impl Signature {
    /// Parse a signature string like "<n-n:n>" or "<s?:b>"
    pub fn parse(sig_str: &str) -> Result<Self, SignatureError> {
        let sig_str = sig_str.trim();

        // Signature format: <params:return>
        if !sig_str.starts_with('<') || !sig_str.ends_with('>') {
            return Err(SignatureError::InvalidSignature(
                "Signature must be enclosed in angle brackets".to_string(),
            ));
        }

        let inner = &sig_str[1..sig_str.len() - 1];

        // Find the separator colon, skipping over any nested angle brackets
        // This handles cases like <f<n:n>:f<n:n>> where the first : is inside <n:n>
        let separator_pos = Self::find_separator_colon(inner);

        let (param_str, return_type_str) = if let Some(pos) = separator_pos {
            (&inner[..pos], Some(&inner[pos + 1..]))
        } else {
            (inner, None)
        };

        // The return type is validated but not stored: nothing reads it
        // (JSONata performs no return-type checking), it only has to parse.
        if let Some(rt_str) = return_type_str {
            Self::parse_type(rt_str)?;
        }

        // Parse parameters (separated by -)
        let params = if param_str.is_empty() {
            Vec::new()
        } else {
            Self::parse_params(param_str)?
        };

        let atoms = params.iter().map(|p| Atom::from_regex(&p.regex)).collect();
        let strict_atoms = params.iter().any(|p| p.context).then(|| {
            params
                .iter()
                .map(|p| Atom::from_regex(p.strict_regex()))
                .collect()
        });
        Ok(Signature {
            params,
            atoms,
            strict_atoms,
        })
    }

    /// Find the separator colon that divides params from return type,
    /// skipping over colons that are inside nested angle brackets.
    /// Returns a UTF-8 byte offset into `s`.
    fn find_separator_colon(s: &str) -> Option<usize> {
        let mut depth = 0;
        for (byte_idx, c) in s.char_indices() {
            match c {
                '<' => depth += 1,
                '>' => depth -= 1,
                ':' if depth == 0 => return Some(byte_idx),
                _ => {}
            }
        }
        None
    }

    /// Parse parameter types from string like "n-n" or "a<s>s?" or "n+n"
    fn parse_params(param_str: &str) -> Result<Vec<Parameter>, SignatureError> {
        let mut params = Vec::new();
        let mut chars = param_str.chars().peekable();

        while chars.peek().is_some() {
            let param_type = Self::parse_type_chars(&mut chars, 0)?;
            let mut regex = Parameter::base_regex(&param_type);
            let mut context = false;
            let mut context_regex = None;

            // signature.js appends every modifier to the parameter's regex
            // ('-' as '?', after keeping the regex so far to test the context
            // value), so modifiers can follow one another: `n+?` and `n??`
            // (or `n-?`) are lazy, taking as few arguments as the parameters
            // after them leave, as `match_atoms` gives them.
            let mut quantifier = String::new();
            while let Some(&modifier) = chars.peek() {
                match modifier {
                    '?' | '+' => quantifier.push(modifier),
                    '-' => {
                        context = true;
                        context_regex = Some(format!("{regex}{quantifier}"));
                        quantifier.push('?');
                    }
                    _ => break,
                }
                chars.next();
            }
            // Anything else (`n++`, `n?+`) is not a valid regex in
            // jsonata-js either.
            if !matches!(quantifier.as_str(), "" | "?" | "+" | "??" | "+?") {
                return Err(SignatureError::InvalidSignature(format!(
                    "Invalid modifiers on a parameter: {quantifier}"
                )));
            }
            let optional = quantifier.starts_with('?');
            let repeatable = quantifier.starts_with('+');
            regex.push_str(&quantifier);

            params.push(Parameter {
                param_type,
                optional,
                regex,
                repeatable,
                context,
                context_regex,
            });
        }

        Ok(params)
    }

    /// Parse a type from characters, bounding nested `a<...>` recursion depth.
    fn parse_type_chars(
        chars: &mut std::iter::Peekable<std::str::Chars>,
        depth: usize,
    ) -> Result<ParamType, SignatureError> {
        const MAX_SIGNATURE_DEPTH: usize = 64;
        if depth >= MAX_SIGNATURE_DEPTH {
            return Err(SignatureError::InvalidSignature(
                "Signature type nesting limit exceeded".to_string(),
            ));
        }

        // Check for union type: (ns) or (nsb)
        if chars.peek() == Some(&'(') {
            chars.next(); // consume '('
            let mut union_types = Vec::new();

            // Parse all types until we hit ')'
            let mut choice = String::new();
            while chars.peek() != Some(&')') && chars.peek().is_some() {
                let type_char = chars.next().ok_or_else(|| {
                    SignatureError::InvalidSignature("Unexpected end in union type".to_string())
                })?;
                choice.push(type_char);

                // signature.js:118 scans the whole group for a '<' before
                // interpreting any of it: a parameterized type inside a choice
                // group is a recognised-but-unsupported shape, not an
                // unexpected character.
                if type_char == '<' {
                    // Consume the rest of the group so the reported `choice`
                    // matches upstream's substring between the parentheses.
                    for c in chars.by_ref() {
                        if c == ')' {
                            break;
                        }
                        choice.push(c);
                    }
                    return Err(SignatureError::ChoiceGroupParameterized { choice });
                }

                let param_type = ParamType::from_char(type_char).ok_or_else(|| {
                    SignatureError::InvalidSignature(format!(
                        "Invalid type character in union: {}",
                        type_char
                    ))
                })?;

                union_types.push(param_type);
            }

            if chars.next() != Some(')') {
                return Err(SignatureError::InvalidSignature(
                    "Expected ')' after union type".to_string(),
                ));
            }

            return Ok(ParamType::Union(union_types));
        }

        let type_char = chars.next().ok_or_else(|| {
            SignatureError::InvalidSignature("Unexpected end of signature".to_string())
        })?;

        let mut param_type = ParamType::from_char(type_char).ok_or_else(|| {
            SignatureError::InvalidSignature(format!("Invalid type character: {}", type_char))
        })?;

        // Check for subtype: a<s> for array elements, or f<n:n> for function signature
        if chars.peek() == Some(&'<') {
            match param_type {
                ParamType::Array(_) => {
                    chars.next(); // consume '<'
                    let elem_type = Self::parse_type_chars(chars, depth + 1)?;

                    if chars.next() != Some('>') {
                        return Err(SignatureError::InvalidSignature(
                            "Expected '>' after array element type".to_string(),
                        ));
                    }

                    param_type = ParamType::Array(Some(Box::new(elem_type)));
                }
                ParamType::Function(_) => {
                    // Function subtype like f<n:n> - parse the nested signature
                    chars.next(); // consume '<'
                    let mut subtype = String::new();
                    let mut depth = 1;

                    // Collect characters until matching '>'
                    while depth > 0 {
                        match chars.next() {
                            Some('<') => {
                                depth += 1;
                                subtype.push('<');
                            }
                            Some('>') => {
                                depth -= 1;
                                if depth > 0 {
                                    subtype.push('>');
                                }
                            }
                            Some(c) => subtype.push(c),
                            None => {
                                return Err(SignatureError::InvalidSignature(
                                    "Unexpected end in function subtype".to_string(),
                                ))
                            }
                        }
                    }

                    param_type = ParamType::Function(Some(subtype));
                }
                _ => {
                    // '<' not valid after other types
                    return Err(SignatureError::TypeParameterNotAllowed {
                        found: format!("{param_type:?}"),
                    });
                }
            }
        }

        Ok(param_type)
    }

    /// Parse a type from string
    fn parse_type(type_str: &str) -> Result<ParamType, SignatureError> {
        let mut chars = type_str.chars().peekable();
        Self::parse_type_chars(&mut chars, 0)
    }

    /// Validate argument count
    pub fn validate_arg_count(&self, actual: usize) -> Result<(), SignatureError> {
        let required = self.params.iter().filter(|p| !p.optional).count();
        let unbounded = self.params.iter().any(|p| p.repeatable);
        let max = self.params.len();

        if actual < required || (!unbounded && actual > max) {
            return Err(SignatureError::ArgumentCountMismatch {
                expected: required,
                actual,
            });
        }

        Ok(())
    }

    /// Validate and coerce arguments according to signature rules.
    ///
    /// `context` is the JSONata evaluation context (`$`) at the point of the
    /// call, used for the '-' modifier's fallback-to-context behavior.
    /// Pass `&JValue::Undefined` if there is no meaningful context (e.g. a
    /// signature with no '-'-marked parameters never inspects it).
    ///
    /// Mirrors signature.js's validate(): build a one-char-per-argument
    /// type-symbol string, match it against this signature's atoms
    /// (`match_atoms`), then walk the run each parameter took back to
    /// positional arguments (a run may span multiple characters when the
    /// parameter is repeatable with '+').
    pub fn validate_and_coerce(
        &self,
        args: &[JValue],
        context: &JValue,
    ) -> Result<Vec<JValue>, SignatureError> {
        self.validate_and_coerce_counted(args, context)
            .map(|(coerced, _)| coerced)
    }

    /// How many arguments a call that takes none from the context must
    /// supply: up to the last parameter that is required or a context one.
    pub(crate) fn strict_required_len(&self) -> usize {
        self.params
            .iter()
            .rposition(|p| !p.optional || p.context)
            .map_or(0, |last| last + 1)
    }

    /// As `validate_and_coerce_counted`, taking no argument from the context:
    /// a context parameter (`-`) is required, so an argument of another type
    /// in its place is a mismatch, not shifted behind the context. For a
    /// builtin's partial application, which jsonata-js applies through a
    /// lambda that passes every argument explicitly.
    pub fn validate_and_coerce_strict(
        &self,
        args: &[JValue],
    ) -> Result<(Vec<JValue>, usize), SignatureError> {
        if let Some(strict) = &self.strict_atoms {
            self.validate_arg_count(args.len())?;
            let supplied_sig: Vec<u8> = args.iter().map(type_symbol).collect();
            if match_atoms(strict, &supplied_sig, true).is_none() {
                return Err(self.mismatch_error(strict, &supplied_sig));
            }
        }
        // The arguments fill each context parameter, so the greedy match
        // below takes no argument from the context.
        self.validate_and_coerce_counted(args, &JValue::Undefined)
    }

    /// As `validate_and_coerce`, but also reports how many parameters were
    /// filled from the context by the '-' modifier.
    ///
    /// Callers need that number to tell two kinds of extra entry apart. The
    /// returned vector has one entry per *parameter*, so it can be longer than
    /// `args` for two unrelated reasons: an absent optional parameter padded
    /// with Undefined, which should be trimmed back off, and a '-' parameter
    /// filled from the context, which must be kept. `$lookup(missing.x)`
    /// produces both shapes at once -- `[context, Undefined]` from one
    /// argument -- and trimming on length alone throws away the supplied key.
    pub fn validate_and_coerce_counted(
        &self,
        args: &[JValue],
        context: &JValue,
    ) -> Result<(Vec<JValue>, usize), SignatureError> {
        self.validate_arg_count(args.len())?;

        let supplied_sig: Vec<u8> = args.iter().map(type_symbol).collect();

        let captures = match match_atoms(&self.atoms, &supplied_sig, true) {
            Some(c) => c,
            None => return Err(self.mismatch_error(&self.atoms, &supplied_sig)),
        };

        let mut coerced_args = Vec::with_capacity(args.len());
        let mut arg_index = 0usize;
        let mut context_substitutions = 0usize;

        for (i, param) in self.params.iter().enumerate() {
            let matched = &supplied_sig[captures[i].clone()];

            if matched.is_empty() {
                let arg = args.get(arg_index).cloned().unwrap_or(JValue::Undefined);

                if param.context {
                    if param.context_accepts(type_symbol(context)) {
                        coerced_args.push(context.clone());
                        context_substitutions += 1;
                    } else {
                        return Err(SignatureError::ContextTypeMismatch {
                            index: arg_index + 1,
                            expected: Self::type_name(&param.param_type),
                        });
                    }
                } else {
                    // This position was genuinely supplied (not out-of-bounds
                    // padding) only if arg_index is within the original args.
                    // Nothing short-circuits here. Every parameter class
                    // includes `m`, so an undefined argument matches and is
                    // passed through for the function to interpret -- which is
                    // how jsonata-js gets `$count(missing)` = 0 and
                    // `$exists(missing)` = false from the same validator that
                    // rejects `$abs(null)`.
                    coerced_args.push(arg);
                    arg_index += 1;
                }
                continue;
            }

            for &single in matched {
                let arg = args.get(arg_index).cloned().unwrap_or(JValue::Undefined);

                let resolved = if let ParamType::Array(elem_type) = &param.param_type {
                    if single == b'm' {
                        JValue::Undefined
                    } else if let JValue::Array(arr) = &arg {
                        if let Some(expected_elem) = elem_type {
                            if !arr.is_empty() && !arr.iter().all(|v| expected_elem.matches(v)) {
                                return Err(SignatureError::ArrayTypeMismatch {
                                    index: arg_index + 1,
                                    expected: Self::type_name(expected_elem),
                                });
                            }
                        }
                        arg.clone()
                    } else {
                        if let Some(expected_elem) = elem_type {
                            if !expected_elem.matches(&arg) {
                                return Err(SignatureError::ArrayTypeMismatch {
                                    index: arg_index + 1,
                                    expected: Self::type_name(expected_elem),
                                });
                            }
                        }
                        JValue::array(vec![arg.clone()])
                    }
                } else {
                    arg.clone()
                };

                coerced_args.push(resolved);
                arg_index += 1;
            }
        }

        Ok((coerced_args, context_substitutions))
    }

    /// The ArgumentTypeMismatch error for `supplied_sig`, which `atoms` (one
    /// per parameter) don't match: at the first argument that the parameters
    /// before it can't take, found by a binary search over prefixes of the
    /// atoms, as signature.js's throwValidationError does since jsonata-js
    /// 2.3.3. A prefix matches from the start of the symbols but needn't
    /// reach their end. The reference suite only checks error *codes*, not
    /// indices.
    fn mismatch_error(&self, atoms: &[Atom], supplied_sig: &[u8]) -> SignatureError {
        let (low, good_to) = first_mismatch(atoms, supplied_sig);
        // The parameter that fails, or the last one if they all match a
        // prefix (extra arguments).
        let expected = self
            .params
            .get(low.min(self.params.len().saturating_sub(1)))
            .map_or(ParamType::Any, |p| p.param_type.clone());
        SignatureError::ArgumentTypeMismatch {
            index: good_to + 1,
            expected: Self::type_name(&expected),
        }
    }

    /// Get a human-readable name for a parameter type
    fn type_name(param_type: &ParamType) -> String {
        match param_type {
            ParamType::String => "String".to_string(),
            ParamType::Number => "Number".to_string(),
            ParamType::Boolean => "Boolean".to_string(),
            ParamType::Array(None) => "Array".to_string(),
            ParamType::Array(Some(elem)) => format!("Array of {}", Self::type_name(elem)),
            ParamType::Object => "Object".to_string(),
            ParamType::Function(None) => "Function".to_string(),
            ParamType::Function(Some(sig)) => format!("Function<{}>", sig),
            ParamType::Any => "Any".to_string(),
            ParamType::Json => "JSON value".to_string(),
            ParamType::Null => "Null".to_string(),
            ParamType::Union(types) => {
                let names: Vec<_> = types.iter().map(Self::type_name).collect();
                format!("({})", names.join(" or "))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_signature_validation() {
        // one required string, one optional number (same shape Signature::new
        // used to build directly)
        let sig = Signature::parse("<sn?:s>").expect("valid signature");

        // Valid: 1 required arg provided
        assert!(sig.validate_arg_count(1).is_ok());

        // Valid: both args provided
        assert!(sig.validate_arg_count(2).is_ok());

        // Invalid: too few args
        assert!(sig.validate_arg_count(0).is_err());

        // Invalid: too many args
        assert!(sig.validate_arg_count(3).is_err());
    }

    #[test]
    fn test_parse_signature_with_repeat_modifier() {
        // "<n+n:o>" must parse into exactly 2 params: a repeatable number,
        // then a required number.
        let sig = Signature::parse("<n+n:o>").expect("valid signature");
        assert_eq!(sig.params.len(), 2);
        assert_eq!(sig.params[0].param_type, ParamType::Number);
        assert!(!sig.params[0].optional);
        assert_eq!(sig.params[1].param_type, ParamType::Number);
        assert!(!sig.params[1].optional);
    }

    #[test]
    fn test_repeat_param_allows_more_args_than_declared_slots() {
        // "<n+n>" (2 type-slots, one repeatable) must accept 3 args, whereas
        // "<nn>" (2 required, non-repeatable slots) must reject 3 args.
        let repeating = Signature::parse("<n+n:o>").expect("valid signature");
        assert!(repeating.validate_arg_count(3).is_ok());

        let non_repeating = Signature::parse("<nn:o>").expect("valid signature");
        assert!(non_repeating.validate_arg_count(3).is_err());
    }

    #[test]
    fn test_repeat_param_coerces_all_matched_args() {
        // <n+n:o> called with (1, 2, 3): the repeat consumes 2 numbers, the
        // final required slot consumes the 3rd. All 3 must appear in order.
        let sig = Signature::parse("<n+n:o>").expect("valid signature");
        let args = vec![
            JValue::Number(1.0),
            JValue::Number(2.0),
            JValue::Number(3.0),
        ];
        let coerced = sig
            .validate_and_coerce(&args, &JValue::Undefined)
            .expect("should validate");
        assert_eq!(coerced, args);
    }

    #[test]
    fn test_repeat_param_rejects_wrong_type_within_repeat() {
        // <n+> with (1, 2, "x"): the 3rd arg breaks the all-numbers repeat,
        // and there's nothing else in the signature to absorb a string, so
        // the whole match fails -> T0410-class error (ArgumentTypeMismatch).
        let sig = Signature::parse("<n+:o>").expect("valid signature");
        let args = vec![
            JValue::Number(1.0),
            JValue::Number(2.0),
            JValue::string("x"),
        ];
        let result = sig.validate_and_coerce(&args, &JValue::Undefined);
        assert!(
            matches!(result, Err(SignatureError::ArgumentTypeMismatch { .. })),
            "expected ArgumentTypeMismatch, got {:?}",
            result
        );
    }

    #[test]
    fn test_context_substitution_success() {
        // <n+s-:a<n>> called with (1, 2) and a string context: the omitted
        // 3rd (context-fallback) argument should be filled from the context.
        let sig = Signature::parse("<n+s-:a<n>>").expect("valid signature");
        let args = vec![JValue::Number(1.0), JValue::Number(2.0)];
        let context = JValue::string("b");
        let coerced = sig
            .validate_and_coerce(&args, &context)
            .expect("should validate using context fallback");
        assert_eq!(
            coerced,
            vec![
                JValue::Number(1.0),
                JValue::Number(2.0),
                JValue::string("b")
            ]
        );
    }

    #[test]
    fn test_context_substitution_type_mismatch() {
        // <s-:s> called with 0 args and a NUMBER context: the context type
        // doesn't match the expected string type -> distinct T0411-class error.
        let sig = Signature::parse("<s-:s>").expect("valid signature");
        let args: Vec<JValue> = vec![];
        let context = JValue::Number(42.0);
        let result = sig.validate_and_coerce(&args, &context);
        assert!(
            matches!(result, Err(SignatureError::ContextTypeMismatch { .. })),
            "expected ContextTypeMismatch, got {:?}",
            result
        );
    }

    #[test]
    fn test_array_subtype_mismatch_within_repeat() {
        // <a<n>+:o> called with an array containing a non-number element:
        // the repeat's array-subtype check must still fire (T0412-class).
        let sig = Signature::parse("<a<n>+:o>").expect("valid signature");
        let bad_array = JValue::array(vec![JValue::string("x")]);
        let args = vec![bad_array];
        let result = sig.validate_and_coerce(&args, &JValue::Undefined);
        assert!(
            matches!(result, Err(SignatureError::ArrayTypeMismatch { .. })),
            "expected ArrayTypeMismatch, got {:?}",
            result
        );
    }

    #[test]
    fn test_repeat_with_leading_optional_does_not_spuriously_error() {
        // <s?n+:a<n>> called with (1, 2, 3): the optional leading string slot
        // matches zero characters (none of the 3 args is a string) and gets
        // "phantom-assigned" args[0] per signature.js's own algorithm, while
        // the repeat consumes args[1] and args[2] AND reads one position past
        // the end of `args` (args[3], which doesn't exist). That out-of-bounds
        // read must resolve to JValue::Undefined WITHOUT tripping the
        // "explicit null/undefined for a non-nullable required type" error,
        // since it was never actually supplied by the caller.
        let sig = Signature::parse("<s?n+:a<n>>").expect("valid signature");
        let args = vec![
            JValue::Number(1.0),
            JValue::Number(2.0),
            JValue::Number(3.0),
        ];
        let coerced = sig
            .validate_and_coerce(&args, &JValue::Undefined)
            .expect("must not error on out-of-bounds repeat padding");
        // Only the first 2 entries matter to callers (lambda binding only
        // uses as many entries as there are declared params), but the full
        // vector must not be an error.
        assert_eq!(coerced[0], JValue::Number(1.0));
        assert_eq!(coerced[1], JValue::Number(2.0));
    }

    #[test]
    fn test_lazy_modifiers_take_as_few_arguments_as_they_can() {
        // Expected values from jsonata-js 2.3.3, where a modifier after `+`,
        // `?` or `-` makes the parameter lazy, as it does in a regex.
        let n = |v: f64| JValue::Number(v);
        let sig = Signature::parse("<n+?n+:a>").expect("valid signature");
        let coerced = sig
            .validate_and_coerce(&[n(1.0), n(2.0), n(3.0)], &JValue::Undefined)
            .expect("matches");
        assert_eq!(coerced, vec![n(1.0), n(2.0), n(3.0)]);
        assert_eq!(sig.params[0].regex, "[nm]+?");

        // `n-?` is `n??` that can also take the context value.
        let sig = Signature::parse("<n-?n:a>").expect("valid signature");
        assert!(sig.params[0].context && sig.params[0].optional);
        assert_eq!(sig.params[0].context_regex.as_deref(), Some("[nm]"));
        let (coerced, from_context) = sig
            .validate_and_coerce_counted(&[n(1.0)], &n(5.0))
            .expect("matches");
        assert_eq!((coerced, from_context), (vec![n(5.0), n(1.0)], 1));

        // A lazy optional parameter still takes an argument when the rest leave one.
        let sig = Signature::parse("<n??n:a>").expect("valid signature");
        let coerced = sig
            .validate_and_coerce(&[n(1.0), n(2.0)], &JValue::Undefined)
            .expect("matches");
        assert_eq!(coerced, vec![n(1.0), n(2.0)]);
    }

    #[test]
    fn test_modifiers_that_make_no_regex_are_rejected() {
        // jsonata-js builds `[nm]++` and `[nm]?+`, which are not valid
        // JavaScript regexes, so those signatures fail there too.
        for sig in ["<n++:a>", "<n?+:a>", "<n-+:a>", "<n+??:a>"] {
            assert!(
                matches!(
                    Signature::parse(sig),
                    Err(SignatureError::InvalidSignature(_))
                ),
                "{sig} should be rejected"
            );
        }
    }

    #[test]
    fn test_mismatch_index_with_many_quantified_parameters() {
        // jsonata-js 2.3.3 (GHSA-rh36-2cjc-63v9): the first argument that the
        // parameters before it can't take is 61, `true`. Linear time here.
        let sig = Signature::parse("<n+n+n+n+n+n+n+n+s:n>").expect("valid signature");
        let mut args = vec![JValue::Number(1.0); 60];
        args.push(JValue::Bool(true));
        match sig.validate_and_coerce(&args, &JValue::Undefined) {
            Err(SignatureError::ArgumentTypeMismatch { index, .. }) => assert_eq!(index, 61),
            other => panic!("expected ArgumentTypeMismatch, got {other:?}"),
        }

        // 40 optional parameters: jsonata-js 2.3.3 gives argument 41, `true`.
        // (With more arguments than parameters, the count check fails first.)
        let sig = Signature::parse(&format!("<{}s:n>", "n?".repeat(40))).expect("valid");
        let mut args = vec![JValue::Number(1.0); 40];
        args.push(JValue::Bool(true));
        match sig.validate_and_coerce(&args, &JValue::Undefined) {
            Err(SignatureError::ArgumentTypeMismatch { index, .. }) => assert_eq!(index, 41),
            other => panic!("expected ArgumentTypeMismatch, got {other:?}"),
        }
    }

    /// Every fragment shape signature.js builds, with each quantifier.
    fn fragments() -> Vec<String> {
        let mut out = Vec::new();
        for class in ["[nm]", "[sm]", "[nsm]", "f", "[asnblfom]", "[asnblom]"] {
            for quantifier in ["", "?", "+", "??", "+?"] {
                out.push(format!("{class}{quantifier}"));
            }
        }
        out
    }

    #[test]
    fn match_atoms_captures_what_a_backtracking_regex_does() {
        // GHSA-rh36-2cjc-63v9: the atoms replace the regex that signature.js
        // (and this crate, through the `regex` crate) matched arguments
        // with, so they must capture what it captures: the preferred match
        // of a backtracking regex, which the `regex` crate also gives.
        let fragments = fragments();
        let alphabet = b"nsmfbo";
        // A fixed linear congruential generator, so failures reproduce.
        let mut state = 0x2545_f491_4f6c_dd1du64;
        let mut next = |bound: usize| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((state >> 33) as usize) % bound
        };
        for _ in 0..5_000 {
            let regexes: Vec<&str> = (0..next(6))
                .map(|_| fragments[next(fragments.len())].as_str())
                .collect();
            let atoms: Vec<Atom> = regexes.iter().map(|r| Atom::from_regex(r)).collect();
            let symbols: Vec<u8> = (0..next(9))
                .map(|_| alphabet[next(alphabet.len())])
                .collect();
            let text = std::str::from_utf8(&symbols).expect("ascii");
            for to_end in [true, false] {
                let pattern: String = std::iter::once("^".to_string())
                    .chain(regexes.iter().map(|r| format!("({r})")))
                    .chain(to_end.then(|| "$".to_string()))
                    .collect();
                let expected = regex::Regex::new(&pattern)
                    .expect("valid")
                    .captures(text)
                    .map(|caps| {
                        (1..caps.len())
                            .map(|i| caps.get(i).map_or(0..0, |m| m.range()))
                            .collect::<Vec<_>>()
                    });
                let actual = match_atoms(&atoms, &symbols, to_end);
                // An empty capture's position doesn't matter, only its length.
                let normalize = |m: Option<Vec<std::ops::Range<usize>>>| {
                    m.map(|ranges| {
                        ranges
                            .into_iter()
                            .map(|r| if r.is_empty() { 0..0 } else { r })
                            .collect::<Vec<_>>()
                    })
                };
                assert_eq!(
                    normalize(actual),
                    normalize(expected),
                    "pattern {pattern} on {text:?}"
                );
            }
            // Where the error is: jsonata-js before 2.3.3 matched a growing
            // prefix of the regex until one failed.
            let mut expected = (regexes.len(), 0);
            let mut partial = String::from("^");
            let mut good_to = 0;
            for (i, r) in regexes.iter().enumerate() {
                partial.push_str(r);
                match regex::Regex::new(&partial).expect("valid").find(text) {
                    Some(m) => good_to = m.end(),
                    None => {
                        expected = (i, good_to);
                        break;
                    }
                }
                expected.1 = good_to;
            }
            assert_eq!(
                first_mismatch(&atoms, &symbols),
                expected,
                "{regexes:?} on {text:?}"
            );
        }
    }

    #[test]
    fn atoms_mirror_to_atom() {
        let atom = Atom::from_regex("[nm]+?");
        assert_eq!(
            atom,
            Atom {
                mask: symbol_bit(b'n') | symbol_bit(b'm'),
                min: 1,
                max: usize::MAX,
                lazy: true
            }
        );
        let atom = Atom::from_regex("f?");
        assert_eq!(
            (atom.mask, atom.min, atom.max, atom.lazy),
            (symbol_bit(b'f'), 0, 1, false)
        );
    }

    #[test]
    fn signature_matching_scales_to_thousands_of_parameters() {
        // GHSA-rh36-2cjc-63v9: before jsonata-js 2.3.3's matcher was ported,
        // 2,560 `n?` parameters took 15 s to match a call (release build),
        // and 1,280 took 7 s to reject one, which jsonata-js 2.3.3 does in
        // milliseconds. Expected values from jsonata-js 2.3.3.
        let sig = Signature::parse(&format!("<{}:n>", "n?".repeat(2000))).expect("valid");
        let start = std::time::Instant::now();
        let args = vec![JValue::Number(1.0); 2000];
        assert_eq!(
            sig.validate_and_coerce(&args, &JValue::Undefined)
                .expect("matches")
                .len(),
            2000
        );
        let mut args = vec![JValue::Number(1.0); 1999];
        args.push(JValue::string("x"));
        match sig.validate_and_coerce(&args, &JValue::Undefined) {
            Err(SignatureError::ArgumentTypeMismatch { index, expected }) => {
                assert_eq!((index, expected.as_str()), (2000, "Number"))
            }
            other => panic!("expected ArgumentTypeMismatch, got {other:?}"),
        }
        // Loose, for slow debug builds: the old matcher took minutes here.
        assert!(start.elapsed() < std::time::Duration::from_secs(10));
    }

    #[test]
    fn test_optional_context_parameter_takes_a_context_of_any_type() {
        // `n?-` and `n--` test the context against `[nm]?`, unanchored as in
        // signature.js, which any symbol matches. Expected values from
        // jsonata-js 2.3.3.
        let n = |v: f64| JValue::Number(v);
        let x = JValue::string("x");
        let sig = Signature::parse("<n?-n:a>").expect("valid signature");
        let (coerced, from_context) = sig
            .validate_and_coerce_counted(&[n(1.0)], &x)
            .expect("matches");
        assert_eq!((coerced, from_context), (vec![x.clone(), n(1.0)], 1));

        let sig = Signature::parse("<s--:a>").expect("valid signature");
        let (coerced, from_context) = sig
            .validate_and_coerce_counted(&[], &n(5.0))
            .expect("matches");
        assert_eq!((coerced, from_context), (vec![n(5.0)], 1));

        // A plain `n-` still checks the context's type.
        let sig = Signature::parse("<n-:a>").expect("valid signature");
        assert!(sig.validate_and_coerce_counted(&[], &x).is_err());
    }
}

// ── Builtin signature lookup ────────────────────────────────────────────────

/// Look up a builtin's parsed signature, or `None` if it has no declared one.
///
/// The signature strings live in `builtins::BUILTINS`, lifted verbatim from
/// jsonata-js's `staticFrame.bind("name", defineFunction(fn.name, "<sig>"))`
/// declarations. They drive the same validation and coercion the reference
/// performs, which is where a lot of our null/undefined and
/// singleton-coercion behaviour is specified rather than in the function
/// bodies:
///
/// - `a` "normally treats any value as a singleton array" (the reference's own
///   comment), so `$reverse(1)` is `[1]` and `$count(null)` is 1.
/// - `l` is null and `m` is missing, and they are distinct: `$abs(null)` fails
///   the `n` check with T0410, while `$abs(missing.x)` passes as `m` and the
///   function returns undefined.
///
/// (`random` and `shuffle` carry signatures for completeness even though
/// their results cannot be compared against the reference.)
///
/// Signatures are parsed once on first use, rather than on every call.
pub(crate) fn builtin_signature(name: &str) -> Option<&'static Signature> {
    static CACHE: std::sync::OnceLock<std::collections::HashMap<&'static str, Signature>> =
        std::sync::OnceLock::new();
    CACHE
        .get_or_init(|| {
            crate::builtins::BUILTINS
                .iter()
                .filter_map(|s| s.signature.map(|sig| (s.name, sig)))
                .map(|(name, sig)| {
                    let parsed = Signature::parse(sig)
                        .unwrap_or_else(|e| panic!("builtin signature {name} {sig}: {e}"));
                    (name, parsed)
                })
                .collect()
        })
        .get(name)
}

#[cfg(test)]
mod builtin_signature_table_tests {
    use super::*;

    #[test]
    fn every_reference_signature_parses() {
        // A signature that fails to parse would panic the lookup-cache build
        // at runtime, so assert on the table here with a readable report.
        let declared: Vec<(&str, &str)> = crate::builtins::BUILTINS
            .iter()
            .filter_map(|s| s.signature.map(|sig| (s.name, sig)))
            .collect();
        // Explicit format arguments rather than inline `{name}` captures:
        // CodeQL's Rust analysis does not see implicit captures and reports
        // the binding as unused.
        let bad: Vec<String> = declared
            .iter()
            .filter_map(|(name, sig)| {
                Signature::parse(sig)
                    .err()
                    .map(|e| format!("{} {}: {}", name, sig, e))
            })
            .collect();
        assert!(
            bad.is_empty(),
            "{} of {} failed:\n{}",
            bad.len(),
            declared.len(),
            bad.join("\n")
        );
        assert_eq!(declared.len(), 62);
    }

    /// The signatures declared in `builtins::BUILTINS` must match the pinned
    /// jsonata-js exactly, both in which names they cover and in what each
    /// maps to.
    ///
    /// This table had silently drifted to a strict *subset* -- 55 of the
    /// reference's 63, every one byte-identical, with eight simply absent
    /// (#126 group 2). A missing entry is not a weaker check but no check at
    /// all: `validate_builtin_args` returns `Ok(None)` for a name with no
    /// signature, so those six builtins validated nothing and hand-rolled
    /// their own arity and type guards instead. Subset drift is invisible
    /// precisely because everything present is correct, which is what this
    /// test exists to catch.
    ///
    /// Regenerate the fixture with `node scripts/gen_fastpath_corpus.js`.
    #[test]
    fn signature_table_matches_reference() {
        // Builtins the reference declares a signature for that have none here.
        // Removing a name from here without giving the builtin its signature is
        // the mistake this list is shaped to prevent.
        const NOT_IMPLEMENTED: &[&str] = &[
            // `$eval` is implemented, but in `evaluate_function_call` rather
            // than `dispatch_pure` -- it needs the evaluator. Giving it a
            // signature would newly validate that arm, which is its own
            // change with its own blast radius.
            "eval",
        ];

        let fixture_text = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/builtin_signatures.json"),
        )
        .expect("tests/fixtures/builtin_signatures.json should exist");
        let reference: std::collections::BTreeMap<String, String> =
            serde_json::from_str(&fixture_text).expect("fixture should be valid JSON");

        let ours: std::collections::BTreeMap<&str, &str> = crate::builtins::BUILTINS
            .iter()
            .filter_map(|s| s.signature.map(|sig| (s.name, sig)))
            .collect();

        let mut wrong = Vec::new();
        let mut missing = Vec::new();
        for (name, expected) in &reference {
            if NOT_IMPLEMENTED.contains(&name.as_str()) {
                assert!(
                    !ours.contains_key(name.as_str()),
                    "{} is listed as not implemented but has a signature",
                    name
                );
                continue;
            }
            match ours.get(name.as_str()) {
                None => missing.push(name.clone()),
                Some(got) if got != expected => {
                    wrong.push(format!("{}: ours {}, reference {}", name, got, expected))
                }
                Some(_) => {}
            }
        }
        let extra: Vec<&str> = ours
            .keys()
            .copied()
            .filter(|n| !reference.contains_key(*n))
            .collect();

        assert!(
            missing.is_empty() && wrong.is_empty() && extra.is_empty(),
            "signature table drifted from jsonata-js:\n  missing: {:?}\n  wrong: {:?}\n  not in reference: {:?}",
            missing,
            wrong,
            extra
        );
    }

    #[test]
    fn lookup_returns_parsed_signatures() {
        assert!(builtin_signature("count").is_some());
        assert!(builtin_signature("reverse").is_some());
        assert!(builtin_signature("nosuchfunction").is_none());
    }

    #[test]
    fn array_type_accepts_any_single_value() {
        // The property that makes `$reverse(1)` == [1] and `$count(null)` == 1.
        let sig = builtin_signature("count").expect("count has a signature");
        for arg in [
            JValue::Number(1.0),
            JValue::Null,
            JValue::Bool(true),
            JValue::string("s"),
        ] {
            assert!(
                sig.validate_and_coerce(std::slice::from_ref(&arg), &JValue::Undefined)
                    .is_ok(),
                "count should accept {arg:?} as a singleton"
            );
        }
    }

    #[test]
    fn null_and_missing_are_distinct() {
        // Both are rejected by `<n-:n>`, but for different reasons, and callers
        // depend on telling them apart: a null is a genuine type error (T0410),
        // while a missing argument is the signal to return undefined.
        let sig = builtin_signature("abs").expect("abs has a signature");
        assert!(matches!(
            sig.validate_and_coerce(&[JValue::Null], &JValue::Undefined),
            Err(SignatureError::ArgumentTypeMismatch { .. })
        ));
        // A missing argument matches `m` and passes straight through, leaving
        // the answer to the function: `$abs(missing)` is undefined,
        // `$count(missing)` is 0, `$exists(missing)` is false. The validator
        // does not and cannot decide that.
        assert_eq!(
            sig.validate_and_coerce(&[JValue::Undefined], &JValue::Undefined)
                .unwrap(),
            vec![JValue::Undefined]
        );
    }

    #[test]
    fn null_reaches_the_array_class_instead_of_short_circuiting() {
        // The counterpart: `a` accepts null and wraps it, so `$count(null)` is
        // 1 rather than 0. Before, null short-circuited as "undefined argument"
        // and never reached the regex at all.
        let sig = builtin_signature("count").expect("count has a signature");
        assert_eq!(
            sig.validate_and_coerce(&[JValue::Null], &JValue::Undefined)
                .unwrap(),
            vec![JValue::array(vec![JValue::Null])]
        );
    }

    #[test]
    fn choice_group_with_parameterized_type_is_s0402() {
        // signature.js:118 recognises `(` ... `<` ... `)` specifically in order
        // to reject it. Ours used to fail while still reading characters, so
        // the shape surfaced as an uncoded "invalid type character" error.
        let err = Signature::parse("<(sa<n>)>").expect_err("choice group with `<` is rejected");
        assert!(
            matches!(err, SignatureError::ChoiceGroupParameterized { .. }),
            "expected ChoiceGroupParameterized, got {err:?}"
        );
        assert!(err.to_string().contains("S0402"), "got {err}");
    }

    #[test]
    fn type_parameter_on_a_non_container_is_s0401() {
        // `<` may only follow `a` or `f`. Upstream raises this at parse time,
        // so it needs to be matchable as a variant, not a string.
        let err = Signature::parse("<n<s>>").expect_err("`n<s>` is rejected");
        assert!(
            matches!(err, SignatureError::TypeParameterNotAllowed { .. }),
            "expected TypeParameterNotAllowed, got {err:?}"
        );
        assert!(err.to_string().contains("S0401"), "got {err}");
    }

    #[test]
    fn plain_choice_group_still_parses() {
        Signature::parse("<(sa)>").expect("a choice group without `<` is valid");
    }
}
