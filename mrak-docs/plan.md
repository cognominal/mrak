# mrak plan

mrak implements the rak language on mutsu. rak's documentation is the spec; this file
says what mrak does next. Decisions are in `docs/adr/mrak-*.md`, terms in
[GLOSSARY.md](../GLOSSARY.md), differences from rak in [divergences.md](divergences.md).

This file holds only future work; a task leaves it when it is done.

## Routine

- The weekly upstream merge (ADR mrak-0002).
- CI: none for now (Actions off on the fork). Add one workflow on pushes to `mrak`
  running `cargo build` and `make mrak-test` once the tests matter.

## Layer 1: the language

In this order, each step reusing the one before:

Each feature asks `parser::rak::is_rak_mode()` and ships with a gating test.

1. The rest of naked strings: escapes, interpolation, globbing, `tr` quoting, and
   checking `->$var` / `->&f`. Spacing around redirection waits for layer 2.
   (Naked words, their juxtaposition and the `->` method arrow are done.)
2. The rest of the `~` and `#` sigils: `has #.x` / `has ~.x`, `#n.WHAT`
   autoboxing (both todo in rak's tests), and rak's test 002, which waits on the
   `where` / `state` question in `.scratch/sigil-native-where-state.md`.
   (Declarations, parameters, interpolation and the `.~k` / `.#i` subscripts
   are done.)
3. Indentation as syntax, then tree expressions.
4. myaml.

Open issues are in `.scratch/`.

## Layer 2: the shell runtime

Commands, pipelines, redirection, URL targets, `$?` / `@?`, the formatter, by porting
rak's `RakFormat.rakumod` into the prelude (ADR mrak-0004).

## Layer 3: irak

The interactive session: TEM, completion, highlighting, the palette, history, atuin,
paging. mutsu's REPL is Rust (`src/repl.rs`, `src/repl_core.rs`), so this is a rewrite
on top of it, planned when layer 2 is done.
