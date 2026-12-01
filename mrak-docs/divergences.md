# Divergences from rak

Every place where a rak program deliberately behaves differently under mrak than under
rak. A gap mrak has not closed yet belongs in [plan.md](plan.md), not here. Each entry
gives a minimal repro, both outputs, the reason and the user's decision.

## Native `where` and `state` on `#n` / `~s`

rak inherits two rakudo limitations: no subsets of native types, and no
natively typed state variables. mutsu has both, for Raku sources too, so mrak
keeps them.

```
my #n where * > 0 = 5; say #n
sub f { state #n = 0; #n++ }; f; say f
```

- rak: `Subsets of native types not yet implemented. Sorry.` and
  `Natively typed state variables not yet implemented`, at compile time.
- mrak: `5`, then `1`.

Reason: these are gaps in rakudo, not rules of rak, and copying them would
only remove working features. Decided by the user, 2026-12-01. rak's tests
002 and 003 expect the errors on rakudo and the values elsewhere (rak
`bb04d7a828`).

## `#!` and `#.` in a line's first column are comments

In rak, `#!word` and `#.word` are always attribute terms, so only a
shebang on the first line can start with `#!`. mrak reads a `#!` or `#.`
in a line's first column as a comment, shebangs included. Indented, both
are attributes, as in rak. A `#name` in the first column is still the
variable `#name`, as in rak.

```
say 1;
#!todo fix this
say 2;
```

- rak: `Two terms in a row across lines (missing semicolon or comma?)`,
  at compile time. The same goes for a `#.note` line.
- mrak: `1`, then `2`.

Reason: a comment written without a space after the `#` is common, and an
attribute term never starts a line in practice. Decided by the user,
2026-12-01.
