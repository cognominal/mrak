//! mrak: rak's shell commands, aliases and status variables, as in rak's grammar
//! (`rak-command`, `rak-alias`, `rak-redir`, `rak-arg`, `rak-piece`,
//! `term:sym<rak-status>`, `term:sym<rak-statuses>` in rak's
//! `src/Rak/Grammar.nqp`) and actions (`rak-command-ast`, `rak-alias` in
//! `src/Rak/Actions.nqp`).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::ast::{BinaryForm, Expr, ParamDef, Stmt};
use crate::parser::helpers::is_raku_identifier_start;
use crate::parser::parse_result::{PError, PResult};
use crate::symbol::Symbol;
use crate::token_kind::TokenKind;
use crate::value::Value;

use super::naked::{identifier_len, is_known, tr_quote_follows};
use super::redirect::{filename, runtime_call, str_lit, tilde, touches};

/// A lexical alias definition: its raw text and its split command words.
#[derive(Clone, Debug, PartialEq, Eq)]
struct AliasDef {
    text: String,
    words: Vec<String>,
}

thread_local! {
    /// Lexical stack of rak alias definitions (`alias name=words`), kept in
    /// lockstep with the parser's `SCOPES` stack.
    static ALIAS_SCOPES: RefCell<Vec<HashMap<String, AliasDef>>> =
        RefCell::new(vec![HashMap::new()]);
    /// Lexical stack of routine names declared with `is topical`.
    static TOPICAL_SCOPES: RefCell<Vec<HashSet<String>>> =
        RefCell::new(vec![HashSet::new()]);
    /// Lexical stack of routine names declared with `is reads<...>`.
    static READS_SCOPES: RefCell<Vec<HashSet<String>>> =
        RefCell::new(vec![HashSet::new()]);
}

/// Push a new lexical alias/trait scope (called when entering a `{ }` block).
// Cost: O(1).
pub(crate) fn push_alias_scope() {
    ALIAS_SCOPES.with(|s| s.borrow_mut().push(HashMap::new()));
    TOPICAL_SCOPES.with(|s| s.borrow_mut().push(HashSet::new()));
    READS_SCOPES.with(|s| s.borrow_mut().push(HashSet::new()));
}

/// Pop the innermost lexical alias/trait scope (called when leaving a `{ }` block).
// Cost: O(1).
pub(crate) fn pop_alias_scope() {
    ALIAS_SCOPES.with(|s| {
        let mut s = s.borrow_mut();
        if s.len() > 1 {
            s.pop();
        }
    });
    TOPICAL_SCOPES.with(|s| {
        let mut s = s.borrow_mut();
        if s.len() > 1 {
            s.pop();
        }
    });
    READS_SCOPES.with(|s| {
        let mut s = s.borrow_mut();
        if s.len() > 1 {
            s.pop();
        }
    });
}

/// Reset all lexical alias/trait scopes (called at compilation-unit / EVAL parse start).
// Cost: O(1).
pub(crate) fn reset_alias_scopes() {
    ALIAS_SCOPES.with(|s| *s.borrow_mut() = vec![HashMap::new()]);
    TOPICAL_SCOPES.with(|s| *s.borrow_mut() = vec![HashSet::new()]);
    READS_SCOPES.with(|s| *s.borrow_mut() = vec![HashSet::new()]);
}

/// Whether `name` is one of rak's built-in topical table commands
/// (`&RAK-BUILTIN-name` in `RakTable.rakumod`).
// Cost: O(1).
pub(super) fn is_rak_builtin(name: &str) -> bool {
    matches!(
        name,
        "select" | "reject" | "drop" | "sort-by" | "get" | "table" | "into"
    )
}

/// Whether `name` was declared with `is topical` in an enclosing scope.
// Cost: O(d), d = scope nesting depth.
pub(crate) fn is_topical_routine(name: &str) -> bool {
    TOPICAL_SCOPES.with(|s| s.borrow().iter().rev().any(|frame| frame.contains(name)))
}

/// Whether `name` was declared with `is reads<...>` in an enclosing scope.
// Cost: O(d), d = scope nesting depth.
pub(crate) fn is_reads_routine(name: &str) -> bool {
    READS_SCOPES.with(|s| s.borrow().iter().rev().any(|frame| frame.contains(name)))
}

/// Record `is topical` / `is reads` traits from a sub declaration in the current
/// lexical scope.
// Cost: O(t), t = custom traits on the sub.
pub(crate) fn register_rak_sub_traits(name: &str, custom_traits: &[(String, Option<Expr>)]) {
    if custom_traits.iter().any(|(t, _)| t == "topical") {
        TOPICAL_SCOPES.with(|s| {
            let mut scopes = s.borrow_mut();
            if let Some(frame) = scopes.last_mut() {
                frame.insert(name.to_string());
            }
        });
    }
    if custom_traits.iter().any(|(t, _)| t == "reads") {
        READS_SCOPES.with(|s| {
            let mut scopes = s.borrow_mut();
            if let Some(frame) = scopes.last_mut() {
                frame.insert(name.to_string());
            }
        });
    }
}

/// The hidden `:topic($_) is raw` parameter appended to `sub ... is topical`
/// so the body's `$_` receives the piped/topical input directly.
// Cost: O(1).
pub(crate) fn topical_topic_param() -> ParamDef {
    let mut topic = ParamDef::blank("topic".to_string());
    topic.named = true;
    topic.named_alias = true;
    topic.sub_signature = Some(vec![ParamDef::blank("_".to_string())]);
    topic.traits = vec!["raw".to_string()];
    topic
}

/// Look up `name` in the lexical alias scope stack, innermost first.
// Cost: O(d), d = scope nesting depth.
fn lookup_alias(name: &str) -> Option<AliasDef> {
    ALIAS_SCOPES.with(|s| {
        s.borrow()
            .iter()
            .rev()
            .find_map(|frame| frame.get(name).cloned())
    })
}

/// All aliases currently visible across the lexical scope stack (innermost wins).
// Cost: O(n), n = total aliases across open scopes.
fn visible_aliases() -> HashMap<String, String> {
    ALIAS_SCOPES.with(|s| {
        let mut visible = HashMap::new();
        for frame in s.borrow().iter() {
            for (k, v) in frame {
                visible.insert(k.clone(), v.text.clone());
            }
        }
        visible
    })
}

/// In rak mode, `$?` (`RAK-STATUS()`) and `@?` (`RAK-STATUSES()`), when not
/// followed by an identifier start (which starts `$?FILE`, `$?LINE`, etc.).
// Cost: O(1).
pub(crate) fn status_var(input: &str) -> Option<(&str, Expr)> {
    if !super::is_rak_mode() {
        return None;
    }
    let (after, routine) = if let Some(after) = input.strip_prefix("$?") {
        (after, "RAK-STATUS")
    } else {
        (input.strip_prefix("@?")?, "RAK-STATUSES")
    };
    if after.chars().next().is_some_and(is_raku_identifier_start) {
        return None;
    }
    Some((after, runtime_call(routine, vec![])))
}

/// Whether `name` is a statement keyword (`rak-keywords`).
// Cost: O(1) (fixed slice scan of 62 keywords).
pub(super) fn is_rak_keyword(name: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "if",
        "unless",
        "with",
        "without",
        "orwith",
        "elsif",
        "else",
        "for",
        "while",
        "until",
        "loop",
        "repeat",
        "given",
        "when",
        "default",
        "my",
        "our",
        "has",
        "state",
        "constant",
        "sub",
        "method",
        "submethod",
        "multi",
        "proto",
        "only",
        "class",
        "role",
        "grammar",
        "module",
        "package",
        "unit",
        "enum",
        "subset",
        "use",
        "need",
        "require",
        "import",
        "no",
        "return",
        "do",
        "try",
        "gather",
        "supply",
        "react",
        "whenever",
        "start",
        "sink",
        "so",
        "not",
        "succeed",
        "proceed",
        "take",
        "emit",
        "last",
        "next",
        "redo",
        "die",
        "fail",
        "exit",
        "quietly",
        "lazy",
        "eager",
        "hyper",
        "race",
        "once",
        "BEGIN",
        "END",
        "INIT",
        "CHECK",
        "ENTER",
        "LEAVE",
        "KEEP",
        "UNDO",
        "FIRST",
        "NEXT",
        "LAST",
        "PRE",
        "POST",
        "CATCH",
        "CONTROL",
        "CLOSE",
        "QUIT",
        "DOC",
    ];
    KEYWORDS.contains(&name)
}

/// Whether `name` is an executable regular file on `$PATH` (rak's `rak-on-path`).
// Cost: O(p), p = number of `$PATH` entries.
fn on_path(name: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    for dir in std::env::split_paths(&path) {
        let dir = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir.as_path()
        };
        let candidate = dir.join(name);
        if candidate.metadata().is_ok_and(|m| !m.is_dir()) {
            return true;
        }
    }
    false
}

/// Whether a bare identifier `name` in command position names a command, in
/// rak's lookup order: keyword (no) -> alias -> builtin/`ls` (unless user-declared) ->
/// `is topical` routine -> known rak symbol (no) -> `cd`/`type` -> `$PATH`.
// Cost: O(d + p + s + log n), as `lookup_alias`, `is_known`, and `on_path`.
fn is_command(name: &str) -> bool {
    if is_rak_keyword(name) {
        return false;
    }
    if lookup_alias(name).is_some() {
        return true;
    }
    if name == "ls" || is_rak_builtin(name) {
        return !crate::parser::stmt::simple::is_declared_symbol_name(name)
            && !crate::parser::is_imported_function(name);
    }
    if is_topical_routine(name) {
        return true;
    }
    if is_known(name) {
        return false;
    }
    if matches!(name, "cd" | "type") {
        return true;
    }
    on_path(name)
}

/// Whether `name` is a known routine callable without parentheses as a pipeline
/// stage (matches rak's `rak-routine-can($name, 'signature')`).
// Cost: O(s + log n), as `is_known`.
pub(super) fn is_known_routine(name: &str) -> bool {
    if is_rak_keyword(name) || crate::parser::stmt::simple::is_user_declared_type(name) {
        return false;
    }
    crate::parser::stmt::simple::is_user_declared_sub(name)
        || crate::parser::is_imported_function(name)
        || crate::builtin_functions::is_builtin_function(name)
        || (super::core_names::contains(name)
            && name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
            && !matches!(name, "pi" | "e" | "i" | "tau" | "self"))
}

/// Horizontal whitespace prefix length (`' '` or `'\t'`).
// Cost: O(g), g = length of horizontal whitespace.
pub(super) fn hws_len(input: &str) -> usize {
    input
        .find(|c: char| c != ' ' && c != '\t')
        .unwrap_or(input.len())
}

/// Whether `input` is at a valid command/alias statement terminator
/// (`; | } | ) | \v | $ | #`) or at a pipe `|` (not `||`) inside a pipeline.
// Cost: O(1).
pub(super) fn at_cmd_end(input: &str) -> bool {
    input.is_empty()
        || input.starts_with([';', '}', ')', '\n', '\r', '#'])
        || (super::in_pipe() && input.starts_with('|') && !input.starts_with("||"))
}

/// Split an alias body into words: horizontal whitespace separates words,
/// single/double quotes group and are dropped (nothing interpolates).
// Cost: O(w), w = length of `text`.
fn alias_split(text: &str) -> Result<Vec<String>, PError> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut quote: Option<char> = None;
    for c in text.chars() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                word.push(c);
            }
        } else if c == '\'' || c == '"' {
            quote = Some(c);
            in_word = true;
        } else if c == ' ' || c == '\t' {
            if in_word {
                words.push(std::mem::take(&mut word));
                in_word = false;
            }
        } else {
            word.push(c);
            in_word = true;
        }
    }
    if let Some(q) = quote {
        return Err(PError::fatal(format!(
            "An alias's text has an unclosed {q}"
        )));
    }
    if in_word {
        words.push(word);
    }
    Ok(words)
}

/// Parse one `rak-alias-word`: `[ \' <-[']>* \' | \" <-["]>* \" | <-[\s;{}()'"#]>+ ]+`.
// Cost: O(w), w = length of the word.
fn parse_alias_word(input: &str) -> Option<&str> {
    let mut rest = input;
    let mut matched = false;
    loop {
        if let Some(after) = rest.strip_prefix('\'') {
            let end = after.find('\'')?;
            rest = &after[end + 1..];
            matched = true;
        } else if let Some(after) = rest.strip_prefix('"') {
            let end = after.find('"')?;
            rest = &after[end + 1..];
            matched = true;
        } else {
            let len = rest
                .find(|c: char| c.is_whitespace() || ";{}()'\"#".contains(c))
                .unwrap_or(rest.len());
            if len == 0 {
                break;
            }
            rest = &rest[len..];
            matched = true;
        }
    }
    matched.then_some(rest)
}

/// Build an `X::Redeclaration` fatal parse error for a duplicate alias in the
/// same scope.
// Cost: O(w), w = length of `symbol`.
fn redeclaration_error(symbol: &str) -> PError {
    let message = format!("Redeclaration of symbol '{symbol}'");
    let mut attrs = HashMap::new();
    attrs.insert("message".to_string(), Value::str(message.clone()));
    attrs.insert("symbol".to_string(), Value::str(symbol.to_string()));
    attrs.insert("what".to_string(), Value::str_from("symbol"));
    let exception = Value::make_instance(Symbol::intern("X::Redeclaration"), attrs);
    PError::fatal_with_exception(message, Box::new(exception))
}

/// Parse rak's `rak-alias` (`alias name=words` or `alias [name...]`).
// Cost: O(w + d), w = length of the alias statement, d = scope depth.
fn parse_rak_alias(input: &str, capture: bool) -> Option<PResult<'_, Expr>> {
    let after_kw = input.strip_prefix("alias")?;
    if after_kw
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '\'' | '('))
    {
        return None;
    }
    let gap = hws_len(after_kw);
    if gap > 0
        && let Some(len) = identifier_len(&after_kw[gap..])
        && let Some(after_eq) = after_kw[gap + len..].strip_prefix('=')
    {
        let name = &after_kw[gap..gap + len];
        let mut r = after_eq;
        let body_start = r;
        let mut body_end = r;
        if let Some(after_first) = parse_alias_word(r) {
            r = after_first;
            body_end = r;
            loop {
                let g = hws_len(r);
                if g == 0 {
                    break;
                }
                if let Some(after_word) = parse_alias_word(&r[g..]) {
                    r = after_word;
                    body_end = r;
                } else {
                    break;
                }
            }
        }
        let r_ws = &r[hws_len(r)..];
        if r_ws.starts_with(['\'', '"']) {
            return Some(Err(PError::fatal(
                "An alias's text has an unclosed quote".to_string(),
            )));
        }
        if !at_cmd_end(r_ws) {
            return None;
        }
        let body_len = body_start.len() - body_end.len();
        if body_len == 0 {
            return Some(Err(PError::fatal(format!(
                "alias {name}= needs a command after the ="
            ))));
        }
        let mut text = body_start[..body_len].to_string();
        let first = text.as_bytes()[0];
        if (first == b'\'' || first == b'"')
            && text.len() > 1
            && text.as_bytes()[text.len() - 1] == first
        {
            let inner = &text[1..text.len() - 1];
            if !inner.contains(first as char) {
                text = inner.to_string();
            }
        }
        let words = match alias_split(&text) {
            Ok(w) => w,
            Err(e) => return Some(Err(e)),
        };
        if words.is_empty() {
            return Some(Err(PError::fatal(format!(
                "alias {name}= needs a command after the ="
            ))));
        }
        if text.contains('\0') {
            return Some(Err(PError::fatal("An alias's text has no NUL".to_string())));
        }
        let target = &words[0];
        if target == "alias" || is_rak_keyword(target) {
            return Some(Err(PError::fatal(format!(
                "alias {name}= must start with a command, not the keyword {target}"
            ))));
        }
        let duplicate = ALIAS_SCOPES.with(|s| {
            let mut scopes = s.borrow_mut();
            if scopes.is_empty() {
                scopes.push(HashMap::new());
            }
            if let Some(current) = scopes.last_mut() {
                if current.contains_key(name) {
                    true
                } else {
                    current.insert(name.to_string(), AliasDef { text, words });
                    false
                }
            } else {
                false
            }
        });
        if duplicate {
            return Some(Err(redeclaration_error(&format!("alias {name}"))));
        }
        let expr = runtime_call("RAK-ALIAS-DECLARED", vec![Expr::Literal(Value::NIL)]);
        return Some(Ok((r_ws, expr)));
    }

    // `alias` or `alias name1 name2 ...`
    let mut names = Vec::new();
    let mut r = after_kw;
    loop {
        let g = hws_len(r);
        if g == 0 {
            break;
        }
        let candidate = &r[g..];
        let Some(len) = identifier_len(candidate) else {
            break;
        };
        if candidate[len..].starts_with('=') {
            return None;
        }
        names.push(candidate[..len].to_string());
        r = &candidate[len..];
    }
    let r = &r[hws_len(r)..];
    if !at_cmd_end(r) {
        return None;
    }
    let visible = visible_aliases();
    let lines: Vec<String> = if !names.is_empty() {
        names
            .iter()
            .map(|n| match visible.get(n) {
                Some(text) => format!("alias {n}='{text}'"),
                None => format!("alias: {n}: not found"),
            })
            .collect()
    } else {
        let mut keys: Vec<_> = visible.keys().cloned().collect();
        keys.sort();
        keys.into_iter()
            .map(|k| format!("alias {k}='{}'", visible[&k]))
            .collect()
    };
    let arr = Expr::BracketArray(lines.iter().map(|s| str_lit(s)).collect(), false);
    let expr = if capture {
        arr
    } else {
        let mut stmts: Vec<Stmt> = lines
            .iter()
            .map(|line| Stmt::Say(vec![str_lit(line)]))
            .collect();
        stmts.push(Stmt::Expr(arr));
        Expr::DoStmt(Box::new(Stmt::Block(stmts)))
    };
    Some(Ok((r, expr)))
}

/// Whether `c` continues a command path head (`<[a..zA..Z0..9_./+,@%:=\-]>`).
// Cost: O(1).
fn is_cmd_path_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(c, '_' | '.' | '/' | '+' | ',' | '@' | '%' | ':' | '=' | '-')
}

/// Parse a `rak-redir` token starting at `input`.
// Cost: O(t), t = length of the redirection target.
fn parse_rak_redir(input: &str) -> Result<Option<(&str, Expr)>, PError> {
    let url_blocked =
        (input.starts_with("2>") || input.starts_with(">>") || input.starts_with('<')) && {
            let after_op = if input.starts_with("2>") || input.starts_with(">>") {
                &input[2..]
            } else {
                &input[1..]
            };
            after_op.starts_with("http://") || after_op.starts_with("https://")
        };
    if url_blocked {
        return Err(PError::fatal(
            "A command's output can only be sent to a URL with >url".to_string(),
        ));
    }
    if let Some(rest) = input.strip_prefix("2>&1") {
        return Ok(Some((
            rest,
            Expr::Binary {
                left: Box::new(str_lit("merge")),
                op: TokenKind::FatArrow,
                right: Box::new(Expr::Literal(Value::TRUE)),
                form: BinaryForm::ColonPairTrue,
            },
        )));
    }
    let (after, key) = if let Some(after) = input.strip_prefix("2>") {
        (after, "err")
    } else if let Some(after) = input.strip_prefix(">>") {
        (after, "append")
    } else if let Some(after) = input.strip_prefix('>') {
        if after.is_empty() || after.starts_with([' ', '\t', '\n', '\r', ';', '}', ')', '|']) {
            return Err(PError::fatal(
                "A redirection is written touching its target: use >target".to_string(),
            ));
        }
        (after, "out")
    } else if let Some(after) = input.strip_prefix('<') {
        (after, "in")
    } else {
        return Ok(None);
    };
    if !touches(after) {
        return Ok(None);
    }
    let Some((rest, target, _)) = filename(after, false)? else {
        return Ok(None);
    };
    let pair = Expr::Binary {
        left: Box::new(str_lit(key)),
        op: TokenKind::FatArrow,
        right: Box::new(target),
        form: BinaryForm::ColonPairValue,
    };
    Ok(Some((rest, pair)))
}

enum Piece {
    Expr(Expr),
    Lit(String),
}

/// Parse one `rak-piece` starting at `input`.
// Cost: O(w), w = length of the piece.
fn parse_rak_piece(input: &str) -> Result<Option<(&str, Piece)>, PError> {
    if input.starts_with('\'') {
        let (rest, expr) = crate::parser::primary::string::single_quoted_string(input)?;
        return Ok(Some((rest, Piece::Expr(expr))));
    }
    if input.starts_with('"') {
        let (rest, expr) = crate::parser::primary::string::double_quoted_string(input)?;
        return Ok(Some((rest, Piece::Expr(expr))));
    }
    if input.starts_with("m/") {
        let (rest, expr) = crate::parser::primary::regex::regex_lit(input)?;
        return Ok(Some((rest, Piece::Expr(expr))));
    }
    if let Some((rest, expr)) = status_var(input) {
        return Ok(Some((rest, Piece::Expr(expr))));
    }
    if input.starts_with('$') {
        let (rest, expr) = crate::parser::primary::var::scalar_var(input)?;
        return Ok(Some((rest, Piece::Expr(expr))));
    }
    if input.starts_with('@')
        && let Ok((rest, expr)) = crate::parser::primary::var::array_var(input)
    {
        return Ok(Some((rest, Piece::Expr(expr))));
    }
    if input.starts_with('%')
        && let Ok((rest, expr)) = crate::parser::primary::var::hash_var(input)
    {
        return Ok(Some((rest, Piece::Expr(expr))));
    }
    if input.starts_with('&')
        && let Ok((rest, expr)) = crate::parser::primary::var::code_var(input)
    {
        return Ok(Some((rest, Piece::Expr(expr))));
    }
    if let Some((rest, _, name)) = super::sigils::sigil_var(input) {
        return Ok(Some((rest, Piece::Expr(Expr::Var(name)))));
    }
    if input.starts_with('{') {
        let (rest, stmts) = crate::parser::stmt::block(input)?;
        return Ok(Some((
            rest,
            Piece::Expr(Expr::DoStmt(Box::new(Stmt::Block(stmts)))),
        )));
    }
    if input.starts_with('#') {
        return Ok(None);
    }
    let len = input
        .find(|c: char| c.is_whitespace() || ";{}()'\"$<>".contains(c))
        .unwrap_or(input.len());
    if len == 0 {
        return Ok(None);
    }
    // If a standalone `|` starts a pipeline inside/at the end of a piece, stop before it
    // unless it is `||`? Wait: rak's `<-[\s;{}()'"$<>]+` stops on whitespace/delimiters,
    // and pipeline `|` is checked before `rak-arg` in `rak-command`.
    Ok(Some((&input[len..], Piece::Lit(input[..len].to_string()))))
}

/// Parse one `rak-arg` starting at `input`, returning `(rest, arg_expr, raw_text)`.
// Cost: O(w), w = length of the argument.
fn parse_rak_arg(input: &str) -> Result<Option<(&str, Expr, String)>, PError> {
    let mut rest = input;
    let mut pieces: Vec<Piece> = Vec::new();
    let mut had_tilde = false;
    if let Some((after_tilde, tilde_expr)) = tilde(rest) {
        had_tilde = true;
        pieces.push(Piece::Expr(tilde_expr));
        rest = after_tilde;
    }
    while let Some((after, piece)) = parse_rak_piece(rest)? {
        pieces.push(piece);
        rest = after;
    }
    if pieces.is_empty() {
        return Ok(None);
    }
    let raw = input[..input.len() - rest.len()].to_string();
    let expr = if !had_tilde
        && pieces.len() == 1
        && let Some(only) = pieces.pop()
    {
        match only {
            Piece::Expr(e) => e,
            Piece::Lit(s) => str_lit(&s),
        }
    } else {
        let exprs = pieces
            .into_iter()
            .map(|p| match p {
                Piece::Expr(e) => e,
                Piece::Lit(s) => str_lit(&s),
            })
            .collect();
        Expr::StringInterpolation(exprs)
    };
    Ok(Some((rest, expr, raw)))
}

/// Expand aliases for a command head `(name, forced)`, returning
/// `(resolved_name, forced, prefix_words, expanded_any)`.
// Cost: O(a * d), a = alias chain length, d = scope depth.
fn expand_aliases(mut name: String, mut forced: bool) -> (String, bool, Vec<String>, bool) {
    let mut prefix: Vec<String> = Vec::new();
    let mut expanded = HashSet::new();
    let mut expanded_any = false;
    while !forced && !expanded.contains(&name) {
        let Some(def) = lookup_alias(&name) else {
            break;
        };
        expanded_any = true;
        let mut words = def.words;
        if words.is_empty() {
            break;
        }
        expanded.insert(name);
        let mut next = words.remove(0);
        if let Some(stripped) = next.strip_prefix('^') {
            next = stripped.to_string();
            forced = true;
        }
        words.extend(prefix);
        prefix = words;
        name = next;
    }
    (name, forced, prefix, expanded_any)
}

/// Helper to build a `:key(value)` named argument expression.
// Cost: O(1).
pub(super) fn named_arg(key: &str, value: Expr) -> Expr {
    Expr::Binary {
        left: Box::new(str_lit(key)),
        op: TokenKind::FatArrow,
        right: Box::new(value),
        form: BinaryForm::ColonPairValue,
    }
}

/// Helper to build a `:key` boolean-true named argument expression.
// Cost: O(1).
pub(super) fn named_bool(key: &str) -> Expr {
    Expr::Binary {
        left: Box::new(str_lit(key)),
        op: TokenKind::FatArrow,
        right: Box::new(Expr::Literal(Value::TRUE)),
        form: BinaryForm::ColonPairTrue,
    }
}

/// A parsed `rak-command` before pipeline-stage lowering decides `:capture`,
/// `:piped`, `:stdin`, and `:stage`.
pub(super) struct ParsedCommand {
    raw_name: String,
    forced: bool,
    tilde_expr: Option<(Expr, usize)>,
    parsed_args: Vec<Expr>,
    redirs: Vec<Expr>,
    words: Vec<String>,
    pub(super) offset: usize,
}

impl ParsedCommand {
    /// Lower this parsed command into its runtime call expression.
    // Cost: O(a + w), a = alias chain length, w = argument/redirection count.
    pub(super) fn lower(
        self,
        capture: bool,
        piped: bool,
        stdin: Option<Expr>,
        stage_offset: Option<usize>,
    ) -> Result<Expr, PError> {
        let (name, forced, prefix, expanded_any) =
            expand_aliases(self.raw_name.clone(), self.forced);
        let mut args: Vec<Expr> = prefix.iter().map(|w| str_lit(w)).collect();
        args.extend(self.parsed_args);
        let mut all_words = prefix;
        all_words.extend(self.words);

        let mut extra: Vec<Expr> = Vec::new();
        if let Some(prev) = stdin {
            extra.push(named_arg("stdin", prev));
        }
        if piped {
            extra.push(named_bool("piped"));
        }

        let capture_lit = Expr::Literal(Value::int(i64::from(capture)));
        let ast = if !forced
            && expanded_any
            && is_known(&name)
            && !is_topical_routine(&name)
            && !is_rak_builtin(&name)
            && name != "ls"
        {
            if !self.redirs.is_empty() {
                return Err(PError::fatal(format!(
                    "The alias for the rak routine {name} cannot be redirected"
                )));
            }
            if !extra.is_empty() {
                return Err(PError::fatal(format!(
                    "The alias for the rak routine {name} cannot be a pipeline stage"
                )));
            }
            Expr::Call {
                name: Symbol::intern(&name),
                args,
                listop: false,
            }
        } else if !forced && is_topical_routine(&name) {
            if !self.redirs.is_empty() {
                return Err(PError::fatal(format!("{name} cannot be redirected")));
            }
            let mut call_args = vec![Expr::CodeVar(name)];
            call_args.extend(args);
            call_args.extend(extra);
            call_args.push(named_arg("topic", Expr::Var("_".to_string())));
            runtime_call("RAK-TOPICAL-CALL", call_args)
        } else if !forced && name == "cd" {
            runtime_call("RAK-CD", args)
        } else if !forced && name == "ls" {
            if !self.redirs.is_empty() {
                let mut call_args = vec![capture_lit];
                call_args.extend(args);
                call_args.extend(self.redirs);
                call_args.extend(extra);
                runtime_call("RAK-LS-REDIRECTED", call_args)
            } else {
                runtime_call("RAK-LS", args)
            }
        } else if !forced && is_rak_builtin(&name) {
            if !self.redirs.is_empty() {
                return Err(PError::fatal(format!("{name} cannot be redirected")));
            }
            let mut call_args = vec![Expr::CodeVar(format!("RAK-BUILTIN-{name}"))];
            call_args.extend(args);
            call_args.extend(extra);
            call_args.push(named_arg("topic", Expr::Var("_".to_string())));
            runtime_call("RAK-TOPICAL-CALL", call_args)
        } else if !forced && name == "type" {
            let mut name_exprs = Vec::with_capacity(all_words.len());
            let mut known_exprs = Vec::with_capacity(all_words.len());
            let mut alias_exprs = Vec::with_capacity(all_words.len());
            for w in &all_words {
                name_exprs.push(str_lit(w));
                known_exprs.push(Expr::Literal(Value::int(i64::from(is_known(w)))));
                alias_exprs.push(str_lit(
                    lookup_alias(w).as_ref().map_or("", |d| d.text.as_str()),
                ));
            }
            runtime_call(
                "RAK-TYPE",
                vec![
                    Expr::ArrayLiteral(name_exprs),
                    Expr::ArrayLiteral(known_exprs),
                    capture_lit,
                    Expr::ArrayLiteral(alias_exprs),
                ],
            )
        } else {
            let cmd_expr = match self.tilde_expr {
                Some((t_expr, tilde_len)) => {
                    Expr::StringInterpolation(vec![t_expr, str_lit(&self.raw_name[tilde_len..])])
                }
                None => str_lit(&name),
            };
            let mut call_args = vec![cmd_expr, capture_lit];
            call_args.extend(args);
            call_args.extend(self.redirs);
            call_args.extend(extra);
            if let Some(off) = stage_offset {
                call_args.push(named_arg("stage", Expr::Literal(Value::int(off as i64))));
            }
            return Ok(runtime_call("RAK-RUN-COMMAND", call_args));
        };
        Ok(match stage_offset {
            Some(off) => runtime_call(
                "RAK-COUNT",
                vec![Expr::Literal(Value::int(off as i64)), ast],
            ),
            None => ast,
        })
    }
}

/// Parse rak's `rak-command` parts starting at `input`.
// Cost: O(n), n = length of the command.
pub(super) fn parse_command_parts(input: &str) -> Option<PResult<'_, ParsedCommand>> {
    let offset = crate::parser::memo::source_offset(input);
    let mut forced = false;
    let mut tilde_expr: Option<(Expr, usize)> = None;
    let (head_end, raw_name) = if let Some(after_caret) = input.strip_prefix('^') {
        let len = identifier_len(after_caret)?;
        forced = true;
        (1 + len, &after_caret[..len])
    } else if input.starts_with("./") || input.starts_with("../") {
        let start = if input.starts_with("../") { 3 } else { 2 };
        let tail = input[start..]
            .find(|c: char| !is_cmd_path_char(c))
            .unwrap_or(input.len() - start);
        forced = true;
        let end = start + tail;
        (end, &input[..end])
    } else if let Some((after_tilde, t_expr)) = tilde(input)
        && after_tilde.starts_with('/')
    {
        let tail = after_tilde
            .find(|c: char| !is_cmd_path_char(c))
            .unwrap_or(after_tilde.len());
        forced = true;
        let tilde_len = input.len() - after_tilde.len();
        tilde_expr = Some((t_expr, tilde_len));
        let end = tilde_len + tail;
        (end, &input[..end])
    } else if input.starts_with('/')
        && input[1..].chars().next().is_some_and(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '_' | '.' | '+' | ',' | '@' | '%' | ':' | '=' | '-')
        })
    {
        let tail = input[1..]
            .find(|c: char| !is_cmd_path_char(c))
            .unwrap_or(input.len() - 1);
        let end = 1 + tail;
        let abs = &input[..end];
        let after = &input[end..];
        let delim = after.is_empty()
            || after.chars().next().is_some_and(|c| {
                c.is_whitespace() || ";})".contains(c) || (super::in_pipe() && c == '|')
            });
        if !delim || !Path::new(abs).metadata().is_ok_and(|m| !m.is_dir()) {
            return None;
        }
        forced = true;
        (end, abs)
    } else {
        let len = identifier_len(input)?;
        let word = &input[..len];
        let after = &input[len..];
        if tr_quote_follows(after) || after.starts_with('(') || !is_command(word) {
            return None;
        }
        (len, word)
    };

    let mut rest = &input[head_end..];
    // `<!before <[\w\-']>>`
    if rest
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '\''))
    {
        return None;
    }

    let mut parsed_args: Vec<Expr> = Vec::new();
    let mut redirs: Vec<Expr> = Vec::new();
    let mut words: Vec<String> = Vec::new();
    loop {
        let g = hws_len(rest);
        if g == 0 {
            break;
        }
        let after_ws = &rest[g..];
        if after_ws.starts_with('|') && !after_ws.starts_with("||") {
            if super::in_pipe() {
                rest = after_ws;
                break;
            }
            return None;
        }
        match parse_rak_redir(after_ws) {
            Ok(Some((after_redir, pair))) => {
                redirs.push(pair);
                rest = after_redir;
                continue;
            }
            Ok(None) => {}
            Err(e) => return Some(Err(e)),
        }
        match parse_rak_arg(after_ws) {
            Ok(Some((after_arg, arg_expr, raw))) => {
                parsed_args.push(arg_expr);
                words.push(raw);
                rest = after_arg;
            }
            Ok(None) => break,
            Err(e) => return Some(Err(e)),
        }
    }

    let rest = &rest[hws_len(rest)..];
    if !at_cmd_end(rest) {
        return None;
    }

    Some(Ok((
        rest,
        ParsedCommand {
            raw_name: raw_name.to_string(),
            forced,
            tilde_expr,
            parsed_args,
            redirs,
            words,
            offset,
        },
    )))
}

/// Parse rak's `rak-command` starting at `input`.
// Cost: O(n), n = length of the command statement.
fn parse_rak_command(input: &str, capture: bool) -> Option<PResult<'_, Expr>> {
    let (rest, parsed) = match parse_command_parts(input)? {
        Ok(ok) => ok,
        Err(e) => return Some(Err(e)),
    };
    Some(match parsed.lower(capture, false, None, None) {
        Ok(expr) => Ok((rest, expr)),
        Err(e) => Err(e),
    })
}

/// In rak mode, a statement starting with `alias ...` or a command (`capture = 0`).
// Cost: O(n), n = length of the statement.
pub(crate) fn command_statement(input: &str) -> Option<PResult<'_, Stmt>> {
    if !super::is_rak_mode() {
        return None;
    }
    if let Some(res) = parse_rak_alias(input, false) {
        return Some(res.map(|(rest, expr)| (rest, Stmt::Expr(expr))));
    }
    parse_rak_command(input, false).map(|res| res.map(|(rest, expr)| (rest, Stmt::Expr(expr))))
}

/// In rak mode, a parenthesized `(alias ...)` or `(command ...)` (`capture = 1`).
// Cost: O(n), n = length of the parenthesized expression.
pub(crate) fn command_in_parens(input: &str) -> Option<PResult<'_, Expr>> {
    if !super::is_rak_mode() {
        return None;
    }
    let parsed = parse_rak_alias(input, true).or_else(|| parse_rak_command(input, true))?;
    match parsed {
        Ok((rest, expr)) => {
            let after_ws = match crate::parser::helpers::ws(rest) {
                Ok((r, _)) => r,
                Err(e) => return Some(Err(e)),
            };
            let after_close = after_ws.strip_prefix(')')?;
            Some(Ok((after_close, expr)))
        }
        Err(e) => Some(Err(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::rak::UnitModeGuard;

    #[test]
    fn status_vars_only_in_rak_mode() {
        {
            let _raku = UnitModeGuard::enter(false);
            assert!(status_var("$?").is_none());
            assert!(status_var("@?").is_none());
        }
        let _rak = UnitModeGuard::enter(true);
        assert!(matches!(status_var("$?;"), Some((";", _))));
        assert!(matches!(status_var("@? "), Some((" ", _))));
        assert!(status_var("$?FILE").is_none());
        assert!(status_var("@?LINE").is_none());
    }

    #[test]
    fn alias_splitting_groups_quotes() {
        assert_eq!(alias_split("echo \"x  y\"").unwrap(), vec!["echo", "x  y"]);
        assert_eq!(alias_split("a 'b c' d").unwrap(), vec!["a", "b c", "d"]);
        assert!(alias_split("'unclosed").is_err());
    }

    #[test]
    fn keywords_are_never_commands() {
        assert!(!is_command("if"));
        assert!(!is_command("my"));
        assert!(!is_command("say"));
        assert!(is_command("cd"));
        assert!(is_command("type"));
        assert!(is_command("ls"));
    }
}
