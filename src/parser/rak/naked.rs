//! mrak: naked strings and their juxtaposition, as in rak's grammar
//! (`term:sym<rak-string>` and `infix:sym<rak-juxt>` in rak's `src/Rak/Grammar.nqp`).
//!
//! - A naked word is an identifier, not glued to `(`, that names nothing known
//!   at that point of the file: `say foo` prints `foo`.
//! - A naked word after horizontal whitespace, on the same line, following a
//!   finished term, is one more comma-separated item: `f foo bar` is
//!   `f foo, bar`. Only a naked word starts a juxtaposed item, so `f foo 42`
//!   stays an error and a word infix (`toto eq toto`) wins.
//!
//! - `tr` / `TR` is a naked word unless a quote delimiter is glued to it
//!   (`tr/a/b/`, rak's `rak-tr-quote`), and `y` only before a word: `y;` is
//!   Perl's `y///`, which rak rejects (its `quote:sym<y>`).
//!
//! Escapes, interpolation and globbing in naked strings are not yet supported:
//! rak plans them without a settled rule (rak-plans/features/naked-strings.md).

use crate::ast::Expr;
use crate::parser::helpers::{is_raku_identifier_continue, is_raku_identifier_start};
use crate::value::Value;

use super::core_names;

/// The length of the Raku identifier `input` starts with: word characters,
/// with an inner `-` or `'` followed by an identifier start, never `::`.
// Cost: O(w), w = length of the identifier.
pub(super) fn identifier_len(input: &str) -> Option<usize> {
    let mut chars = input.char_indices().peekable();
    let (_, first) = chars.next()?;
    if !is_raku_identifier_start(first) {
        return None;
    }
    let mut end = first.len_utf8();
    while let Some((i, c)) = chars.next() {
        if is_raku_identifier_continue(c) {
            end = i + c.len_utf8();
        } else if matches!(c, '-' | '\'')
            && chars
                .peek()
                .is_some_and(|&(_, next)| is_raku_identifier_start(next))
        {
            continue;
        } else {
            break;
        }
    }
    Some(end)
}

/// Whether `name` is known at this point of the file: a symbol the unit has
/// declared or imported so far, a routine or symbol of the setting, or a word
/// of the grammar. rak asks `is-identifier-known` without `:exact`.
// Cost: O(s + log n), s = depth of the parse scope stack, n = setting names.
pub(super) fn is_known(name: &str) -> bool {
    use crate::parser::stmt::simple as decl;
    core_names::contains(name)
        || crate::builtin_functions::is_builtin_function(name)
        || decl::is_declared_symbol_name(name)
        || crate::parser::is_imported_function(name)
        || decl::is_declared_loop_label(name)
}

/// The length of the naked word `input` starts with, if it starts with one.
// Cost: O(w + s + log n), as identifier_len and is_known.
fn naked_word_len(input: &str) -> Option<usize> {
    let len = identifier_len(input)?;
    let after = &input[len..];
    // Glued `(` calls; `::` continues a package name; a fat arrow makes a pair
    // key, which the pair term reads.
    if after.starts_with('(') || after.starts_with("::") || after.trim_start().starts_with("=>") {
        return None;
    }
    if !quote_word_is_naked(&input[..len], after) {
        return None;
    }
    (!is_known(&input[..len])).then_some(len)
}

/// Whether `after`, the text glued to a `tr` or `TR`, makes it a
/// transliteration (rak's `rak-tr-quote`), or an adverbed one (`tr:d/a//`),
/// which mutsu reads too. Anything else leaves a naked word.
// Cost: O(1).
pub(crate) fn tr_quote_follows(after: &str) -> bool {
    after.starts_with(['/', '!', '|', '#', ',', '{', '[', ':'])
}

/// Whether the quote word `word`, followed by `after`, is a naked word: `tr`
/// and `TR` unless glued to a delimiter rak reads as a transliteration, `y`
/// when a word follows. Any other word passes.
// Cost: O(g), g = length of the horizontal whitespace after `y`.
fn quote_word_is_naked(word: &str, after: &str) -> bool {
    match word {
        "tr" | "TR" => !tr_quote_follows(after),
        "y" => after
            .trim_start_matches([' ', '\t'])
            .starts_with(|c: char| c == '_' || c.is_alphanumeric()),
        _ => true,
    }
}

/// In rak mode, the naked string `input` starts with, as a `Str` literal.
// Cost: O(w + s + log n), as naked_word_len.
pub(crate) fn naked_string_term(input: &str) -> Option<(&str, Expr)> {
    if !super::is_rak_mode() {
        return None;
    }
    let len = naked_word_len(input)?;
    let word = Value::str(input[..len].to_string());
    Some((&input[len..], Expr::Literal(word)))
}

/// In rak mode, whether a juxtaposed item starts at `after_ws`, the remainder
/// once the whitespace after a finished term is skipped; `before_ws` is the
/// remainder with that whitespace. The whitespace must be horizontal.
// Cost: O(g + w + s + log n), g = length of the whitespace.
pub(crate) fn juxtaposed(before_ws: &str, after_ws: &str) -> bool {
    if !super::is_rak_mode() || before_ws.len() == after_ws.len() {
        return false;
    }
    let gap = &before_ws[..before_ws.len() - after_ws.len()];
    if !gap.chars().all(|c| c == ' ' || c == '\t') {
        return false;
    }
    // A word infix is longer than the zero-width juxtaposition, so it wins.
    naked_word_len(after_ws)
        .is_some_and(|len| !crate::parser::primary::ident::is_infix_word_op(&after_ws[..len]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_take_inner_hyphens_and_apostrophes() {
        assert_eq!(identifier_len("count-positionals foo"), Some(17));
        assert_eq!(identifier_len("don't"), Some(5));
        assert_eq!(identifier_len("foo- bar"), Some(3));
        assert_eq!(identifier_len("foo::Bar"), Some(3));
        assert_eq!(identifier_len("log123"), Some(6));
        assert_eq!(identifier_len("1abc"), None);
    }

    #[test]
    fn setting_names_and_grammar_words_are_known() {
        for name in [
            "say", "elems", "Int", "True", "now", "pi", "self", "if", "my",
        ] {
            assert!(is_known(name), "{name}");
        }
        for name in ["foo", "toto", "things", "log123"] {
            assert!(!is_known(name), "{name}");
        }
    }

    #[test]
    fn a_word_glued_to_a_paren_or_before_a_fat_arrow_is_no_naked_word() {
        assert_eq!(naked_word_len("foo bar"), Some(3));
        assert_eq!(naked_word_len("foo(1)"), None);
        assert_eq!(naked_word_len("foo => 1"), None);
        assert_eq!(naked_word_len("Foo::Bar"), None);
        assert_eq!(naked_word_len("say foo"), None);
    }

    #[test]
    fn tr_and_y_are_naked_words_unless_they_quote() {
        assert_eq!(naked_word_len("tr;"), Some(2));
        assert_eq!(naked_word_len("tr z"), Some(2));
        assert_eq!(naked_word_len("TR"), Some(2));
        assert_eq!(naked_word_len("tr/a/b/"), None);
        assert_eq!(naked_word_len("tr, 1"), None);
        assert_eq!(naked_word_len("TR{a}{b}"), None);
        assert_eq!(naked_word_len("y z"), Some(1));
        assert_eq!(naked_word_len("y;"), None);
        assert_eq!(naked_word_len("y/a/b/"), None);
        assert_eq!(naked_word_len("s z"), None);
    }

    #[test]
    fn juxtaposition_needs_horizontal_whitespace_and_rak_mode() {
        let _rak = super::super::UnitModeGuard::enter(true);
        let at = |s: &str| juxtaposed(s, s.trim_start());
        assert!(at(" bar)"));
        assert!(at("\tbar"));
        assert!(!at("bar"));
        assert!(!at("\nbar"));
        assert!(!at(" eq toto"));
        assert!(!at(" 42"));
        let _raku = super::super::UnitModeGuard::enter(false);
        assert!(!at(" bar"));
    }
}
