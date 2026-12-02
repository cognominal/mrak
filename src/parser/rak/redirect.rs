//! mrak: rak's redirections and loads, as in rak's grammar (`statement-mod-redir`,
//! `statement-mod-load`, `redir-filename` and the `<target` alternative of
//! `statement` in rak's `src/Rak/Grammar.nqp`) and actions
//! (`output-redirected-statement`, `hoist-declaration`, `load-expression`).
//!
//! - `STMT >target` and `STMT >>target` run `STMT` with its output going to
//!   `target` (written, or appended to): the statement becomes a thunk handed to
//!   the setting's `RAK-REDIRECT-OUT`. The operator must touch its target; a
//!   spaced `>` is the comparison, which in rak mode needs the space.
//! - `LVALUE <target` assigns the target's content: `LVALUE = RAK-LOAD(target,
//!   sigil, name)`.
//! - A statement that starts with `<target` loads into the topic when nothing
//!   follows it (or only an output redirection, `<src >dst`), and otherwise is
//!   input redirection: the rest of the statement reads `$*IN` from `target`.
//!
//! A target is a naked file name (`out.txt`, `./x`, `../x`, `/x`, `~/x`,
//! `~user/x`), a `'…'` or `"…"` string, a `$name` or an `http(s)://` URL with
//! `$name` pieces. rak's bare host (`<api.github.com/x`) is not supported yet.

use crate::ast::{BinaryForm, Expr, Stmt, make_anon_sub};
use crate::parser::parse_result::{PError, PResult};
use crate::symbol::Symbol;
use crate::token_kind::TokenKind;
use crate::value::Value;

use super::naked::identifier_len;

/// Whether a naked file name may continue with `c` (rak's `<[a..zA..Z0..9_./\-]>`).
// Cost: O(1).
fn is_path_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-')
}

/// The length of the run of path characters `input` starts with.
// Cost: O(w), w = length of the run.
fn path_run(input: &str) -> usize {
    input
        .find(|c: char| !is_path_char(c))
        .unwrap_or(input.len())
}

/// A string literal.
// Cost: O(w), w = length of `text`.
pub(super) fn str_lit(text: &str) -> Expr {
    Expr::Literal(Value::str(text.to_string()))
}

/// A call to the setting routine `name`, and a note that the unit needs the
/// setting.
// Cost: O(1) plus the interning of `name`.
pub(super) fn runtime_call(name: &str, args: Vec<Expr>) -> Expr {
    super::note_runtime_used();
    Expr::Call {
        name: Symbol::intern(name),
        args,
        listop: false,
    }
}

/// rak's `rak-tilde`: `~` or `~user`, before a `/` (or, for `~` alone, before
/// whitespace, a delimiter or the end), as a `RAK-TILDE(user)` call.
// Cost: O(w), w = length of the user name.
pub(super) fn tilde(input: &str) -> Option<(&str, Expr)> {
    let after = input.strip_prefix('~')?;
    let user_len = after
        .char_indices()
        .take_while(|&(i, c)| {
            c.is_ascii_alphanumeric() || c == '_' || c == '.' || (i > 0 && c == '-')
        })
        .count();
    let mut user_end = user_len;
    if user_len > 0 && after[user_len..].starts_with('$') {
        user_end += 1;
    }
    if user_end > 0 && after[user_end..].starts_with('/') {
        let user = &after[..user_end];
        return Some((
            &after[user_end..],
            runtime_call("RAK-TILDE", vec![str_lit(user)]),
        ));
    }
    let lone = after.is_empty()
        || after.starts_with(|c: char| c == '/' || c.is_whitespace() || ";|(){}<>".contains(c));
    lone.then(|| (after, runtime_call("RAK-TILDE", vec![str_lit("")])))
}

/// rak's `redir-naked-filename`.
// Cost: O(w), w = length of the file name.
fn naked_filename(input: &str) -> Option<(&str, Expr)> {
    if let Some((rest, home)) = tilde(input) {
        let len = path_run(rest);
        let path = Expr::StringInterpolation(vec![home, str_lit(&rest[..len])]);
        return Some((&rest[len..], path));
    }
    let start = if input.starts_with("./") {
        2
    } else if input.starts_with("../") {
        3
    } else if let Some(after) = input.strip_prefix('/') {
        // `/x`: a letter, `_` or `.` after the slash.
        let second = after.chars().next()?;
        if !(second.is_ascii_alphabetic() || second == '_' || second == '.') {
            return None;
        }
        1
    } else if input.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
        0
    } else {
        return None;
    };
    let len = start + path_run(&input[start..]);
    Some((&input[len..], str_lit(&input[..len])))
}

/// `$name`: rak's `redir-var-filename`, also a URL piece.
// Cost: O(w), w = length of the name.
fn dollar_var(input: &str) -> Option<(&str, Expr)> {
    let after = input.strip_prefix('$')?;
    let len = identifier_len(after)?;
    Some((&after[len..], Expr::Var(after[..len].to_string())))
}

/// rak's `redir-host` and `rak-bare-host`: dotted labels whose last one is an
/// IANA TLD, with three labels or more unless a `/` follows (`<README.md` and
/// `<example.com` stay files).
// Cost: O(h + log t), h = host length, t = TLD table size.
fn bare_host(input: &str) -> Option<&str> {
    let bytes = input.as_bytes();
    let mut pos = 0;
    let mut labels = 0usize;
    let mut last_label_start;
    loop {
        if pos >= bytes.len() || !bytes[pos].is_ascii_alphanumeric() {
            return None;
        }
        let label_start = pos;
        pos += 1;
        while pos < bytes.len() && (bytes[pos].is_ascii_alphanumeric() || bytes[pos] == b'-') {
            pos += 1;
        }
        labels += 1;
        last_label_start = label_start;
        if pos < bytes.len() && bytes[pos] == b'.' {
            pos += 1;
        } else {
            break;
        }
    }
    if labels < 2 {
        return None;
    }
    if pos < bytes.len() && (bytes[pos].is_ascii_alphanumeric() || bytes[pos] == b'_') {
        return None;
    }
    let host = &input[..pos];
    let last_label = &input[last_label_start..pos];
    let has_slash = bytes.get(pos) == Some(&b'/');
    if (has_slash || labels >= 3) && super::tlds::contains(last_label) {
        Some(host)
    } else {
        None
    }
}

/// rak's `redir-url`: `http(s)://` (or, when `allow_bare_host` is true, a bare
/// host promoted to `https://`), then runs of URL characters and `$name` pieces.
// Cost: O(u), u = length of the URL.
fn url(input: &str, allow_bare_host: bool) -> Option<(&str, Expr)> {
    let (prefix_len, mut literal, is_bare_host) = if input.starts_with("http://") {
        (7, "http://".to_string(), false)
    } else if input.starts_with("https://") {
        (8, "https://".to_string(), false)
    } else if allow_bare_host && let Some(host) = bare_host(input) {
        (host.len(), format!("https://{host}"), true)
    } else {
        return None;
    };
    let is_url_char = |c: char| c.is_alphanumeric() || c == '_' || "-.~:/?&=+%@!,*'".contains(c);
    let mut pieces = vec![];
    let mut rest = &input[prefix_len..];
    let mut had_var = false;
    loop {
        if let Some((after, var)) = dollar_var(rest) {
            pieces.push(str_lit(&std::mem::take(&mut literal)));
            pieces.push(var);
            rest = after;
            had_var = true;
            continue;
        }
        let len = rest.find(|c: char| !is_url_char(c)).unwrap_or(rest.len());
        if len == 0 {
            break;
        }
        literal.push_str(&rest[..len]);
        rest = &rest[len..];
    }
    if !literal.is_empty() {
        pieces.push(str_lit(&literal));
    }
    if is_bare_host && !had_var {
        let raw = &input[..input.len() - rest.len()];
        if std::path::Path::new(raw).exists() {
            crate::parser::add_parse_warning(
                format!("`<{raw}` loads https://{raw}; write `<./{raw}` for the file"),
                crate::parser::primary::current_line_number(input),
            );
        }
    }
    let target = if pieces.len() == 1 {
        pieces.pop()?
    } else {
        Expr::StringInterpolation(pieces)
    };
    Some((rest, target))
}

/// rak's `redir-filename`: the target of a redirection or load, and whether it
/// is a URL.
// Cost: O(t), t = length of the target.
pub(super) fn filename(
    input: &str,
    allow_bare_host: bool,
) -> Result<Option<(&str, Expr, bool)>, PError> {
    if let Some((rest, target)) = url(input, allow_bare_host) {
        return Ok(Some((rest, target, true)));
    }
    if let Some((rest, target)) = naked_filename(input) {
        return Ok(Some((rest, target, false)));
    }
    if let Some(after) = input.strip_prefix('\'') {
        return Ok(after
            .find('\'')
            .map(|end| (&after[end + 1..], str_lit(&after[..end]), false)));
    }
    if input.starts_with('"') {
        let (rest, target) = crate::parser::primary::string::double_quoted_string(input)?;
        return Ok(Some((rest, target, false)));
    }
    Ok(dollar_var(input).map(|(rest, target)| (rest, target, false)))
}

/// Whether a target touches the operator before `input`: rak's
/// `!self.after-ws($/)`.
// Cost: O(1).
pub(super) fn touches(input: &str) -> bool {
    !(input.is_empty() || input.starts_with([' ', '\t', '\n', '\r']))
}

/// An output redirection `input` starts with, after whitespace: its rest, its
/// target and its mode (`w` or `a`).
// Cost: O(t + g), t = length of the target, g = length of the whitespace.
fn output_redirection(input: &str) -> Result<Option<(&str, Expr, &'static str)>, PError> {
    let (r, _) = crate::parser::helpers::ws(input)?;
    let (after, mode) = if let Some(after) = r.strip_prefix(">>") {
        (after, "a")
    } else if let Some(after) = r.strip_prefix('>') {
        (after, "w")
    } else {
        return Ok(None);
    };
    if !touches(after) {
        return Ok(None);
    }
    if mode == "a" && (after.starts_with("http://") || after.starts_with("https://")) {
        return Err(PError::fatal(
            "Cannot append to a URL target: use >url to POST".to_string(),
        ));
    }
    Ok(filename(after, false)?.map(|(rest, target, _)| (rest, target, mode)))
}

/// A load `input` starts with, after whitespace: its rest and its target.
// Cost: O(t + g), t = length of the target, g = length of the whitespace.
fn load(input: &str) -> Result<Option<(&str, Expr)>, PError> {
    let (r, _) = crate::parser::helpers::ws(input)?;
    let Some(after) = r.strip_prefix('<') else {
        return Ok(None);
    };
    if !touches(after) || after.starts_with(['<', '=']) {
        return Ok(None);
    }
    if let Some((rest, target, _)) = filename(after, true)? {
        return Ok(Some((rest, target)));
    }
    if after.starts_with(|c: char| c.is_ascii_digit()) {
        let len = path_run(after);
        let name = &after[..len];
        crate::parser::add_parse_warning(
            format!("`<{name}` loads the file '{name}'; put a space after `<` to compare"),
            crate::parser::primary::current_line_number(input),
        );
        return Ok(Some((&after[len..], str_lit(name))));
    }
    Ok(None)
}

/// The variable a declaration or a plain variable names, as `RAK-LOAD` wants
/// it: its sigil and its spelling.
// Cost: O(w), w = length of the name.
fn sigil_and_name(var: &str) -> (String, String) {
    let symbol = match var.chars().next() {
        Some('@' | '%' | '&') => var.to_string(),
        _ => format!("${var}"),
    };
    let shown = super::display_symbol(&symbol).into_owned();
    let sigil = shown.chars().next().map(String::from).unwrap_or_default();
    (sigil, shown)
}

/// The variable named `var` (an AST name: `@a`, `%h`, or a scalar's bare name).
// Cost: O(w), w = length of the name.
fn var_expr(var: &str) -> Expr {
    if let Some(name) = var.strip_prefix('@') {
        Expr::ArrayVar(name.to_string())
    } else if let Some(name) = var.strip_prefix('%') {
        Expr::HashVar(name.to_string())
    } else {
        Expr::Var(var.to_string())
    }
}

/// `stmt` with `LVALUE <target` applied: `LVALUE = RAK-LOAD(target, sigil, name)`.
// Cost: O(1).
fn loaded(stmt: Stmt, target: Expr) -> Result<Stmt, PError> {
    let call = |sigil: &str, name: &str| {
        runtime_call(
            "RAK-LOAD",
            vec![target.clone(), str_lit(sigil), str_lit(name)],
        )
    };
    match stmt {
        Stmt::VarDecl {
            name,
            expr: _,
            has_initializer: false,
            type_constraint,
            is_state,
            is_our,
            is_dynamic,
            is_export,
            export_tags,
            custom_traits,
            constant,
            bind,
            marks,
            where_constraint,
            anonymous,
        } => {
            let (sigil, shown) = sigil_and_name(&name);
            Ok(Stmt::VarDecl {
                expr: call(&sigil, &shown),
                name,
                has_initializer: true,
                type_constraint,
                is_state,
                is_our,
                is_dynamic,
                is_export,
                export_tags,
                custom_traits,
                constant,
                bind,
                marks,
                where_constraint,
                anonymous,
            })
        }
        Stmt::Expr(lvalue) => {
            let (sigil, shown) = match &lvalue {
                Expr::Var(name) => sigil_and_name(name),
                Expr::ArrayVar(name) => sigil_and_name(&format!("@{name}")),
                Expr::HashVar(name) => sigil_and_name(&format!("%{name}")),
                _ => ("$".to_string(), "the left-hand side".to_string()),
            };
            Ok(crate::parser::stmt::assign::written_assignment_stmt(
                lvalue,
                call(&sigil, &shown),
            ))
        }
        _ => Err(PError::fatal(
            "A load (`<target`) needs a variable or another assignable term before it".to_string(),
        )),
    }
}

/// `stmt` run with its output redirected to `target`: a `RAK-REDIRECT-OUT`
/// call on a thunk of it. A `my VAR = X` keeps its declaration outside the
/// thunk, so a later statement still sees `VAR`.
// Cost: O(1).
fn redirected(stmt: Stmt, target: Expr, mode: &str) -> Stmt {
    let (decl, body) = hoist_declaration(stmt);
    let thunk = make_anon_sub(vec![body]);
    let call_expr = runtime_call("RAK-REDIRECT-OUT", vec![target, str_lit(mode), thunk]);
    match decl {
        Some(decl) => crate::ast::decl_tail::expand(decl, call_expr),
        None => Stmt::Expr(call_expr),
    }
}

/// rak's `hoist-declaration`: a `my` or `our` declaration with an initializer
/// splits into the declaration without it and the assignment.
// Cost: O(1).
fn hoist_declaration(stmt: Stmt) -> (Option<Stmt>, Stmt) {
    match stmt {
        Stmt::VarDecl {
            name,
            expr,
            has_initializer: true,
            type_constraint,
            is_state: false,
            is_our,
            is_dynamic: false,
            is_export,
            export_tags,
            custom_traits,
            constant: None,
            bind: None,
            marks,
            where_constraint,
            anonymous: false,
        } => {
            let assign =
                crate::parser::stmt::assign::written_assignment_stmt(var_expr(&name), expr);
            let empty = crate::parser::stmt::decl::default_decl_expr(
                name.starts_with('@'),
                name.starts_with('%'),
                None,
                type_constraint.as_deref(),
            );
            let decl = Stmt::VarDecl {
                name,
                expr: empty,
                has_initializer: false,
                type_constraint,
                is_state: false,
                is_our,
                is_dynamic: false,
                is_export,
                export_tags,
                custom_traits,
                constant: None,
                bind: None,
                marks,
                where_constraint,
                anonymous: false,
            };
            (Some(decl), assign)
        }
        other => (None, other),
    }
}

/// Whether a `<…>` starting at `after_lt` (right after `<`) is a word list on
/// the same line: closed by a `>` that touches its last word and is not itself
/// an output redirection or method arrow (`<a b>->map(…)`, `[<a b>]`, `(<z>)`).
/// Mirrors rak's `<!before '<' <-[<>\n]>*? <-[<>\s]> '>' <![a..zA..Z_/'$]> >`.
// Cost: O(l), l = length of the current line.
pub(super) fn looks_like_word_list(after_lt: &str) -> bool {
    let line = after_lt.split('\n').next().unwrap_or(after_lt);
    let bytes = line.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'<' {
            return false;
        }
        if b == b'>' {
            if i == 0 {
                return false;
            }
            let prev = bytes[i - 1];
            if prev == b'<' || prev == b'>' || prev.is_ascii_whitespace() {
                return false;
            }
            let next = bytes.get(i + 1).copied();
            let next_starts_target = matches!(
                next,
                Some(b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'/' | b'\'' | b'$')
            );
            return !next_starts_target;
        }
    }
    false
}

/// Whether `input` is at the end of a statement (`;`, `}`, or EOF).
// Cost: O(1).
fn at_statement_end(input: &str) -> bool {
    input.is_empty() || input.starts_with([';', '}'])
}

/// `$_ = RAK-LOAD(target, "$", "$_")`.
// Cost: O(1).
fn topic_load_stmt(target: Expr) -> Stmt {
    crate::parser::stmt::assign::written_assignment_stmt(
        Expr::Var("_".to_string()),
        runtime_call("RAK-LOAD", vec![target, str_lit("$"), str_lit("$_")]),
    )
}

/// Wrap `inner` in `{ my $*IN = open(target, :r); die $*IN unless $*IN.defined; inner }`
/// (rak's `redirected-statement` for input redirection).
// Cost: O(1).
fn input_redirected(target: Expr, inner: Stmt) -> Stmt {
    let open_call = Expr::Call {
        name: Symbol::intern("open"),
        args: vec![
            target,
            Expr::Binary {
                left: Box::new(str_lit("r")),
                op: TokenKind::FatArrow,
                right: Box::new(Expr::Literal(Value::TRUE)),
                form: BinaryForm::ColonPairTrue,
            },
        ],
        listop: false,
    };
    let binding = Stmt::VarDecl {
        name: "*IN".to_string(),
        expr: open_call,
        has_initializer: true,
        type_constraint: None,
        is_state: false,
        is_our: false,
        is_dynamic: true,
        is_export: false,
        export_tags: vec![],
        custom_traits: vec![],
        constant: None,
        bind: None,
        marks: Default::default(),
        where_constraint: None,
        anonymous: false,
    };
    let in_var = Expr::Var("*IN".to_string());
    let defined_call = Expr::MethodCall {
        target: Box::new(in_var.clone()),
        name: Symbol::intern("defined"),
        args: vec![],
        modifier: None,
        quoted: false,
        sugar: false,
    };
    let guard = Stmt::If {
        cond: Expr::Unary {
            op: TokenKind::Bang,
            expr: Box::new(defined_call),
            word: false,
        },
        then_branch: vec![Stmt::Die(in_var)],
        else_branch: vec![],
        binding_var: None,
        is_statement_modifier: true,
        is_unless: true,
        with_kind: None,
    };
    Stmt::Block(vec![binding, guard, inner])
}

/// In rak mode, a statement starting with `<target`:
/// - `<target;` or `<target >dst;` loads into `$_` (and redirects the value);
/// - `<file STMT` binds `$*IN` to `file` for `STMT` alone.
// Cost: O(l + t + s), l = line length, t = target length, s = inner statement.
pub(crate) fn statement_start(input: &str) -> Option<PResult<'_, Stmt>> {
    if !super::is_rak_mode() {
        return None;
    }
    let after = input.strip_prefix('<')?;
    if !touches(after) || after.starts_with(['<', '=']) || looks_like_word_list(after) {
        return None;
    }
    let (rest, target, is_url) = match filename(after, true) {
        Ok(Some(parsed)) => parsed,
        Ok(None) => return None,
        Err(e) => return Some(Err(e)),
    };
    let raw_target = &after[..after.len() - rest.len()];
    let (rest, _) = match crate::parser::helpers::ws(rest) {
        Ok(r) => r,
        Err(e) => return Some(Err(e)),
    };
    if at_statement_end(rest) {
        return Some(Ok((rest, topic_load_stmt(target))));
    }
    match output_redirection(rest) {
        Ok(Some((after_out, out_target, mode))) => {
            let (after_out_ws, _) = match crate::parser::helpers::ws(after_out) {
                Ok(r) => r,
                Err(e) => return Some(Err(e)),
            };
            if at_statement_end(after_out_ws) {
                return Some(Ok((
                    after_out_ws,
                    redirected(topic_load_stmt(target), out_target, mode),
                )));
            }
        }
        Ok(None) => {}
        Err(e) => return Some(Err(e)),
    }
    if is_url {
        return Some(Err(PError::fatal(format!(
            "Input redirection from a URL is not supported: load it instead, my $x <{raw_target}"
        ))));
    }
    let (rest, inner) = match crate::parser::stmt::statement_pub(rest) {
        Ok(r) => r,
        Err(e) => return Some(Err(e)),
    };
    Some(Ok((rest, input_redirected(target, inner))))
}

/// In rak mode, the load and output redirection that end the statement `stmt`,
/// which ended at `input`, applied to it: rak's `statement-mod-load` and
/// `statement-mod-redir`, which take no statement modifier after them.
// Cost: O(t + g), as load and output_redirection.
pub(crate) fn statement_end(input: &str, stmt: Stmt) -> Result<Result<(&str, Stmt), Stmt>, PError> {
    if !super::is_rak_mode() {
        return Ok(Err(stmt));
    }
    let (rest, stmt) = match load(input)? {
        Some((rest, target)) => (rest, loaded(stmt, target)?),
        None => (input, stmt),
    };
    match output_redirection(rest)? {
        Some((rest, target, mode)) => Ok(Ok((rest, redirected(stmt, target, mode)))),
        None if rest.len() != input.len() => Ok(Ok((rest, stmt))),
        None => Ok(Err(stmt)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn naked_filenames() {
        let name = |s: &str| naked_filename(s).map(|(rest, _)| s.len() - rest.len());
        assert_eq!(name("out.txt;"), Some(7));
        assert_eq!(name("config.v1.test.yaml;"), Some(19));
        assert_eq!(name("./x y"), Some(3));
        assert_eq!(name("../a/b}"), Some(6));
        assert_eq!(name("/tmp/x"), Some(6));
        assert_eq!(name("/1"), None);
        assert_eq!(name("123file.txt"), None);
        assert_eq!(name("~/x;"), Some(3));
        assert_eq!(name("~bob/x"), Some(6));
    }

    #[test]
    fn targets_touch_their_operator() {
        let _rak = super::super::UnitModeGuard::enter(true);
        assert!(output_redirection(" >out").unwrap().is_some());
        assert!(output_redirection(">>'x y'").unwrap().is_some());
        assert!(output_redirection(" > out").unwrap().is_none());
        assert!(output_redirection(" >>+<< x").unwrap().is_none());
        assert!(output_redirection(" >=3").unwrap().is_none());
        assert!(output_redirection(" >>https://x").is_err());
        assert!(load(" <in.json").unwrap().is_some());
        assert!(load(" < 3").unwrap().is_none());
        assert!(load(" <= 3").unwrap().is_none());
    }

    #[test]
    fn urls_take_variable_pieces() {
        let (rest, target) = url("https://h.io/$id?q=1;", false).unwrap();
        assert_eq!(rest, ";");
        assert!(matches!(target, Expr::StringInterpolation(ref p) if p.len() == 3));
        assert!(url("ftp://x", false).is_none());
    }

    #[test]
    fn bare_host_urls() {
        let (rest, target) = url("api.github.com/users/$u;", true).unwrap();
        assert_eq!(rest, ";");
        assert!(matches!(target, Expr::StringInterpolation(ref p) if p.len() == 2));
        assert!(url("github.com/rakudo", true).is_some());
        assert!(url("API.GitHub.COM/x", true).is_some());
        assert!(url("api.github.com/users/x", false).is_none());
        assert!(url("example.com", true).is_none());
        assert!(url("README.md", true).is_none());
        assert!(url("./api.github.com", true).is_none());
        assert!(url("x.notatld/y", true).is_none());
    }
}
