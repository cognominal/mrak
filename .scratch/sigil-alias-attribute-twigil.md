# `#!x` does not reach a `has #x` attribute

`has #x` is `has int $x`: a private attribute with the alias `#x`. mrak
names that attribute `#x` (`src/parser/stmt/decl/has_decl.rs`, the
`sigil_attribute` prefix), because mutsu's alias table
(`alias_attributes`, a set) uses one name for the attribute and its alias.
So `#!x` (`$!x`) finds no attribute, while rak finds it:

```
class E { has #x = 3; method m { #x += 2; #!x } }; say E->new->m
```

- rak: `5`
- mrak: `Attribute $!x not declared in class E`

Fix: let the alias table map the attribute name `x` to the alias name
`#x`, which touches its writers (`registration_class_body_attr.rs`,
`class_introspection.rs`, `methods_object_default_ctor.rs`), so do it
through a small hook.
