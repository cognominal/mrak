//! mrak: the rak mode gate (ADR mrak-0003).
//!
//! Every rak feature asks [`is_rak_mode`] and nothing else, as in rak's own ADR
//! 0001 ("one gate for all rak features"). The answer is decided once per
//! compilation unit, by [`unit_mode`], and held for the span of that unit's parse
//! by a [`UnitModeGuard`]:
//!
//! - a `.rak` script or `.rakmod` module is in rak mode;
//! - any other module (`.rakumod`, `.pm6`, ...) is plain Raku, so a rak program
//!   loads ecosystem modules unchanged;
//! - a `.raku` file is plain Raku even as the main program;
//! - any other main program (`-e`, STDIN, the REPL, a `.t` file) is in rak mode
//!   when the `mrak` binary runs it or `MRAK_MODE=1` is set.
//!
//! A nested parse that is not a compilation unit (an `EVAL`, a regex code block)
//! keeps the mode in force when it runs.

mod core_names;
mod naked;

pub(crate) use naked::{juxtaposed, naked_string_term};

use std::cell::Cell;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    /// Whether the compilation unit being parsed on this thread is rak.
    static RAK_MODE: Cell<bool> = const { Cell::new(false) };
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

/// What a compilation unit read from `path` compiles as. `is_module` is true for a
/// `use`d or `require`d file and false for the main program.
// Cost: O(p), p = length of `path`.
pub(crate) fn unit_mode(path: &str, is_module: bool) -> bool {
    unit_mode_with(path, is_module, main_program_default())
}

// Cost: O(p), p = length of `path`.
fn unit_mode_with(path: &str, is_module: bool, main_default: bool) -> bool {
    match Path::new(path).extension().and_then(|e| e.to_str()) {
        Some("rak" | "rakmod") => true,
        _ if is_module => false,
        Some("raku" | "rakumod" | "pm6" | "pm" | "p6") => false,
        _ => main_default,
    }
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
}

impl UnitModeGuard {
    // Cost: O(1).
    pub(crate) fn enter(rak: bool) -> Self {
        Self {
            saved: RAK_MODE.with(|m| m.replace(rak)),
        }
    }
}

impl Drop for UnitModeGuard {
    fn drop(&mut self) {
        RAK_MODE.with(|m| m.set(self.saved));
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
    fn other_main_programs_follow_the_default() {
        for path in ["-e", "<repl>", "t/foo.t", "script"] {
            assert!(unit_mode_with(path, false, true), "{path}");
            assert!(!unit_mode_with(path, false, false), "{path}");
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
