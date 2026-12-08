//! Unpaired UTF-16 surrogates inside Rust strings.
//!
//! jsonata-js strings are UTF-16, so an expression such as `'\uD800'` holds
//! half of a surrogate pair and jsonata-js counts it as one character. A Rust
//! `String` must be valid UTF-8 and cannot hold one. Instead of changing the
//! string type, the parser stores each unpaired surrogate as a stand-in
//! character: the last 2,048 code points of Unicode, U+10F800 to U+10FFFF
//! (the top of plane 16 private use, and its two noncharacters), one for each
//! surrogate unit 0xD800 to 0xDFFF. A stand-in is one `char`, so the string
//! functions count, slice and pad it as jsonata-js does, with no special
//! cases.
//!
//! The stand-ins are turned back into the surrogate they stand for where a
//! value leaves the engine and the destination can hold one: a Python `str`,
//! and JSON text, where it is written as a `\udXXX` escape (as
//! `JSON.stringify` does). Where the destination is UTF-8 bytes (`$encodeUrl`,
//! `$base64encode`, raw CLI output), it is handled the way JavaScript
//! handles a lone surrogate there.
//!
//! Known limits, all rare:
//! - A string that already holds a character in U+10F800..=U+10FFFF (private
//!   use, so only an application's own data) is indistinguishable from a
//!   stand-in, and comes out as a surrogate.
//! - Two stand-ins that make a valid pair, built by joining strings (for
//!   example `'\uD83D' & '\uDE00'`), stay two characters inside the engine,
//!   where jsonata-js sees one. They become the one character on output,
//!   and in any string a regex function returns.
//! - Strings compare by code point, so a stand-in sorts after every other
//!   character, where jsonata-js compares UTF-16 units.
//!
//! Rust users of the crate get stand-ins in `JValue::String`; use
//! [`to_utf16`] or [`contains_lone_surrogate`] to handle them.

use std::borrow::Cow;

/// The stand-in for surrogate unit 0xD800. Unit `u` is `BASE + (u - 0xD800)`.
const BASE: u32 = 0x10F800;
const FIRST_SURROGATE: u32 = 0xD800;

/// The stand-in character for a surrogate code unit (0xD800..=0xDFFF).
pub(crate) fn stand_in(unit: u32) -> char {
    debug_assert!((0xD800..=0xDFFF).contains(&unit));
    // In range for every surrogate unit, so never the fallback.
    char::from_u32(BASE + (unit - FIRST_SURROGATE)).unwrap_or(char::REPLACEMENT_CHARACTER)
}

/// The surrogate unit `c` stands for, if it is a stand-in.
#[inline]
pub fn surrogate_unit(c: char) -> Option<u16> {
    let cp = c as u32;
    (cp >= BASE).then(|| (cp - BASE + FIRST_SURROGATE) as u16)
}

/// Whether `s` holds a stand-in for an unpaired surrogate.
///
/// Every stand-in is encoded in UTF-8 as `F4 8F A0..=BF xx`, so this is a
/// byte scan for `0xF4`, which almost no text contains.
#[inline]
pub fn contains_lone_surrogate(s: &str) -> bool {
    let bytes = s.as_bytes();
    let mut rest = bytes;
    while let Some(i) = rest.iter().position(|&b| b == 0xF4) {
        if rest.get(i + 1) == Some(&0x8F) && rest.get(i + 2).is_some_and(|&b| b >= 0xA0) {
            return true;
        }
        rest = &rest[i + 1..];
    }
    false
}

/// `s` as UTF-16 code units, each stand-in as the surrogate it stands for
/// (what the string is in jsonata-js).
pub fn to_utf16(s: &str) -> Vec<u16> {
    let mut out = Vec::with_capacity(s.len());
    let mut buf = [0u16; 2];
    for c in s.chars() {
        match surrogate_unit(c) {
            Some(unit) => out.push(unit),
            None => out.extend_from_slice(c.encode_utf16(&mut buf)),
        }
    }
    out
}

/// How many UTF-16 units `c` is in jsonata-js: one for a stand-in.
#[inline]
pub(crate) fn len_utf16(c: char) -> usize {
    if surrogate_unit(c).is_some() {
        1
    } else {
        c.len_utf16()
    }
}

/// How many UTF-16 units `s` is in jsonata-js (its `length`).
pub(crate) fn utf16_len(s: &str) -> usize {
    s.chars().map(len_utf16).sum()
}

/// The string for UTF-16 units, each unpaired surrogate as its stand-in
/// (the inverse of [`to_utf16`], apart from joining two halves that make a
/// pair, as JavaScript does).
pub(crate) fn from_utf16(units: &[u16]) -> String {
    char::decode_utf16(units.iter().copied())
        .map(|c| c.unwrap_or_else(|lone| stand_in(u32::from(lone.unpaired_surrogate()))))
        .collect()
}

/// Whether `s` holds a character outside the BMP (astral or a stand-in),
/// which UTF-8 writes in four bytes, the only ones from `0xF0` up.
#[inline]
fn has_non_bmp(s: &str) -> bool {
    s.bytes().any(|b| b >= 0xF0)
}

/// `s` with each astral character written as the stand-ins of its two
/// UTF-16 code units, so that every code unit of the jsonata-js string is
/// one character, for matching a regex by code units (see
/// `crate::js_regex`). [`from_code_units`] undoes it.
pub(crate) fn to_code_units(s: &str) -> Cow<'_, str> {
    if !has_non_bmp(s)
        || !s
            .chars()
            .any(|c| c > '\u{FFFF}' && surrogate_unit(c).is_none())
    {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len() + 8);
    let mut buf = [0u16; 2];
    for c in s.chars() {
        if c > '\u{FFFF}' && surrogate_unit(c).is_none() {
            for unit in c.encode_utf16(&mut buf) {
                out.push(stand_in(u32::from(*unit)));
            }
        } else {
            out.push(c);
        }
    }
    Cow::Owned(out)
}

/// `s` with each stand-in for a high surrogate that is followed by one for
/// a low surrogate joined into the astral character the two encode, as
/// JavaScript reads two such code units.
pub(crate) fn from_code_units(s: &str) -> Cow<'_, str> {
    if !contains_lone_surrogate(s) {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        let high = surrogate_unit(c).filter(|u| (0xD800..0xDC00).contains(u));
        let low = high.and_then(|_| chars.peek().and_then(|&n| surrogate_unit(n)));
        match (high, low) {
            (Some(high), Some(low)) if (0xDC00..0xE000).contains(&low) => {
                chars.next();
                out.extend(char::decode_utf16([high, low]).map(|c| c.expect("a pair")));
            }
            _ => out.push(c),
        }
    }
    Cow::Owned(out)
}

/// JSON text with every stand-in written as a `\udXXX` escape, as
/// `JSON.stringify` writes a lone surrogate. A stand-in only ever occurs
/// inside a JSON string literal, so it can be replaced wherever it is.
pub(crate) fn escape_in_json(json: String) -> String {
    if !contains_lone_surrogate(&json) {
        return json;
    }
    let mut out = String::with_capacity(json.len() + 8);
    for c in json.chars() {
        match surrogate_unit(c) {
            Some(unit) => out.push_str(&format!("\\u{unit:04x}")),
            None => out.push(c),
        }
    }
    out
}

/// `s` with every stand-in as U+FFFD, which is what encoding a lone
/// surrogate as UTF-8 gives in JavaScript (`TextEncoder`, Node's `Buffer`,
/// writing to stdout).
pub fn replace_lone_surrogates(s: &str) -> Cow<'_, str> {
    if !contains_lone_surrogate(s) {
        return Cow::Borrowed(s);
    }
    Cow::Owned(
        s.chars()
            .map(|c| {
                if surrogate_unit(c).is_some() {
                    char::REPLACEMENT_CHARACTER
                } else {
                    c
                }
            })
            .collect(),
    )
}

/// `s` with every stand-in written as `\udXXX`, for error messages, where
/// it would otherwise show as a private use character.
pub fn escape_lone_surrogates(s: &str) -> Cow<'_, str> {
    if !contains_lone_surrogate(s) {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match surrogate_unit(c) {
            Some(unit) => out.push_str(&format!("\\u{unit:04x}")),
            None => out.push(c),
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_surrogate_unit_round_trips() {
        for unit in 0xD800..=0xDFFF_u32 {
            let c = stand_in(unit);
            assert_eq!(surrogate_unit(c), Some(unit as u16));
            assert!(contains_lone_surrogate(&c.to_string()));
        }
    }

    #[test]
    fn detects_only_stand_ins() {
        assert!(!contains_lone_surrogate("plain ascii"));
        assert!(!contains_lone_surrogate("emoji \u{1F600} and é"));
        // Plane 16 private use below the stand-in range also starts with F4 8F.
        assert!(!contains_lone_surrogate("\u{10F7FF}\u{100000}"));
        assert!(contains_lone_surrogate("a\u{10F800}b"));
        assert!(contains_lone_surrogate("\u{10F7FF}\u{10FFFF}"));
    }

    #[test]
    fn utf16_restores_surrogates_and_keeps_pairs() {
        let s = format!("a{}\u{1F600}", stand_in(0xD800));
        assert_eq!(to_utf16(&s), vec![0x61, 0xD800, 0xD83D, 0xDE00]);
    }

    #[test]
    fn utf16_lengths_count_a_stand_in_as_one_unit() {
        let s = format!("a{}\u{1F600}", stand_in(0xDBFF));
        assert_eq!(utf16_len(&s), 4);
        assert_eq!(from_utf16(&to_utf16(&s)), s);
        assert_eq!(from_utf16(&[0xD83D, 0xDE00]), "\u{1F600}");
    }

    #[test]
    fn code_units_split_and_join_astral_characters() {
        let s = format!("a\u{1F600}{}b", stand_in(0xDC00));
        let units = to_code_units(&s);
        assert_eq!(
            units,
            format!(
                "a{}{}{}b",
                stand_in(0xD83D),
                stand_in(0xDE00),
                stand_in(0xDC00)
            )
        );
        assert_eq!(from_code_units(&units), s);
        // Two halves that make a pair are joined, wherever they came from.
        assert_eq!(
            from_code_units(&format!("{}{}", stand_in(0xD83D), stand_in(0xDE00))),
            "\u{1F600}"
        );
        // A low half before a high one is not a pair.
        let reversed = format!("{}{}", stand_in(0xDE00), stand_in(0xD83D));
        assert_eq!(from_code_units(&reversed), reversed);
        assert!(matches!(to_code_units("plain é"), Cow::Borrowed(_)));
        assert!(matches!(from_code_units("plain é"), Cow::Borrowed(_)));
        assert!(has_non_bmp("\u{1F600}") && !has_non_bmp("é\u{FFFF}"));
    }

    #[test]
    fn json_escape_and_replacement() {
        let s = format!("\"x{}\"", stand_in(0xDC00));
        assert_eq!(escape_in_json(s.clone()), "\"x\\udc00\"");
        assert_eq!(replace_lone_surrogates(&s), "\"x\u{FFFD}\"");
        assert_eq!(escape_lone_surrogates(&s), "\"x\\udc00\"");
        assert!(matches!(replace_lone_surrogates("plain"), Cow::Borrowed(_)));
    }
}
