//! mrak: rak names that the layers below the parser need too. They live here,
//! not in `src/parser/rak/`, so that `opcode` can use them without naming the
//! parser (`make check-layer-deps`). The parser re-exports them.

/// The attribute a twigil-less attribute declaration names: `has #x` and
/// `has ~s` declare the attributes `x` and `s` (reached as `#!x`, `~!s`),
/// aliased in the class by the scalars `#x` and `#~s` that `name` spells
/// (`parser::rak::sigil_var_name`). Any other name is its own attribute
/// (`has $x`). No Raku attribute name starts with `#`, so this needs no
/// rak-mode check.
// Cost: O(1).
pub(crate) fn alias_attribute_name(name: &str) -> &str {
    match name.strip_prefix('#') {
        Some(rest) => rest.strip_prefix('~').unwrap_or(rest),
        None => name,
    }
}

#[cfg(test)]
mod tests {
    use super::alias_attribute_name;

    #[test]
    fn rak_alias_names_their_attribute() {
        assert_eq!(alias_attribute_name("#x"), "x");
        assert_eq!(alias_attribute_name("#~s"), "s");
        assert_eq!(alias_attribute_name("x"), "x");
    }
}
