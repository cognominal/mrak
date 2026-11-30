# ADR mrak-0004: The shell runtime runs rak's Raku source

- **Status**: Accepted (2026-11-30)

rak's shell runtime (redirection, URL targets, pipelines, the formatter) is Raku code,
`src/core.c/Rakudo/Internals/RakFormat.rakumod` in rak. mrak loads a port of that file
as Raku source in its prelude, rewriting only the parts mutsu cannot run, instead of
reimplementing it in Rust. The same source gives the same behavior by construction, and
it follows mutsu's own rule of running real Raku rather than a native substitute.

## Considered options

- **A Rust rewrite.** Rejected: a second copy of the semantics to keep in step, and
  mutsu's policy (ADR-0096) leans the other way.

## Consequences

- Where the port needs a change, the difference from rak's file is kept small and
  noted, so later rak changes can be ported by diffing.
- Speed is measured when the layer lands. A measured gap justifies an optimization in
  mutsu, not a native replacement.
