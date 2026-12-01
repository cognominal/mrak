# Upstream: `$x += 2` on a `has $x` attribute is lost

A mutsu bug, fixed on the `mrak` branch, not yet drafted for
`tokuhirom/mutsu` (parked: draft it in `~/pr-drafts` when asked).

```raku
class A { has $x = 3; method m { $x += 2; $!x } }; say A.new.m
```

- rakudo: `5`
- mutsu: `3` (also for `$x = $x + 1` and `$x++`; `$x = 9` works)

Cause: binding a method's attribute alias (`src/vm/vm_method_dispatch.rs`,
the `ATTR_ALIAS_META_PREFIX` branch) writes `__mutsu_sigilless_alias::` keys
without `mark_sigilless_alias_seen()`, so `propagate_sigilless_alias_chain`
returns early on the read-modify-write path (`AtomicCompoundVar`, inc/dec).

Fix: one `self.mark_sigilless_alias_seen()` call there. Test:
`t/oo/attribute/attribute-sigilless-alias-rmw.t` (passes on rakudo too).
