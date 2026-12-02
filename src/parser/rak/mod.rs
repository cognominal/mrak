//! mrak: the rak mode gate (ADR mrak-0003).
//!
//! Every rak feature asks [`is_rak_mode`] and nothing else, as in rak's own ADR
//! 0001 ("one gate for all rak features"). The answer is decided once per
//! compilation unit, by [`unit_mode`], and held for the span of that unit's parse
//! by a [`UnitModeGuard`]:
//!
//! - a `.rak` script or `.rakmod` module is in rak mode;
//! - any other file, module or main program (`.raku`, `.rakumod`, a `.t` test),
//!   is plain Raku, so a rak program loads ecosystem modules unchanged;
//! - a program with no file (`-e`, STDIN, the REPL) is in rak mode when the
//!   `mrak` binary runs it or `MRAK_MODE=1` is set;
//! - an `EVAL` is rak when the unit that calls it is a rak file, Raku when that
//!   unit is a module, and otherwise follows the `mrak` binary and `MRAK_MODE`
//!   ([`eval_mode`]), so a `.t` file EVALs rak code under `mrak`.
//!
//! These are rak's rules (`comp-unit-prologue` in rak's `src/Rak/Actions.nqp`).
//! A nested parse that is no compilation unit (a regex code block) keeps the
//! mode in force.

mod command;
mod core_names;
mod dotty;
mod naked;
mod pipeline;
mod redirect;
mod sigils;
mod tlds;

pub(crate) use crate::ast::rak_names::alias_attribute_name;
pub(crate) use command::{
    command_in_parens, command_statement, pop_alias_scope, push_alias_scope,
    register_rak_sub_traits, reset_alias_scopes, status_var, topical_topic_param,
};
pub(crate) use dotty::{bracket_arrow_error, dotty_subscript, topic_dotty};
pub(crate) use naked::{juxtaposed, naked_string_term, tr_quote_follows};
pub(crate) use pipeline::{format_term, pipeline_in_parens, pipeline_statement};
pub(crate) use redirect::{
    statement_end as redirection_statement_end, statement_start as redirection_statement_start,
};
pub(crate) use sigils::{
    display_symbol, retyped_sigil_var_error, sigil_attribute, sigil_declaration, sigil_var_term,
    starts_sigil_attribute, starts_sigil_term, starts_sigil_var,
};

use std::cell::Cell;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    /// Whether the compilation unit being parsed on this thread is rak.
    static RAK_MODE: Cell<bool> = const { Cell::new(false) };
    /// Whether the rak parser emitted a call into rak's runtime (the setting)
    /// since the last [`take_runtime_used`].
    static RUNTIME_USED: Cell<bool> = const { Cell::new(false) };
    /// Whether the parser is currently inside a rak pipeline stage where bare `|`
    /// terminates the stage instead of being a junction error.
    static IN_PIPE: Cell<bool> = const { Cell::new(false) };
}

/// Whether the parser is inside a rak pipeline stage.
// Cost: O(1).
pub(crate) fn in_pipe() -> bool {
    IN_PIPE.with(Cell::get)
}

/// RAII guard for [`IN_PIPE`].
pub(crate) struct PipeGuard {
    prev: bool,
}

impl PipeGuard {
    // Cost: O(1).
    pub(crate) fn enter(in_pipe: bool) -> Self {
        let prev = IN_PIPE.with(|p| p.replace(in_pipe));
        Self { prev }
    }
}

impl Drop for PipeGuard {
    // Cost: O(1).
    fn drop(&mut self) {
        IN_PIPE.with(|p| p.set(self.prev));
    }
}

/// Note that the unit being parsed calls into rak's runtime.
// Cost: O(1).
fn note_runtime_used() {
    RUNTIME_USED.with(|u| u.set(true));
}

/// Whether a runtime call was emitted since the last call, which clears it:
/// the unit about to run needs rak's setting (ADR mrak-0004).
// Cost: O(1).
pub(crate) fn take_runtime_used() -> bool {
    RUNTIME_USED.with(|u| u.replace(false))
}

/// Set once by the `mrak` binary, before anything is parsed.
static FORCED: AtomicBool = AtomicBool::new(false);

/// The environment variable that puts an extensionless main program in rak mode.
/// Not rak's `RAKU_RAK_MODE`, so one variable cannot switch both
/// implementations by accident (ADR mrak-0003).
pub(crate) const MODE_ENV: &str = "MRAK_MODE";

/// Whether the source being parsed is rak.
// Cost: O(1).
pub fn is_rak_mode() -> bool {
    RAK_MODE.with(Cell::get)
}

/// Put every main program this process runs in rak mode: the `mrak` binary.
// Cost: O(1).
pub fn force_rak_mode() {
    FORCED.store(true, Ordering::Relaxed);
}

/// Whether a main program with no rak or Raku extension is in rak mode.
// Cost: O(1) after the first call, which reads the environment once.
fn main_program_default() -> bool {
    static ENV_ON: OnceLock<bool> = OnceLock::new();
    FORCED.load(Ordering::Relaxed)
        || *ENV_ON.get_or_init(|| std::env::var(MODE_ENV).is_ok_and(|v| v == "1"))
}

/// The extensions a module name is looked up with, in order: mutsu's, with
/// `.rakmod` after `.rakumod` under the `mrak` binary or `MRAK_MODE=1`, as
/// rak's `CompUnit::Repository::FileSystem` does under its frontend.
// Cost: O(1) after the first call, which reads the environment once.
pub(crate) fn module_extensions() -> &'static [&'static str] {
    if main_program_default() {
        &[".rakumod", ".rakmod", ".pm6", ".pm"]
    } else {
        &[".rakumod", ".pm6", ".pm"]
    }
}

/// What a compilation unit read from `path` compiles as. `is_module` is true for a
/// `use`d or `require`d file and false for the main program.
// Cost: O(p), p = length of `path`.
pub(crate) fn unit_mode(path: &str, is_module: bool) -> bool {
    unit_mode_with(path, is_module, main_program_default())
}

// Cost: O(p), p = length of `path`.
fn unit_mode_with(path: &str, is_module: bool, main_default: bool) -> bool {
    if is_rak_source(path) {
        true
    } else if is_module || is_real_file(path) {
        false
    } else {
        main_default
    }
}

/// What an `EVAL` compiles as, given the file of the unit that calls it (or
/// whose context it runs in).
// Cost: O(p), p = length of `caller_file`.
pub(crate) fn eval_mode(caller_file: Option<&str>) -> bool {
    eval_mode_with(caller_file, main_program_default())
}

// Cost: O(p), p = length of `caller_file`.
fn eval_mode_with(caller_file: Option<&str>, main_default: bool) -> bool {
    match caller_file {
        Some(file) if is_rak_source(file) => true,
        Some(file) if is_module_file(file) => false,
        _ => main_default,
    }
}

/// A unit's file name without the ` (Name)` a loaded module's carries.
// Cost: O(p), p = length of `name`.
fn file_part(name: &str) -> &str {
    match name.rfind(" (") {
        Some(at) if at > 0 && name.ends_with(')') => &name[..at],
        _ => name,
    }
}

/// Whether `name` is a `.rak` script or a `.rakmod` module.
// Cost: O(p), p = length of `name`.
fn is_rak_source(name: &str) -> bool {
    matches!(
        Path::new(file_part(name))
            .extension()
            .and_then(|e| e.to_str()),
        Some("rak" | "rakmod")
    )
}

/// Whether `name` is a Raku module: installed, or by its extension.
// Cost: O(p), p = length of `name`.
fn is_module_file(name: &str) -> bool {
    let file = file_part(name);
    file.contains("#sources/")
        || matches!(
            Path::new(file).extension().and_then(|e| e.to_str()),
            Some("rakumod" | "pm6" | "pm")
        )
}

/// Whether a main program's name is a file, not `-e`, `-` (STDIN) or a
/// bracketed pseudo name such as `<repl>`.
// Cost: O(1).
fn is_real_file(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('-') && !(name.starts_with('<') && name.ends_with('>'))
}

/// The length of the method-call dot `input` starts with: `.` in Raku and
/// rak, and rak's `->` when a method name, `$var` or `&f` follows it
/// (`@args->elems`), or 0.
// Cost: O(1).
pub(crate) fn method_dot_len(input: &str) -> usize {
    if input.starts_with('.') && !input.starts_with("..") {
        return 1;
    }
    let Some(after) = input.strip_prefix("->") else {
        return 0;
    };
    let named = after
        .starts_with(|c: char| c == '$' || c == '&' || super::helpers::is_raku_identifier_start(c));
    if named && is_rak_mode() { 2 } else { 0 }
}

/// Holds a compilation unit's mode while it parses and restores the enclosing
/// unit's when dropped, since a `use` parses its module in the middle of the
/// importer's parse (ADR-17558).
#[must_use = "dropping the guard restores the enclosing unit's mode at once"]
pub(crate) struct UnitModeGuard {
    saved: bool,
    saved_in_pipe: bool,
}

impl UnitModeGuard {
    // Cost: O(1).
    pub(crate) fn enter(rak: bool) -> Self {
        Self {
            saved: RAK_MODE.with(|m| m.replace(rak)),
            saved_in_pipe: IN_PIPE.with(|p| p.replace(false)),
        }
    }
}

impl Drop for UnitModeGuard {
    fn drop(&mut self) {
        RAK_MODE.with(|m| m.set(self.saved));
        IN_PIPE.with(|p| p.set(self.saved_in_pipe));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rak_extensions_are_rak_whatever_the_default() {
        for main_default in [false, true] {
            assert!(unit_mode_with("x.rak", false, main_default));
            assert!(unit_mode_with("lib/X.rakmod", true, main_default));
        }
    }

    #[test]
    fn raku_sources_are_never_rak() {
        for path in ["x.raku", "x.rakumod", "X.pm6", "X.pm", "x.p6"] {
            assert!(!unit_mode_with(path, false, true), "{path}");
            assert!(!unit_mode_with(path, true, true), "{path}");
        }
    }

    #[test]
    fn programs_without_a_file_follow_the_default() {
        for path in ["-e", "-", "<repl>"] {
            assert!(unit_mode_with(path, false, true), "{path}");
            assert!(!unit_mode_with(path, false, false), "{path}");
        }
        for path in ["t/foo.t", "script"] {
            assert!(!unit_mode_with(path, false, true), "{path}");
        }
    }

    #[test]
    fn an_eval_follows_its_caller_file() {
        assert!(eval_mode_with(Some("x.rak"), false));
        assert!(eval_mode_with(Some("lib/X.rakmod (X)"), false));
        assert!(!eval_mode_with(Some("lib/X.rakumod (X)"), true));
        assert!(!eval_mode_with(Some("site#sources/ABC (X)"), true));
        for caller in [Some("t/foo.t"), Some("x.raku"), Some("-e"), None] {
            assert!(eval_mode_with(caller, true), "{caller:?}");
            assert!(!eval_mode_with(caller, false), "{caller:?}");
        }
    }

    #[test]
    fn other_modules_are_raku() {
        assert!(!unit_mode_with("lib/X", true, true));
        assert!(!unit_mode_with("t/foo.t", true, true));
    }

    #[test]
    fn the_arrow_is_a_method_dot_only_in_rak_mode() {
        let _rak = UnitModeGuard::enter(true);
        assert_eq!(method_dot_len(".elems"), 1);
        assert_eq!(method_dot_len("..5"), 0);
        assert_eq!(method_dot_len("->elems"), 2);
        assert_eq!(method_dot_len("->$m"), 2);
        assert_eq!(method_dot_len("-> $x { }"), 0);
        let _raku = UnitModeGuard::enter(false);
        assert_eq!(method_dot_len("->elems"), 0);
        assert_eq!(method_dot_len(".elems"), 1);
    }

    #[test]
    fn guard_restores_the_enclosing_mode() {
        let outer = UnitModeGuard::enter(true);
        {
            let _inner = UnitModeGuard::enter(false);
            assert!(!is_rak_mode());
        }
        assert!(is_rak_mode());
        drop(outer);
        assert!(!is_rak_mode());
    }
}
