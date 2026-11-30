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

1. The rak mode gate and the `mrak` binary (ADR mrak-0003).
2. Naked strings and spacing as syntax: `f foo bar` passes two arguments.
3. Dotty subscripts.
4. The `~` and `#` sigils: mutsu's comment scanner, the parser, the lowering and
   native values.
5. Indentation as syntax, then tree expressions.
6. myaml.

## Layer 2: the shell runtime

Commands, pipelines, redirection, URL targets, `$?` / `@?`, the formatter, by porting
rak's `RakFormat.rakumod` into the prelude (ADR mrak-0004).

## Layer 3: irak

The interactive session: TEM, completion, highlighting, the palette, history, atuin,
paging. mutsu's REPL is Rust (`src/repl.rs`, `src/repl_core.rs`), so this is a rewrite
on top of it, planned when layer 2 is done.
