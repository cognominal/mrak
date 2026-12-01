# ADR mrak-0003: The rak mode gate and the `mrak` binary

- **Status**: Accepted (2026-11-30)

rak mode is decided per source, as in rak's ADR 0001: a `.rak` script or `.rakmod`
module compiles in rak mode, and so does any source when `MRAK_MODE=1` is set. A third
binary, `mrak` (a `[[bin]]` beside `mutsu` and `mzef`), sets that mode for its program
and starts irak when given no file. A `.raku` source is always plain Raku, so a rak
program can load ecosystem modules unchanged.

## Considered options

- **A binary that is always in rak mode, for every source.** Rejected: rak syntax would
  leak into `.raku` modules and break the ecosystem interop rak promises.
- **Reusing rak's `RAKU_RAK_MODE`.** Rejected so that one environment cannot switch both
  implementations at once by accident.

## Consequences

- Every rak feature has a gating test proving that the same text under plain `mutsu`
  (or in a `.raku` file) is still ordinary Raku.

## Amendment (2026-12-01): rak's file and EVAL rules

The first rule above was looser than rak's own (`comp-unit-prologue` in rak's
`src/Rak/Actions.nqp`), which mrak now follows exactly:

- a `.rak` or `.rakmod` file is rak; any other file is Raku, a `.t` test or an
  extensionless script included, whatever `MRAK_MODE` says;
- a program with no file (`-e`, STDIN, the REPL) is rak under the `mrak` binary
  or `MRAK_MODE=1`;
- an `EVAL` is rak when the file whose code calls it (or the unit its
  `context =>` names) is a rak file, Raku when that file is a module (`.rakumod`,
  `.pm6`, `.pm`, installed), and otherwise follows the `mrak` binary and
  `MRAK_MODE`. So a `.t` file under `mrak` stays Raku and EVALs rak code, as rak's
  tests expect.

Under the `mrak` binary or `MRAK_MODE=1`, a module name is also looked up as a
`.rakmod` file, right after `.rakumod`, as rak's `CompUnit::Repository::FileSystem`
does under its frontend.
