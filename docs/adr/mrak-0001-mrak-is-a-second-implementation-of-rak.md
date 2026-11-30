# ADR mrak-0001: mrak is a second implementation of rak, not a dialect

- **Status**: Accepted (2026-11-30)

mrak implements the rak language on mutsu, and rak (`cognominal/rak`, the Rakudo fork)
is its specification: a `.rak` program must behave the same under both. rak's
documentation and its `t/*/rak/` tests are the spec, and mrak only reads them.

## Considered options

- **A dialect** that starts from rak and drifts where mutsu makes something easier.
  Rejected: two diverging languages under one name, and no oracle to test against.

## Consequences

- A deliberate difference is a recorded divergence (`mrak-docs/divergences.md`), with a
  repro and a reason, as mutsu records its divergences from rakudo.
- New rak syntax is designed in rak first, then ported to mrak.
