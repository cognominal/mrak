//! mrak: rak's new sigils `~` (native `str`) and `#` (native `int`), as in rak's
//! `rak-plans/features/sigils.md` and tests 002, 003 and 017.
//!
//! In rak mode a `~` or `#` touching an identifier is a sigil: `~name` and `#name`
//! are scalars whose type the sigil fixes, so `my ~s` is `my str $s` and
//! `my #n` is `my int $n`, and a written type is an error. A `#` followed by a
//! space, or by anything that starts no identifier, still opens a comment, and
//! `~` followed by anything else is still the stringify prefix.
//!
//! Such a variable is an ordinary scalar under a name no Raku source can spell
//! ([`sigil_var_name`]), so nothing past the parser knows about these sigils.

use crate::ast::Expr;
use crate::parser::parse_result::{PError, PResult};

use super::naked::identifier_len;

/// A rak sigil: what it stores.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RakSigil {
    /// `~name`: a native `str`.
    Str,
    /// `#name`: a native `int`.
    Int,
}

impl RakSigil {
    /// The native type the sigil fixes.
    // Cost: O(1).
    pub(crate) fn native_type(self) -> &'static str {
        match self {
            Self::Str => "str",
            Self::Int => "int",
        }
    }

    // Cost: O(1).
    fn glyph(self) -> char {
        match self {
            Self::Str => '~',
            Self::Int => '#',
        }
    }
}

/// The rak-sigiled variable `input` starts with, in rak mode: the text after
/// its name, its sigil and its scalar name ([`sigil_var_name`]).
// Cost: O(w), w = length of the name.
pub(crate) fn sigil_var(input: &str) -> Option<(&str, RakSigil, String)> {
    if !super::is_rak_mode() {
        return None;
    }
    let sigil = match input.as_bytes().first()? {
        b'~' => RakSigil::Str,
        b'#' => RakSigil::Int,
        _ => return None,
    };
    let len = identifier_len(&input[1..])?;
    let name = &input[1..1 + len];
    Some((&input[1 + len..], sigil, sigil_var_name(sigil, name)))
}

/// Whether `input` starts with a rak-sigiled variable: a `#` that opens no
/// comment, or a `~` that is no stringify prefix.
// Cost: O(w), w = length of the name.
pub(crate) fn starts_sigil_var(input: &str) -> bool {
    sigil_var(input).is_some()
}

/// The scalar a rak-sigiled variable is stored in: `#n` is `#n` and `~s` is
/// `#~s`. A scalar's name in the AST has no `$`, and no Raku source declares
/// or reads a `$#…` scalar, so these never meet a Raku variable, not even a
/// `$~twigil` one.
// Cost: O(w), w = length of `name`.
pub(crate) fn sigil_var_name(sigil: RakSigil, name: &str) -> String {
    match sigil {
        RakSigil::Int => format!("#{name}"),
        RakSigil::Str => format!("#~{name}"),
    }
}

/// How a variable's source spelling reads in a message: `$#n` is `#n` and
/// `$#~s` is `~s`, the scalars [`sigil_var_name`] stores those in; anything
/// else is unchanged. No Raku source spells a `$#…` scalar, so this needs no
/// rak-mode check.
// Cost: O(w), w = length of `symbol`.
pub(crate) fn display_symbol(symbol: &str) -> std::borrow::Cow<'_, str> {
    match symbol.strip_prefix("$#") {
        Some(rest) => match rest.strip_prefix('~') {
            Some(name) => format!("~{name}").into(),
            None => format!("#{rest}").into(),
        },
        None => symbol.into(),
    }
}

/// The sigil and twigil of a rak-sigiled attribute `input` starts with, in rak
/// mode (`#.x`, `#!x`, `~.x`, `~!x`), and the text after the sigil.
// Cost: O(w), w = length of the name.
fn sigil_twigil(input: &str) -> Option<(&str, RakSigil, char)> {
    if !super::is_rak_mode() {
        return None;
    }
    let sigil = match input.as_bytes().first()? {
        b'~' => RakSigil::Str,
        b'#' => RakSigil::Int,
        _ => return None,
    };
    let twigil = match input.as_bytes().get(1)? {
        b'.' => '.',
        b'!' => '!',
        _ => return None,
    };
    identifier_len(&input[2..])?;
    // A `#!` or `#.` in a line's first column opens a comment, as does a
    // shebang (`#!mrak`); indented, it is an attribute (`#!count += 1`).
    if sigil == RakSigil::Int && crate::parser::primary::starts_source_line(input) {
        return None;
    }
    Some((&input[1..], sigil, twigil))
}

/// A rak-sigiled attribute read as a term: `#!x` and `~!x` are `$!x`, and
/// `#.x` is `$.x`. `~.x` stays the stringified topic subscript `~(.x)`, so
/// the `~` accessor call is spelled `self->x`.
// Cost: O(w), w = length of the name.
fn sigil_attribute_term(input: &str) -> Option<(&str, Expr)> {
    let (rest, sigil, twigil) = sigil_twigil(input)?;
    if sigil == RakSigil::Str && twigil == '.' {
        return None;
    }
    let len = identifier_len(&rest[1..])?;
    let name = &rest[1..1 + len];
    Some((&rest[1 + len..], Expr::Var(format!("{twigil}{name}"))))
}

/// Whether `input` starts with a rak-sigiled term: a variable
/// ([`starts_sigil_var`]) or an attribute ([`sigil_attribute_term`]).
// Cost: O(w), w = length of the name.
pub(crate) fn starts_sigil_term(input: &str) -> bool {
    starts_sigil_var(input) || sigil_attribute_term(input).is_some()
}

/// A rak-sigiled variable or attribute as a term.
// Cost: O(w), w = length of the name.
pub(crate) fn sigil_var_term(input: &str) -> Option<PResult<'_, Expr>> {
    if let Some((rest, expr)) = sigil_attribute_term(input) {
        return Some(Ok((rest, expr)));
    }
    let (rest, _, name) = sigil_var(input)?;
    Some(Ok((rest, Expr::Var(name))))
}

/// A rak-sigiled attribute after `has`: `has #.x` is `has int $.x` and
/// `has ~!s` is `has str $!s`, so the attribute is an ordinary scalar one
/// named `x` with the usual accessor and constructor key. Without a twigil,
/// `has #x` is `has int $x`: a private attribute read through the alias `#x`,
/// so it is named after the scalar `#x` is stored in ([`sigil_var_name`]).
/// Gives the text after the sigil, where the twigil (if any) and the name
/// are still to parse, the native type, and the prefix that names an alias
/// attribute. A written type is an error, as on `my`.
// Cost: O(w), w = length of the name.
pub(crate) fn sigil_attribute<'a>(
    input: &'a str,
    written_type: Option<&str>,
) -> Option<Result<(&'a str, &'static str, &'static str), PError>> {
    let (rest, sigil, prefix) = match sigil_twigil(input) {
        Some((rest, sigil, _)) => (rest, sigil, ""),
        None => {
            let (_, sigil, _) = sigil_var(input)?;
            let prefix = match sigil {
                RakSigil::Int => "#",
                RakSigil::Str => "#~",
            };
            (&input[1..], sigil, prefix)
        }
    };
    if let Some(ty) = written_type {
        return Some(Err(typed_sigil_error(sigil, ty)));
    }
    Some(Ok((rest, sigil.native_type(), prefix)))
}

/// Whether `input` starts with a rak-sigiled attribute declaration.
// Cost: O(w), w = length of the name.
pub(crate) fn starts_sigil_attribute(input: &str) -> bool {
    sigil_twigil(input).is_some() || starts_sigil_var(input)
}

/// The declaration of a rak-sigiled variable after `my` (or a parameter):
/// the text after it, its scalar name and its native type. A written type
/// is an error, since the sigil is the type.
// Cost: O(w), w = length of the name.
pub(crate) fn sigil_declaration<'a>(
    input: &'a str,
    written_type: Option<&str>,
) -> Option<Result<(&'a str, String, &'static str), PError>> {
    let (rest, sigil, name) = sigil_var(input)?;
    if let Some(ty) = written_type {
        return Some(Err(typed_sigil_error(sigil, ty)));
    }
    Some(Ok((rest, name, sigil.native_type())))
}

/// The error for a type written on a rak-sigiled variable.
// Cost: O(t), t = length of `ty`.
fn typed_sigil_error(sigil: RakSigil, ty: &str) -> PError {
    PError::fatal(format!(
        "A '{}'-sigiled variable is a native {}: it takes no type, not even '{ty}'",
        sigil.glyph(),
        sigil.native_type()
    ))
}

/// The error for a trait (`is Str`, `of Str`) that types the rak-sigiled
/// scalar `name`.
// Cost: O(t), t = length of `ty`.
pub(crate) fn retyped_sigil_var_error(name: &str, ty: &str) -> PError {
    typed_sigil_error(sigil_of_var_name(name).unwrap_or(RakSigil::Int), ty)
}

/// The sigil of a scalar name made by [`sigil_var_name`].
// Cost: O(1).
pub(crate) fn sigil_of_var_name(name: &str) -> Option<RakSigil> {
    let rest = name.strip_prefix('#')?;
    Some(if rest.starts_with('~') {
        RakSigil::Str
    } else {
        RakSigil::Int
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::rak::UnitModeGuard;

    #[test]
    fn sigils_only_in_rak_mode() {
        let _raku = UnitModeGuard::enter(false);
        assert!(!starts_sigil_var("#n"));
        assert!(!starts_sigil_var("~s"));
    }

    #[test]
    fn a_sigil_touches_an_identifier() {
        let _rak = UnitModeGuard::enter(true);
        let (rest, sigil, name) = sigil_var("#count + 1").unwrap();
        assert_eq!(
            (rest, sigil, name.as_str()),
            (" + 1", RakSigil::Int, "#count")
        );
        let (rest, sigil, name) = sigil_var("~s.chars").unwrap();
        assert_eq!(
            (rest, sigil, name.as_str()),
            (".chars", RakSigil::Str, "#~s")
        );
        for text in [
            "# comment",
            "#----",
            "#|doc",
            "#`(x)",
            "~ s",
            "~$x",
            "~.succ",
            "~~",
            "~42",
        ] {
            assert!(!starts_sigil_var(text), "{text}");
        }
    }

    #[test]
    fn messages_spell_the_rak_sigil() {
        assert_eq!(display_symbol("$#n"), "#n");
        assert_eq!(display_symbol("$#~s"), "~s");
        assert_eq!(display_symbol("$x"), "$x");
        assert_eq!(display_symbol("@#"), "@#");
    }

    #[test]
    fn the_stored_name_gives_back_the_sigil() {
        assert_eq!(sigil_of_var_name("#n"), Some(RakSigil::Int));
        assert_eq!(sigil_of_var_name("#~s"), Some(RakSigil::Str));
        assert_eq!(sigil_of_var_name("~MAIN"), None);
    }
}
