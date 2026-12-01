# `where` and `state` on `#n` / `~s`: copy rakudo's limitation or diverge?

Status: open, waiting on the user's decision.

rak's `t/02-rakudo/rak/002-new-sigil-int.t` (tests 11 and 13) and
`003-new-sigil-str.t` expect these to throw:

```
my #n where * > 0 = 5;
sub f { state #n = 0; #n++ }; f; f;
```

rak inherits the errors from rakudo, which has not implemented subsets of
native types or natively typed state variables:

```
$ raku -e 'my int $n where * > 0 = 5; say $n'
Type check failed in assignment to $n; expected <anon> but got Int (5)
$ raku -e 'sub f { state int $n = 0; $n++ }; f; say f'
===SORRY!===
Natively typed state variables not yet implemented
```

mutsu implements both, for Raku sources too:

```
$ mutsu -e 'my int $n where * > 0 = 5; say $n'
5
$ mutsu -e 'sub f { state int $n = 0; $n++ }; f; say f'
1
```

mrak gives the same answers for `#n`, so 002 fails on tests 11 and 13 and stays
off `mrak-test-whitelist.txt`.

The choices:

- **Diverge** (recommended): keep mutsu's working behaviour, record it in
  `mrak-docs/divergences.md`, and leave 002 off the whitelist. rak's tests
  describe these as limitations, not as rak's design.
- **Match rak**: make the rak declaration path reject `where` and `state` on a
  sigiled variable. That only copies a rakudo gap into mrak.

`003-new-sigil-str.t` passes, but its `where` tests pass by accident: in rak
mode `*.chars` is a dotty subscript, so the code dies for another reason.

## Related, smaller

- Error messages name the stored scalar, not the rak spelling: an undeclared
  `#nope` reports `Variable '$#nope' is not declared`, and `~s` shows as
  `$#~s`.
- An undeclared `#nope` alone as a statement only warns about sink context.
  mutsu does the same for `$nope`, where rakudo says it is not declared, so
  this comes from upstream.
