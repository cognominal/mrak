//! mrak: dotty subscripts, as in rak's grammar (`dotty-numeric-index`,
//! `dotty-name-sugar`, `dotty-quote-sugar`, `dotty-indirect-call-obs`,
//! `term:sym<dotty>` and `term:sym<rak-topic-method>` in rak's
//! `src/Rak/Grammar.nqp`; rak-plans/SUBSCRIPT-OPERATOR.md).
//!
//! In rak mode `.` subscripts and `->` calls:
//!
//! - `.1` is `[1]`, `.name` is `<name>`, `.'k'` is `{'k'}`, `."k"` is
//!   `{"k"}`, `.~k` is `{~k}` and `.#i` is `[#i]`; `.name(args)`,
//!   `.name: args` and `."name"(args)` stay method calls;
//! - `.$var`, `.@var` and `.&f` are errors that name the `->` spelling;
//! - with no term before it, a dotty subscript applies to `$_` (`.a`, `.1`), and
//!   so does `->name` (`->elems`), unless what follows the word can only start
//!   a pointy block's signature (`->Int $x { }`).

use crate::ast::{Expr, IndexSpelling};
use crate::parser::parse_result::{PError, PResult};
use crate::value::Value;

use super::naked::identifier_len;
use super::sigils::RakSigil;

/// A dotty subscript's key, to apply to the term before it.
pub(crate) struct DottyIndex {
    index: Expr,
    positional: bool,
    spelling: IndexSpelling,
}

impl DottyIndex {
    /// `target` subscripted by this key.
    // Cost: O(1).
    pub(crate) fn apply(self, target: Expr) -> Expr {
        Expr::Index {
            target: Box::new(target),
            index: Box::new(self.index),
            is_positional: self.positional,
            spelling: self.spelling,
        }
    }
}

/// The dotty subscript `input` starts with, in rak mode: `Ok(None)` when there
/// is none, an error for Raku's indirect method call `.$var`. `topic` is true
/// when no term precedes the dot, which only changes the error's advice.
// Cost: O(k), k = length of the subscript.
pub(crate) fn dotty_subscript(
    input: &str,
    topic: bool,
) -> Result<Option<(&str, DottyIndex)>, PError> {
    if !super::is_rak_mode() {
        return Ok(None);
    }
    let Some(r) = input.strip_prefix('.') else {
        return Ok(None);
    };
    let digits = r.len() - r.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if digits > 0 {
        let n = r[..digits]
            .parse::<i64>()
            .map_err(|_| PError::fatal(format!("Index .{} is too large", &r[..digits])))?;
        let index = Expr::Literal(Value::int(n));
        return Ok(Some((&r[digits..], positional(index))));
    }
    if let Some((after, sigil, name)) = super::sigils::sigil_var(r) {
        let index = Expr::Var(name);
        return Ok(Some(match sigil {
            RakSigil::Int => (after, positional(index)),
            RakSigil::Str => (after, keyed(index, IndexSpelling::Subscript)),
        }));
    }
    if let Some(len) = identifier_len(r) {
        let after = &r[len..];
        if after.starts_with(['(', '\\']) || after.starts_with(": ") || after.starts_with(":\t") {
            return Ok(None);
        }
        let index = Expr::Literal(Value::str(r[..len].to_string()));
        return Ok(Some((after, keyed(index, IndexSpelling::Angle))));
    }
    if r.starts_with(['\'', '"']) {
        let (after, index) = crate::parser::primary::primary(r)?;
        if after.starts_with(['(', '\\']) || after.starts_with(".(") {
            return Ok(None);
        }
        return Ok(Some((after, keyed(index, IndexSpelling::Subscript))));
    }
    if let Some(var) = indirect_call_var(r) {
        return Err(indirect_call_error(var, topic));
    }
    Ok(None)
}

/// A leading dotty with no term before it, applied to `$_`: the subscript
/// (`.a`, `.1`, `."k"`), or no text at all before a `->name` method call, which
/// the postfix loop then parses on `$_`. `None` when there is none, so a parse
/// that is no rak topic subscript reports its own error.
// Cost: O(k), k = length of the subscript.
pub(crate) fn topic_dotty(input: &str) -> Option<PResult<'_, Expr>> {
    let topic = || Expr::Var("_".to_string());
    match dotty_subscript(input, true) {
        Err(err) => Some(Err(err)),
        Ok(Some((r, index))) => Some(Ok((r, index.apply(topic())))),
        Ok(None) if topic_arrow_len(input) > 0 => Some(Ok((input, topic()))),
        Ok(None) => None,
    }
}

/// The length of the `->` that, with no term before it, calls a method on `$_`
/// (`->elems`), or 0: not in rak mode, no identifier after the arrow, or a
/// word followed by what can only start a pointy block's signature or body
/// (`->Int $x { }`, `->Foo { }`).
// Cost: O(w), w = length of the qualified word.
pub(crate) fn topic_arrow_len(input: &str) -> usize {
    if !super::is_rak_mode() {
        return 0;
    }
    let Some(mut r) = input.strip_prefix("->") else {
        return 0;
    };
    let Some(len) = identifier_len(r) else {
        return 0;
    };
    r = &r[len..];
    while let Some(len) = r.strip_prefix("::").and_then(identifier_len) {
        r = &r[2 + len..];
    }
    let r = r.trim_start();
    let starts_signature = r.starts_with(['$', '@', '%', '&', '~', '{', '*', '\\', ':'])
        || r.strip_prefix('|')
            .is_some_and(|s| !s.is_empty() && !s.starts_with(char::is_whitespace))
        || r.strip_prefix('#')
            .is_some_and(|s| !s.is_empty() && !s.starts_with(char::is_whitespace));
    if starts_signature { 0 } else { 2 }
}

/// rak's error for `->[`, `->{` and `->(` after a term, which stay obsolete
/// Perl dereferencers in rak mode; `None` outside rak mode or before anything
/// else.
// Cost: O(1).
pub(crate) fn bracket_arrow_error(input: &str) -> Option<PError> {
    if !super::is_rak_mode() {
        return None;
    }
    let (pair, advice) = match input.strip_prefix("->")?.chars().next()? {
        '[' => ("[]", ""),
        '{' => ("{}", ", or whitespace to delimit a pointy block"),
        '(' => ("()", ", or whitespace to delimit a pointy block"),
        _ => return None,
    };
    Some(PError::obsolete(
        &format!("->{pair} as postfix dereferencer"),
        &format!(".{pair} to deref{advice}"),
    ))
}

// Cost: O(1).
fn positional(index: Expr) -> DottyIndex {
    DottyIndex {
        index,
        positional: true,
        spelling: IndexSpelling::Subscript,
    }
}

// Cost: O(1).
fn keyed(index: Expr, spelling: IndexSpelling) -> DottyIndex {
    DottyIndex {
        index,
        positional: false,
        spelling,
    }
}

/// The `$var` / `@var` / `&f` of a `.$var` indirect method call.
// Cost: O(w), w = length of the variable name.
fn indirect_call_var(input: &str) -> Option<&str> {
    let sigiled = input.strip_prefix(['$', '@', '&'])?;
    let len = identifier_len(sigiled)?;
    Some(&input[..1 + len])
}

/// rak's `dotty-indirect-call-obs` error.
// Cost: O(w), w = length of `var`.
fn indirect_call_error(var: &str, topic: bool) -> PError {
    let arrow = if topic { "$_->" } else { "->" };
    let subscript = if var.starts_with('$') {
        format!(", or '.\"{var}\"' to subscript by it")
    } else {
        String::new()
    };
    PError::fatal(format!(
        "In rak, '.{var}' is not an indirect method call: use '{arrow}{var}' to call it{subscript}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::rak::UnitModeGuard;

    fn rest_after(input: &str) -> Option<&str> {
        dotty_subscript(input, false).unwrap().map(|(r, _)| r)
    }

    #[test]
    fn subscripts_only_in_rak_mode() {
        let _raku = UnitModeGuard::enter(false);
        assert!(rest_after(".1").is_none());
        assert!(rest_after(".name").is_none());
        assert_eq!(topic_arrow_len("->elems"), 0);
    }

    #[test]
    fn digits_names_and_quotes_are_subscripts() {
        let _rak = UnitModeGuard::enter(true);
        assert_eq!(rest_after(".12.3"), Some(".3"));
        assert_eq!(rest_after(".name-x = 1"), Some(" = 1"));
        assert_eq!(rest_after(".'k'.x"), Some(".x"));
        assert_eq!(rest_after(".~k.#i = 1"), Some(".#i = 1"));
        assert_eq!(rest_after(".#i.x"), Some(".x"));
    }

    #[test]
    fn calls_stay_method_calls() {
        let _rak = UnitModeGuard::enter(true);
        assert!(rest_after(".name()").is_none());
        assert!(rest_after(".name: 1").is_none());
        assert!(rest_after(".\"name\"(1)").is_none());
        assert!(rest_after(".^name").is_none());
        assert!(rest_after("..5").is_none());
    }

    #[test]
    fn indirect_calls_are_errors() {
        let _rak = UnitModeGuard::enter(true);
        assert!(dotty_subscript(".$key", false).is_err());
        assert!(dotty_subscript(".&f", true).is_err());
    }

    #[test]
    fn a_leading_arrow_calls_unless_a_signature_follows() {
        let _rak = UnitModeGuard::enter(true);
        assert_eq!(topic_arrow_len("->elems"), 2);
        assert_eq!(topic_arrow_len("->keys->sort"), 2);
        assert_eq!(topic_arrow_len("->elems # c"), 2);
        assert_eq!(topic_arrow_len("->Int $x { }"), 0);
        assert_eq!(topic_arrow_len("->Foo::Bar { }"), 0);
        assert_eq!(topic_arrow_len("->$x { }"), 0);
    }
}
