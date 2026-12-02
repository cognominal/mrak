//! mrak: rak's pipelines (`a | b | c`) and lone `.` formatter, as in rak's
//! grammar (`rak-pipeline`, `rak-pipe-first`, `rak-pipe-sep`, `rak-stage`,
//! `rak-pipe-ahead`, `rak-term-end`, `term:sym<rak-format>`, `rak-format-end`
//! in `src/Rak/Grammar.nqp`) and actions (`rak-pipeline`, `term:sym<rak-format>`
//! in `src/Rak/Actions.nqp`).

use crate::ast::{Expr, ParamDef, RoutineDeclarator, Stmt};
use crate::parser::helpers::ws;
use crate::parser::parse_result::{PError, PResult};
use crate::symbol::Symbol;
use crate::value::Value;

use super::command::{
    ParsedCommand, at_cmd_end, hws_len, is_known_routine, is_reads_routine, named_bool,
    parse_command_parts,
};
use super::naked::{identifier_len, tr_quote_follows};
use super::redirect::{filename, looks_like_word_list, runtime_call, str_lit, touches};

/// Whether `input` starts with a `.` terminator of the lone `.` formatter
/// (`rak-format-end`: end of statement/group/argument, pipe, redirection, or
/// spaced comment).
// Cost: O(g), g = horizontal whitespace length.
fn at_format_end(after_dot: &str) -> bool {
    let g = hws_len(after_dot);
    let tail = &after_dot[g..];
    if tail.is_empty() || tail.starts_with([';', ',', '}', ')', ']', '\n', '\r', '>']) {
        return true;
    }
    if tail.starts_with('|') && !tail.starts_with("||") {
        return true;
    }
    g >= 1 && tail.starts_with('#')
}

/// In rak mode, a lone `.` is `RAK-FORMAT($_)` when followed by
/// [`at_format_end`]. Tried ahead of `.ident`/topic method calls.
// Cost: O(g), g = horizontal whitespace length after `.`.
pub(crate) fn format_term(input: &str) -> Option<PResult<'_, Expr>> {
    if !super::is_rak_mode() {
        return None;
    }
    let after = input.strip_prefix('.')?;
    if !at_format_end(after) {
        return None;
    }
    Some(Ok((
        after,
        runtime_call("RAK-FORMAT", vec![Expr::Var("_".to_string())]),
    )))
}

/// Wrap `expr` in `RAK-COUNT(offset, expr)`.
// Cost: O(1).
fn counted(offset: usize, expr: Expr) -> Expr {
    runtime_call(
        "RAK-COUNT",
        vec![Expr::Literal(Value::int(offset as i64)), expr],
    )
}

/// Consume one `rak-pipe-sep`:
/// `\h* '|' <!before '|'> \h* <!before \v>`
/// `| \h* '|' <!before '|'> \h* \v \s*`
/// `| \h* \v \h* '|' <!before '|'> \h*`
// Cost: O(g), g = skipped whitespace length.
fn rak_pipe_sep(input: &str) -> Option<&str> {
    let g = hws_len(input);
    let r = &input[g..];
    if let Some(after_pipe) = r.strip_prefix('|')
        && !after_pipe.starts_with('|')
    {
        let r2 = &after_pipe[hws_len(after_pipe)..];
        if r2.starts_with(['\n', '\r']) {
            let nl = if r2.starts_with("\r\n") { 2 } else { 1 };
            let (after_ws, _) = ws(&r2[nl..]).ok()?;
            return Some(after_ws);
        }
        return Some(r2);
    }
    if r.starts_with(['\n', '\r']) {
        let nl = if r.starts_with("\r\n") { 2 } else { 1 };
        let after_nl = &r[nl..];
        let after_indent = &after_nl[hws_len(after_nl)..];
        if let Some(after_pipe) = after_indent.strip_prefix('|')
            && !after_pipe.starts_with('|')
        {
            return Some(&after_pipe[hws_len(after_pipe)..]);
        }
    }
    None
}

/// Whether the byte at `pos` ends a term that is not a bare word: a variable,
/// number, method name, closing bracket, or quote (`rak-term-end`).
// Cost: O(w), w = length of trailing word/number before `pos`.
fn rak_term_end(bytes: &[u8], pos: usize) -> bool {
    let c = bytes[pos];
    if matches!(c, b')' | b']' | b'}' | b'"' | b'\'' | b'>') {
        return true;
    }
    if !(c.is_ascii_alphanumeric() || c == b'_') {
        return false;
    }
    let mut w = pos as isize;
    let mut digits = true;
    while w >= 0 {
        let b = bytes[w as usize];
        if !(b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
            break;
        }
        if !b.is_ascii_digit() {
            digits = false;
        }
        w -= 1;
    }
    digits
        || (w >= 0
            && matches!(
                bytes[w as usize],
                b'$' | b'@' | b'%' | b'&' | b'~' | b'#' | b'.' | b'>' | b'!' | b'*'
            ))
}

/// Fast pre-check mirroring `<?before \N*? [ '|' | \v \h* '|' ]>`.
// Cost: O(l), l = length of current line (plus leading indent of the next line).
fn has_pipe_candidate(input: &str) -> bool {
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'|' {
            return true;
        }
        if b == b'\n' || b == b'\r' {
            i += 1;
            if b == b'\r' && bytes.get(i) == Some(&b'\n') {
                i += 1;
            }
            while i < bytes.len() && matches!(bytes[i], b' ' | b'\t') {
                i += 1;
            }
            return bytes.get(i) == Some(&b'|') && bytes.get(i + 1) != Some(&b'|');
        }
        i += 1;
    }
    false
}

/// Whether a pipe follows in this statement outside brackets, quotes, regexes,
/// and comments, on this line or continuing onto the next line (`rak-pipe-ahead`).
// Cost: O(s), s = length up to statement end.
fn rak_pipe_ahead(input: &str) -> bool {
    let bytes = input.as_bytes();
    let n = bytes.len();
    let mut i = 0;
    let mut depth = 0usize;
    while i < n {
        let c = bytes[i];
        if matches!(c, b'(' | b'[' | b'{') {
            depth += 1;
        } else if matches!(c, b')' | b']' | b'}') {
            if depth == 0 {
                return false;
            }
            depth -= 1;
        } else if matches!(c, b'\'' | b'"')
            && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_'))
        {
            i += 1;
            while i < n && bytes[i] != c {
                if bytes[i] == b'\\' && i + 1 < n {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            if i >= n {
                return false;
            }
        } else if depth == 0 {
            if c == b';' {
                return false;
            }
            let mut p = i as isize - 1;
            while p >= 0 && matches!(bytes[p as usize], b' ' | b'\t') {
                p -= 1;
            }
            if c == b'#' && (i + 1 >= n || bytes[i + 1].is_ascii_whitespace()) {
                while i + 1 < n && !matches!(bytes[i + 1], b'\n' | b'\r') {
                    i += 1;
                }
            } else if c == b'/' && (p < 0 || !rak_term_end(bytes, p as usize)) {
                let mut w = i as isize - 1;
                while w >= 0
                    && (bytes[w as usize].is_ascii_alphanumeric()
                        || matches!(bytes[w as usize], b'_' | b':'))
                {
                    w -= 1;
                }
                let word = &input[(w + 1) as usize..i];
                let head = word.split(':').next().unwrap_or(word);
                let mut parts = if matches!(head, "s" | "S" | "tr" | "TR") {
                    2
                } else {
                    1
                };
                while parts > 0 {
                    i += 1;
                    while i < n && bytes[i] != b'/' && !matches!(bytes[i], b'\n' | b'\r') {
                        if bytes[i] == b'\\' && i + 1 < n {
                            i += 2;
                        } else {
                            i += 1;
                        }
                    }
                    if i >= n || bytes[i] != b'/' {
                        return false;
                    }
                    parts -= 1;
                }
            } else if c == b'|' {
                if bytes.get(i + 1) == Some(&b'|') {
                    i += 1;
                } else if p >= 0 && p as usize == i - 1 {
                    if !matches!(
                        bytes[p as usize],
                        b'+' | b'~' | b'?' | b'^' | b',' | b'=' | b'|'
                    ) {
                        return true;
                    }
                } else if p >= 0
                    && (i + 1 >= n
                        || bytes[i + 1].is_ascii_whitespace()
                        || rak_term_end(bytes, p as usize))
                {
                    return true;
                }
            } else if matches!(c, b'\n' | b'\r') {
                let mut k = i + 1;
                if c == b'\r' && bytes.get(k) == Some(&b'\n') {
                    k += 1;
                }
                while k < n && matches!(bytes[k], b' ' | b'\t') {
                    k += 1;
                }
                return bytes.get(k) == Some(&b'|') && bytes.get(k + 1) != Some(&b'|');
            }
        }
        i += 1;
    }
    false
}

/// First stage of a parsed pipeline before lowering.
enum FirstStage {
    Load { target: Expr, offset: usize },
    Command(ParsedCommand),
    Expr { expr: Expr, offset: usize },
}

/// Trailing stage of a parsed pipeline before lowering.
enum TailStage {
    Decode {
        kind: &'static str,
        ignore_tags: bool,
        offset: usize,
    },
    Encode {
        format: &'static str,
        offset: usize,
    },
    Format {
        offset: usize,
    },
    Command(ParsedCommand),
    RoutineName {
        name: String,
        offset: usize,
    },
    Expr {
        expr: Expr,
        offset: usize,
    },
}

/// Parse the first stage of a pipeline and return `(after_first_sep, FirstStage)`.
// Cost: O(n), n = length of the first stage.
fn parse_first_stage(input: &str) -> Option<PResult<'_, FirstStage>> {
    let offset = crate::parser::memo::source_offset(input);
    // 1. Input load `<target | ...` (when not a word list `<a b>`).
    if let Some(after_lt) = input.strip_prefix('<')
        && touches(after_lt)
        && !looks_like_word_list(after_lt)
        && let Ok(Some((rest, target, _))) = filename(after_lt, true)
        && let Some(next) = rak_pipe_sep(rest)
    {
        return Some(Ok((next, FirstStage::Load { target, offset })));
    }
    // 2. Command starting the pipeline.
    if let Some(cmd_res) = parse_command_parts(input) {
        let (rest, cmd) = match cmd_res {
            Ok(ok) => ok,
            Err(e) => return Some(Err(e)),
        };
        if let Some(next) = rak_pipe_sep(rest) {
            return Some(Ok((next, FirstStage::Command(cmd))));
        }
    }
    // 3. Leading dotty / topic arrow `.foo | ...` or `->foo | ...`.
    let starts_dotty = (input.starts_with('.') && !input.starts_with(".."))
        || (input.strip_prefix("->").and_then(identifier_len).is_some());
    if starts_dotty
        && let Ok((rest, expr)) = crate::parser::expr::expression(input)
        && let Some(next) = rak_pipe_sep(rest)
    {
        return Some(Ok((next, FirstStage::Expr { expr, offset })));
    }
    // 4. General expression followed by a top-level pipe.
    if rak_pipe_ahead(input)
        && let Ok((rest, expr)) = crate::parser::expr::expression(input)
        && let Some(next) = rak_pipe_sep(rest)
    {
        return Some(Ok((next, FirstStage::Expr { expr, offset })));
    }
    None
}

/// Keyword-like decode stage (`from-json`, `from-jsonl`, `from-yaml [--ignore-tags]`).
// Cost: O(1).
fn parse_decode_stage(input: &str, offset: usize) -> Option<(&str, TailStage)> {
    let (kind, after) = if let Some(r) = input.strip_prefix("from-jsonl") {
        ("from-jsonl", r)
    } else if let Some(r) = input.strip_prefix("from-json") {
        ("from-json", r)
    } else {
        ("from-yaml", input.strip_prefix("from-yaml")?)
    };
    if identifier_cont(after) {
        return None;
    }
    let mut rest = after;
    let mut ignore_tags = false;
    if kind == "from-yaml" {
        let g = hws_len(rest);
        if g > 0
            && let Some(after_flag) = rest[g..].strip_prefix("--ignore-tags")
            && !after_flag
                .chars()
                .next()
                .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
        {
            ignore_tags = true;
            rest = after_flag;
        }
    }
    let rest_after_hws = &rest[hws_len(rest)..];
    if !at_stage_end(rest_after_hws) {
        return None;
    }
    Some((
        rest,
        TailStage::Decode {
            kind,
            ignore_tags,
            offset,
        },
    ))
}

/// Keyword-like encode stage (`to-json`, `to-jsonl`, `to-yaml`, `to-text`).
// Cost: O(1).
fn parse_encode_stage(input: &str, offset: usize) -> Option<(&str, TailStage)> {
    let (format, after) = if let Some(r) = input.strip_prefix("to-jsonl") {
        ("jsonl", r)
    } else if let Some(r) = input.strip_prefix("to-json") {
        ("json", r)
    } else if let Some(r) = input.strip_prefix("to-yaml") {
        ("yaml", r)
    } else {
        ("text", input.strip_prefix("to-text")?)
    };
    if identifier_cont(after) {
        return None;
    }
    let rest_after_hws = &after[hws_len(after)..];
    if !at_stage_end(rest_after_hws) {
        return None;
    }
    Some((after, TailStage::Encode { format, offset }))
}

/// Whether `input` starts with a continuing identifier/hyphen/apostrophe byte.
// Cost: O(1).
fn identifier_cont(input: &str) -> bool {
    input
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '\''))
}

/// Whether `input` is at the end of a pipeline stage (terminator or another pipe).
// Cost: O(1).
fn at_stage_end(input: &str) -> bool {
    at_cmd_end(input) || rak_pipe_sep(input).is_some()
}

/// Parse one pipeline stage (`rak-stage`) after a pipe separator.
// Cost: O(n), n = length of the stage.
fn parse_tail_stage(input: &str) -> PResult<'_, TailStage> {
    let offset = crate::parser::memo::source_offset(input);
    // 1. Decode stage (`from-json`, `from-jsonl`, `from-yaml`).
    if let Some((rest, stage)) = parse_decode_stage(input, offset) {
        return Ok((rest, stage));
    }
    // 2. Encode stage (`to-json`, `to-jsonl`, `to-yaml`, `to-text`).
    if let Some((rest, stage)) = parse_encode_stage(input, offset) {
        return Ok((rest, stage));
    }
    // 3. Lone `.` formatter stage.
    if let Some(after_dot) = input.strip_prefix('.')
        && at_format_end(after_dot)
    {
        return Ok((after_dot, TailStage::Format { offset }));
    }
    // 4. Command / topical / builtin / alias stage.
    if let Some(cmd_res) = parse_command_parts(input) {
        let (rest, cmd) = cmd_res?;
        return Ok((rest, TailStage::Command(cmd)));
    }
    // 5. Bare routine name (`| sort`, `| say`, `| twice`).
    if let Some(len) = identifier_len(input) {
        let name = &input[..len];
        let after = &input[len..];
        if !after.starts_with('(') && !tr_quote_follows(after) && !identifier_cont(after) {
            let after_hws = &after[hws_len(after)..];
            if at_stage_end(after_hws) && is_known_routine(name) {
                return Ok((
                    after,
                    TailStage::RoutineName {
                        name: name.to_string(),
                        offset,
                    },
                ));
            }
        }
    }
    // 6. General expression stage (`map *.a`, `->elems`, `{ $_ + 1 }`, `s/a/_/`, `.users`, ...).
    let (rest, expr) = crate::parser::expr::expression(input)?;
    Ok((rest, TailStage::Expr { expr, offset }))
}

/// Lower an expression stage with decoded input `prev` (`RAK-PIPE-VALUE(prev)`).
// Cost: O(1) AST construction.
fn lower_expr_stage(prev: Expr, expr: Expr, offset: usize) -> Expr {
    let stage_expr = match expr {
        Expr::Call { name, mut args, .. } => {
            let callee = name.resolve();
            let input = if is_reads_routine(&callee) {
                runtime_call("RAK-PIPE-VALUE-FOR", vec![Expr::CodeVar(callee), prev])
            } else {
                runtime_call("RAK-PIPE-VALUE", vec![prev])
            };
            args.push(input);
            Expr::Call {
                name,
                args,
                listop: false,
            }
        }
        callable @ (Expr::AnonSub { .. }
        | Expr::AnonSubParams { .. }
        | Expr::Block(_)
        | Expr::Lambda { .. }) => {
            let input = runtime_call("RAK-PIPE-VALUE", vec![prev]);
            runtime_call("RAK-PIPE-CALL", vec![callable, input])
        }
        ast @ (Expr::Subst { .. }
        | Expr::Transliterate {
            non_destructive: false,
            ..
        }) => {
            let input = runtime_call("RAK-PIPE-VALUE", vec![prev]);
            let mut copy_topic = ParamDef::blank("_".to_string());
            copy_topic.traits = vec!["copy".to_string()];
            copy_topic.block_param = true;
            let per_line = Expr::AnonSubParams {
                params: vec!["_".to_string()],
                param_defs: vec![copy_topic],
                return_type: None,
                body: vec![Stmt::Expr(ast), Stmt::Expr(Expr::Var("_".to_string()))],
                is_rw: false,
                is_raw: false,
                custom_traits: Default::default(),
                is_whatever_code: false,
                declarator: RoutineDeclarator::PointyBlock,
            };
            runtime_call("RAK-PIPE-EACH", vec![per_line, input])
        }
        other => {
            let input = runtime_call("RAK-PIPE-VALUE", vec![prev]);
            Expr::DoStmt(Box::new(Stmt::Given {
                topic: input,
                body: vec![Stmt::Expr(other)],
                is_statement_modifier: false,
                with_kind: None,
            }))
        }
    };
    counted(offset, stage_expr)
}

/// Lower a parsed pipeline (first stage + one or more tail stages) into
/// `RAK-PIPE-END(...)`.
// Cost: O(k), k = total stages in the pipeline.
fn lower_pipeline(
    first: FirstStage,
    stages: Vec<TailStage>,
    capture: bool,
) -> Result<Expr, PError> {
    let last = stages.len() - 1;
    let mut prev = match first {
        FirstStage::Load { target, offset } => counted(
            offset,
            runtime_call("RAK-LOAD", vec![target, str_lit("$"), str_lit("$_")]),
        ),
        FirstStage::Command(cmd) => {
            let off = cmd.offset;
            cmd.lower(true, true, None, Some(off))?
        }
        FirstStage::Expr { expr, offset } => counted(offset, expr),
    };

    for (i, stage) in stages.into_iter().enumerate() {
        let is_final = i == last;
        prev = match stage {
            TailStage::Command(cmd) => {
                let off = cmd.offset;
                let stage_capture = if is_final { capture } else { true };
                cmd.lower(stage_capture, !is_final, Some(prev), Some(off))?
            }
            TailStage::Format { offset } => counted(offset, runtime_call("RAK-FORMAT", vec![prev])),
            TailStage::Encode { format, offset } => {
                let arg = if format == "text" {
                    runtime_call("RAK-PIPE-VALUE", vec![prev, named_bool("raw")])
                } else {
                    runtime_call("RAK-PIPE-VALUE", vec![prev])
                };
                counted(offset, runtime_call("RAK-TO", vec![str_lit(format), arg]))
            }
            TailStage::Decode {
                kind,
                ignore_tags,
                offset,
            } => {
                let input = runtime_call("RAK-PIPE-VALUE", vec![prev, named_bool("raw")]);
                let decoded = match kind {
                    "from-json" => runtime_call("RAK-FROM-JSON", vec![input]),
                    "from-jsonl" => runtime_call("RAK-FROM-JSONL", vec![input]),
                    _ => {
                        let mut args = vec![input];
                        if ignore_tags {
                            args.push(named_bool("ignore-tags"));
                        }
                        runtime_call("RAK-FROM-YAML", args)
                    }
                };
                counted(offset, decoded)
            }
            TailStage::RoutineName { name, offset } => {
                let input = if is_reads_routine(&name) {
                    runtime_call(
                        "RAK-PIPE-VALUE-FOR",
                        vec![Expr::CodeVar(name.clone()), prev],
                    )
                } else {
                    runtime_call("RAK-PIPE-VALUE", vec![prev])
                };
                counted(
                    offset,
                    Expr::Call {
                        name: Symbol::intern(&name),
                        args: vec![input],
                        listop: false,
                    },
                )
            }
            TailStage::Expr { expr, offset } => lower_expr_stage(prev, expr, offset),
        };
    }

    Ok(runtime_call("RAK-PIPE-END", vec![prev]))
}

/// Parse a `rak-pipeline` starting at `input`.
// Cost: O(n), n = length of the pipeline.
fn parse_pipeline(input: &str, capture: bool) -> Option<PResult<'_, Expr>> {
    if !super::is_rak_mode() || !has_pipe_candidate(input) {
        return None;
    }
    let _pipe = super::PipeGuard::enter(true);
    let (mut rest, first) = match parse_first_stage(input)? {
        Ok(ok) => ok,
        Err(e) => return Some(Err(e)),
    };

    let mut stages = Vec::new();
    loop {
        let stage = match parse_tail_stage(rest) {
            Ok((after_stage, st)) => {
                rest = after_stage;
                st
            }
            Err(e) => {
                return if stages.is_empty() && !matches!(first, FirstStage::Command(_)) {
                    None
                } else {
                    Some(Err(e))
                };
            }
        };
        stages.push(stage);
        let after_hws = &rest[hws_len(rest)..];
        if let Some(next) = rak_pipe_sep(after_hws) {
            rest = next;
        } else {
            rest = after_hws;
            break;
        }
    }

    if !at_cmd_end(rest) {
        return None;
    }

    Some(match lower_pipeline(first, stages, capture) {
        Ok(expr) => Ok((rest, expr)),
        Err(e) => Err(e),
    })
}

/// In rak mode, a statement-level pipeline (`capture = 0`).
// Cost: O(n), n = length of the statement.
pub(crate) fn pipeline_statement(input: &str) -> Option<PResult<'_, Stmt>> {
    parse_pipeline(input, false).map(|res| res.map(|(rest, expr)| (rest, Stmt::Expr(expr))))
}

/// In rak mode, a parenthesized pipeline (`capture = 1`): `(cmd | stage)`.
// Cost: O(n), n = length of the parenthesized group.
pub(crate) fn pipeline_in_parens(input: &str) -> Option<PResult<'_, Expr>> {
    let res = parse_pipeline(input, true)?;
    Some(res.and_then(|(rest, expr)| {
        let (rest, _) = ws(rest)?;
        let rest = rest
            .strip_prefix(')')
            .ok_or_else(|| PError::expected("closing ')'"))?;
        Ok((rest, expr))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::rak::UnitModeGuard;

    #[test]
    fn format_term_only_in_rak_mode() {
        {
            let _raku = UnitModeGuard::enter(false);
            assert!(format_term(".").is_none());
            assert!(format_term(".;").is_none());
        }
        let _rak = UnitModeGuard::enter(true);
        assert!(format_term(".").is_some());
        assert!(format_term(".;").is_some());
        assert!(format_term(". >out.txt").is_some());
        assert!(format_term(". | ^cat").is_some());
        assert!(format_term(".foo").is_none());
        assert!(format_term(".1").is_none());
        assert!(format_term("..").is_none());
    }

    #[test]
    fn pipe_ahead_ignores_or_and_regex_alternation() {
        assert!(rak_pipe_ahead("@rows | sort-by size"));
        assert!(rak_pipe_ahead("@rows\n  | sort-by size"));
        assert!(rak_pipe_ahead("('ab', 'cd') | ->grep(/a|x/)"));
        assert!(!rak_pipe_ahead("1 || 2"));
        assert!(!rak_pipe_ahead("say(1 | 2)"));
        assert!(!rak_pipe_ahead("my @x = 1, 2; [|@x, 3]"));
        assert!(!rak_pipe_ahead("/a|b/"));
        assert!(!rak_pipe_ahead("'a|b'"));
    }

    #[test]
    fn pipe_sep_matches_same_line_and_multiline() {
        assert_eq!(rak_pipe_sep(" | foo"), Some("foo"));
        assert_eq!(rak_pipe_sep("|\n  foo"), Some("foo"));
        assert_eq!(rak_pipe_sep("\n  | foo"), Some("foo"));
        assert!(rak_pipe_sep(" || foo").is_none());
    }
}
