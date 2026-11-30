# ADR mrak-0002: Follow upstream weekly, with rak code in its own files

- **Status**: Accepted (2026-11-30)

mrak merges `tokuhirom/mutsu` `main` into the `mrak` branch about once a week, in an
`[upstream MERGE]` commit followed by a build, `make mrak-test` and a quick gate. To
keep those merges cheap against mutsu's roughly 100 merges a day, rak's code lives in
new files (`src/parser/rak/` and the matching folders in the compiler, RakuAST and
runtime layers) and reaches mutsu's own files only through small hooks.

## Considered options

- **Fork once and stop following.** Rejected: mutsu improves fast (roast, ecosystem,
  speed), and mrak would lose all of it.
- **Merge at every session start.** Rejected as churn.
- **Edit mutsu's parser in place**, as rak edits its copy of the grammar. Rejected:
  most of rak's merge conflicts with rakudo come from exactly that.

## Consequences

- A hook in an upstream file is kept as small as possible and commented `// mrak:`.
- Upstream checks that reject the new folders (such as the `t/` layout check) are given
  an mrak exclusion, never weakened for upstream's own files.
