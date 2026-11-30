# mrak

mrak is a second implementation of the rak language, built on mutsu, a Raku
interpreter written in Rust. These are the terms specific to mrak. Terms of the rak
language itself (naked string, dotty subscript, irak, …) keep the meanings that rak's
own glossary gives them.

## Contents

[divergence](#divergence) ·
[mrak](#mrak) ·
[rak](#rak) ·
[rak layer](#rak-layer) ·
[rak mode](#rak-mode) ·
[upstream](#upstream)

## Language

<a id="mrak"></a>**mrak**:
The implementation of the rak language on top of mutsu, kept on the `mrak` branch of
the `cognominal/mrak` fork. It is a second implementation of rak, not a dialect of it.
_Avoid_: mutsu-rak, rak-rs, the port.

<a id="rak"></a>**rak**:
The language, and its reference implementation: the Rakudo fork at
`cognominal/rak`. rak's documentation is mrak's specification.
_Avoid_: Rakudo rak, the original.

<a id="rak-mode"></a>**rak mode**:
The language mode a `.rak` script or a `.rakmod` module is compiled in, in which rak's
syntax is available. A source with any other extension compiles as ordinary Raku, and
the feature set must not leak into it.
_Avoid_: rak semantics, shell mode, extended Raku.

<a id="rak-layer"></a>**rak layer**:
One of the three parts of rak that mrak implements in order: the language, the shell
runtime, and irak.
_Avoid_: tier, phase.

<a id="divergence"></a>**divergence**:
A deliberate, recorded difference between what a rak program does under mrak and what
it does under rak.
_Avoid_: incompatibility, mrak extension.

<a id="upstream"></a>**upstream**:
`tokuhirom/mutsu`, whose `main` branch mrak merges in regularly.
_Avoid_: mutsu main, origin.
