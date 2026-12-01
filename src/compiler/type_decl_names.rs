//! Explicit declaration-name provenance shared by plans and their body chunks.

use super::Compiler;

impl Compiler {
    pub(super) fn decl_name_is_prequalified(&self) -> bool {
        self.in_unit_package
            && self.current_package != "GLOBAL"
            && !self.current_package.contains("::&")
    }

    pub(super) fn declared_type_name(&self, name: &str, prequalified: bool) -> String {
        if let Some(absolute) = name.strip_prefix("GLOBAL::") {
            absolute.to_string()
        } else if prequalified || self.runtime_current_package() == "GLOBAL" {
            name.to_string()
        } else {
            format!("{}::{name}", self.runtime_current_package())
        }
    }

    /// Mirror `exec_register_class_op`'s `lexical_class_pending_stub` rule at
    /// compile time: a `my class C { ... }` stub records its mangled storage
    /// name for the current open scope, and a later same-scope completion
    /// (`my class C { ... }` or `class C { ... }`) reuses that storage name
    /// instead of minting a new one under its own `decl_id`. Both
    /// `add_class_decl_plan` (method bodies) and `compile_package_runtime_body`
    /// (`Stmt::PackageRuntimeBody` when the BEGIN prologue splits the class)
    /// then resolve the same storage package as runtime registration.
    pub(super) fn note_class_decl_storage_name(&mut self, stmt: &crate::ast::Stmt) {
        let crate::ast::Stmt::ClassDecl {
            name,
            name_expr: None,
            body,
            is_lexical,
            decl_id,
            ..
        } = stmt
        else {
            return;
        };
        let qualified = self.declared_type_name(&name.resolve(), self.decl_name_is_prequalified());
        if Self::is_stub_class_body(body) {
            if *is_lexical && *decl_id != 0 {
                self.lexical_class_pending_stubs
                    .entry(qualified.clone())
                    .or_insert_with(|| format!("{qualified}\u{0}{decl_id}"));
            }
        } else if let Some(pending_storage) = self.lexical_class_pending_stubs.remove(&qualified)
            && *decl_id != 0
        {
            self.class_decl_storage_names
                .insert(*decl_id, pending_storage);
        }
    }

    pub(super) fn declared_class_storage_name(
        &self,
        name: &str,
        prequalified: bool,
        lexical: bool,
        decl_id: u64,
    ) -> String {
        if decl_id != 0
            && let Some(storage) = self.class_decl_storage_names.get(&decl_id)
        {
            return storage.clone();
        }
        let qualified = self.declared_type_name(name, prequalified);
        if lexical && decl_id != 0 {
            format!("{qualified}\u{0}{decl_id}")
        } else {
            qualified
        }
    }
}
