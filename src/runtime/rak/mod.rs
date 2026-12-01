//! mrak: the run-time side of the rak mode gate (ADR mrak-0003).

mod setting;

use crate::runtime::Interpreter;
use crate::symbol::Symbol;

impl Interpreter {
    /// Whether an `EVAL` called now compiles as rak: the mode of the file whose
    /// code calls it, or of the unit `context => $ctx` names
    /// ([`crate::parser::rak::eval_mode`]).
    // Cost: O(d + p), d = routine stack depth, p = length of the file name.
    pub(crate) fn rak_eval_mode(&self, context_unit: Option<Symbol>) -> bool {
        let file = match context_unit {
            Some(unit) if unit == crate::runtime::main_unit() => self.io.program_path_sym,
            Some(unit) => Some(unit),
            None => self.executing_source_file_sym(),
        };
        let file = file.map(|f| f.resolve());
        crate::parser::rak::eval_mode(file.as_deref())
    }
}
