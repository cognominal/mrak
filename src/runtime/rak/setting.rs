//! mrak: rak's shell runtime, prepended to the rak units that use it
//! (ADR mrak-0004).
//!
//! rak's setting holds the run-time side of its shell syntax (redirection,
//! loads, commands, the formatter, tables) as Raku source, in the `Rak*.rakumod`
//! files of `src/core.c/Rakudo/Internals/`. `make mrak-sync-rak-tests` copies
//! them, verbatim, into `src/runtime/rak/setting/`, from the commit the rak tests
//! come from. mrak parses them once per process, as Raku, and prepends them to a
//! unit that calls into them: one the rak parser gave a runtime call
//! ([`crate::parser::rak::take_runtime_used`]), or one that names a `RAK-…`
//! routine itself (an `EVAL`'d tree).

use crate::ast::Stmt;
use crate::runtime::Interpreter;
use crate::runtime::source_code_text::CodeText;

/// rak's runtime files, in the order of rak's `core_sources`
/// (`setting/ORDER`, checked by a test below).
const SETTING_FILES: [(&str, &str); 5] = [
    (
        "RakFormat.rakumod",
        include_str!("setting/RakFormat.rakumod"),
    ),
    ("RakTable.rakumod", include_str!("setting/RakTable.rakumod")),
    ("RakYAML.rakumod", include_str!("setting/RakYAML.rakumod")),
    ("RakTOML.rakumod", include_str!("setting/RakTOML.rakumod")),
    (
        "RakCatalog.rakumod",
        include_str!("setting/RakCatalog.rakumod"),
    ),
];

/// The setting's statements, parsed once per process.
// Cost: O(n) on the first call, n = size of the setting's source; O(1) after.
fn setting_stmts() -> &'static [Stmt] {
    use std::sync::OnceLock;
    static STMTS: OnceLock<Vec<Stmt>> = OnceLock::new();
    STMTS.get_or_init(|| {
        let source: String = SETTING_FILES
            .iter()
            .map(|(_, text)| *text)
            .collect::<Vec<_>>()
            .join("\n");
        // The setting is Raku, whatever the unit that asks for it is.
        let _raku = crate::parser::rak::UnitModeGuard::enter(false);
        match crate::runtime::prelude_source::parse_prelude_source(&source) {
            Ok((stmts, _)) => stmts,
            // A setting that does not parse is a bug in mrak, not in the program.
            Err(e) => panic!("mrak: rak's runtime does not parse: {e:?}"),
        }
    })
}

impl Interpreter {
    /// Whether rak's runtime setting is already live and visible in this interpreter.
    // Cost: O(1).
    pub(in crate::runtime) fn rak_setting_loaded(&self) -> bool {
        self.resolve_function("RAK-RUN-COMMAND").is_some()
            && self.env.contains_key("Rakudo::Internals::RakCatalog")
            && !self
                .types
                .suppressed_names
                .contains("Rakudo::Internals::RakCatalog")
    }

    /// Prepend rak's runtime to `stmts` when the unit uses it: the rak parser
    /// emitted a runtime call since the last unit, or `code` names a `RAK-…`
    /// routine. Returns whether the setting was prepended.
    // Cost: O(n), n = size of the unit's text view, plus one clone of the
    // setting's statements when it is prepended.
    pub(in crate::runtime) fn inject_rak_setting(
        &self,
        code: &CodeText<'_>,
        stmts: &mut Vec<Stmt>,
    ) -> bool {
        // Always take the flag, so it never leaks into the next unit.
        let emitted = crate::parser::rak::take_runtime_used();
        if self.rak_setting_loaded() || (!emitted && !code.contains("RAK-")) {
            return false;
        }
        let mut combined = setting_stmts().to_vec();
        combined.append(stmts);
        *stmts = combined;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::SETTING_FILES;

    #[test]
    fn setting_files_follow_rak_core_sources_order() {
        let order: Vec<&str> = include_str!("setting/ORDER").lines().collect();
        let ours: Vec<&str> = SETTING_FILES.iter().map(|(name, _)| *name).collect();
        assert_eq!(
            ours, order,
            "re-run make mrak-sync-rak-tests and update SETTING_FILES"
        );
    }
}
