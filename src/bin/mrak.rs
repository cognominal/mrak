//! `mrak` — the rak interpreter (ADR mrak-0003).
//!
//! The `mutsu` command line with every main program in rak mode: a script with no
//! `.raku` extension, `-e`, STDIN and the REPL. Modules keep their own gate (only a
//! `.rakmod` is rak), so a rak program loads ecosystem modules unchanged.
//!
//! `mutsu`'s `main.rs` is compiled into this binary as a module, so the two
//! command lines cannot drift apart.

#[path = "../main.rs"]
mod mutsu_main;

fn main() {
    mutsu::mrak::force_rak_mode();
    mutsu_main::main();
}
