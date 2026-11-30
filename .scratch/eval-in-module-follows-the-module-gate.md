# An EVAL run from a module's code must parse as Raku

rak's `t/02-rakudo/rak/019-module-eval.t` loads a `.rakumod` that EVALs strings;
under the rak wrapper those EVALs must still be plain Raku, while an EVAL in the
test file itself is rak.

mrak's gate (`src/parser/rak/mod.rs`) holds the mode of the unit being *parsed*.
The main program's guard stays up while the program runs, so every runtime EVAL
inherits the main program's mode, including one called from a module's routine.

Fix: give a runtime EVAL the mode of the compilation unit its caller belongs to,
the way it already inherits the caller's language revision (see
`parse_program_with_operators_and_user_subs` in `src/parser/mod.rs`). The caller's
unit is known at run time (`unit_source_file`); record each unit's mode with it.

Lands with the first rak syntax, since 019 needs `~.name` and `.Name` to tell
the two modes apart.
