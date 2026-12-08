"""Regex flag translation parity across entry points.

The `m` (multiline) flag was silently dropped by the hand-rolled regex
builders in the `~>` chain-pipe and `$match` paths, while `$split` and
`$replace` translated it correctly via the shared helper — so the same
regex literal behaved differently depending on how it reached the engine.
All four entry points now share `functions::string::build_regex`.
(jsonata-js 2.1.0 accepts only `i` and `m` in regex literals.)
"""

import jsonatapy
import pytest


def ev(src):
    return jsonatapy.compile(src).evaluate({})


def test_match_multiline():
    assert ev('$match("a\nb", /^b/m).match') == "b"


def test_chain_pipe_multiline():
    assert ev('("a\nb" ~> /^b/m).match') == "b"


def test_replace_multiline():
    assert ev('$replace("a\nb", /^b/m, "Z")') == "a\nZ"


def test_combined_flags():
    assert ev('$match("a\nb", /^B/im).match') == "b"


def test_case_insensitive_still_works_everywhere():
    assert ev('$match("AbC", /b/i).match') == "b"
    assert ev('("AbC" ~> /B/i).match') == "b"
    assert ev('$split("aXbXc", /x/i)') == ["a", "b", "c"]


def test_no_flags_unchanged():
    assert ev('$match("a\nb", /^b/)') is None


def test_match_no_match_is_absent_not_null():
    # jsonata-js returns an empty sequence (undefined) when nothing matches
    assert ev('$exists($match("xyz", /abc/))') is False
    assert ev('$count($match("xyz", /abc/))') == 0
    assert ev('$exists($match("abc", /abc/))') is True


def test_look_around_and_backreferences_match_javascript():
    assert ev('$contains("abc123", /[a-z]+(?=\\d)/)') is True
    assert ev('$match("foobar foobaz", /foo(?!bar)\\w+/).match') == "foobaz"
    assert ev('$contains("ab", /(?<=a)b/)') is True
    assert ev('$replace("aa bb cd", /(\\w)\\1/, "<$1>")') == "<a> <b> cd"


def test_empty_classes_match_javascript():
    # `[]` matches nothing and `[^]` matches any character, as in jsonata-js 2.2.2
    assert ev('$contains("Over 2.5", /^[]*-[]/)') is False
    assert ev('$contains("x", /x[]*/)') is True
    assert ev('$contains("a\nb", /a[^]b/)') is True
    assert ev('$replace("a\nb", /[^]/, "-")') == "---"
    assert ev('$split("a\nb", /[^]/)') == ["", "", "", ""]


def test_javascript_regex_grammar():
    # Expected values from jsonata-js 2.3.1
    assert ev('$contains("a\\rbb", /a.bb/)') is False
    assert ev('$match("a{,2}", /a{,2}/).match') == "a{,2}"
    assert ev('$match("a-b.c@x", /[\\w-.]+(?=@)/).match') == "a-b.c"
    assert ev('$contains("a", /\\h/)') is False
    assert ev('$replace("ab", /(?<=\\Ka)b|a/, "X")') == "Xb"
    assert ev('$match("b", /(a)?\\1b/).match') == "b"
    assert ev('$split("a,b,,c", /,/, 2)') == ["a", "b"]


@pytest.mark.parametrize(
    "expr",
    [
        '$contains("aab", /(?>a+)b/)',
        '$contains("aa", /a++/)',
        '$split("abc", /x*/)',
    ],
)
def test_javascript_regex_errors(expr):
    with pytest.raises(ValueError):
        ev(expr)
