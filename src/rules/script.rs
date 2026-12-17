//! `kind = "script"` rules: sandboxed Lua 5.4 with a precomputed AST view.
//!
//! Scripts define a global `check(ctx)` function. The context exposes:
//! `ctx:all(kind)`, `ctx:type_of(node)`, `ctx:line(n)`, `ctx:report(node|line, msg)`,
//! `ctx.text`, and `ctx.path`. Node tables have `kind`, `text`, `line`, `col`,
//! `byte`, and `children`. No Rust callbacks are exposed to Lua: all data is
//! materialised into tables before the script runs, and reports are collected
//! in a Lua table afterwards.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use anyhow::anyhow;
use mlua::{HookTriggers, Lua, LuaOptions, StdLib, Table, VmState};
use tree_sitter::Node;

use crate::diagnostic::Diagnostic;
use crate::source::SourceFile;

use super::CheckCtx;

const PREAMBLE: &str = r#"
__found = {}
function __report(line, col, msg)
  table.insert(__found, { line = line or 1, col = col or 1, msg = msg })
end
Context = {}
Context.__index = Context
function Context:all(kind) return self._nodes[kind] or {} end
function Context:type_of(node) return self._types[node.text] end
function Context:line(n) return self._lines[n] end
function Context:report(node, msg)
  if type(node) == "table" then
    __report(node.line or 1, node.col or 1, msg)
  else
    __report(node or 1, 1, msg)
  end
end
"#;

const MAX_NODES: usize = 4000;
const MAX_DEPTH: usize = 8;
const MAX_INSTRUCTIONS: usize = 500_000;

#[derive(Debug)]
pub struct ScriptRule {
    pub source: String,
    pub label: String,
}

impl ScriptRule {
    pub fn validate(&self) -> anyhow::Result<()> {
        let lua = new_lua().map_err(lua_error)?;
        lua.load(PREAMBLE).exec().map_err(lua_error)?;
        lua.load(&self.source)
            .set_name(self.label.clone())
            .into_function()
            .map_err(|error| anyhow!("compiling {}: {error}", self.label))?;
        Ok(())
    }
}

#[derive(Debug)]
struct Finding {
    line: usize,
    column: usize,
    message: Option<String>,
}

pub fn apply(
    rule_id: &str,
    message: &str,
    rule: &ScriptRule,
    ctx: &CheckCtx<'_>,
    out: &mut Vec<Diagnostic>,
) {
    match run(rule, ctx) {
        Ok(findings) => {
            for finding in findings {
                let text = finding
                    .message
                    .filter(|text| !text.is_empty())
                    .unwrap_or_else(|| message.to_string());
                ctx.report_at(rule_id, finding.line, finding.column, text, None, out);
            }
        }
        Err(error) => eprintln!(
            "javalint: script rule {rule_id} failed on {}: {error}",
            ctx.source.path.display()
        ),
    }
}

fn run(rule: &ScriptRule, ctx: &CheckCtx<'_>) -> mlua::Result<Vec<Finding>> {
    let lua = new_lua()?;
    let instructions = Arc::new(AtomicUsize::new(0));
    let hook_counter = Arc::clone(&instructions);
    lua.set_hook(
        HookTriggers::new().every_nth_instruction(1000),
        move |_, _| {
            let used = hook_counter.fetch_add(1000, Ordering::Relaxed) + 1000;
            if used > MAX_INSTRUCTIONS {
                return Err(mlua::Error::RuntimeError(
                    "script instruction budget exceeded".into(),
                ));
            }
            Ok(VmState::Continue)
        },
    );
    lua.load(PREAMBLE).exec()?;

    let mut budget = 0usize;
    let mut by_kind: HashMap<String, Vec<Table>> = HashMap::new();
    push_node(&lua, ctx.root, ctx.source, 0, &mut budget, &mut by_kind)?;

    let nodes = lua.create_table()?;
    for (kind, entries) in by_kind {
        let array = lua.create_table()?;
        for (index, entry) in entries.into_iter().enumerate() {
            array.set(index + 1, entry)?;
        }
        nodes.set(kind, array)?;
    }
    let types = lua.create_table()?;
    for (name, ty) in ctx.symbols.iter() {
        types.set(name.as_str(), ty.as_str())?;
    }
    let lines = lua.create_table()?;
    for (index, line) in (1..=ctx.source.line_count())
        .map(|number| ctx.source.line_text(number))
        .enumerate()
    {
        lines.set(index + 1, line)?;
    }

    let context = lua.create_table()?;
    context.set("_nodes", nodes)?;
    context.set("_types", types)?;
    context.set("_lines", lines)?;
    context.set("text", ctx.source.text.as_str())?;
    context.set("path", ctx.source.path.to_string_lossy().into_owned())?;
    let meta: Table = lua.globals().get("Context")?;
    context.set_metatable(Some(meta));

    lua.load(&rule.source).set_name(rule.label.clone()).exec()?;
    let check: mlua::Function = lua.globals().get("check").map_err(|_| {
        mlua::Error::RuntimeError("script must define a global check(ctx) function".into())
    })?;
    check.call::<()>(context)?;

    let found: Table = lua.globals().get("__found")?;
    let mut out = Vec::new();
    for entry in found.sequence_values::<Table>() {
        let entry = entry?;
        out.push(Finding {
            line: entry.get("line")?,
            column: entry.get("col")?,
            message: entry.get("msg")?,
        });
    }
    Ok(out)
}

fn push_node(
    lua: &Lua,
    node: Node<'_>,
    source: &SourceFile,
    depth: usize,
    budget: &mut usize,
    by_kind: &mut HashMap<String, Vec<Table>>,
) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    table.set("kind", node.kind())?;
    table.set("text", truncate(&source.text[node.byte_range()], 200))?;
    let (line, column) = source.line_col(node.start_byte());
    table.set("line", line)?;
    table.set("col", column)?;
    table.set("byte", node.start_byte())?;

    *budget += 1;
    let children = lua.create_table()?;
    if depth < MAX_DEPTH && *budget < MAX_NODES {
        let mut cursor = node.walk();
        for (index, child) in node.children(&mut cursor).enumerate() {
            if *budget >= MAX_NODES {
                break;
            }
            let child_table = push_node(lua, child, source, depth + 1, budget, by_kind)?;
            children.set(index + 1, child_table)?;
        }
    }
    table.set("children", children)?;
    if *budget <= MAX_NODES {
        by_kind
            .entry(node.kind().to_string())
            .or_default()
            .push(table.clone());
    }
    Ok(table)
}

fn truncate(text: &str, max: usize) -> &str {
    if text.chars().count() <= max {
        return text;
    }
    &text[..text
        .char_indices()
        .nth(max)
        .map_or(text.len(), |(index, _)| index)]
}

fn new_lua() -> mlua::Result<Lua> {
    Lua::new_with(
        StdLib::COROUTINE | StdLib::TABLE | StdLib::STRING | StdLib::MATH,
        LuaOptions::default(),
    )
}

fn lua_error(error: mlua::Error) -> anyhow::Error {
    anyhow!("{error}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RuleSettings;
    use crate::source::parse;
    use crate::symbols::Symbols;

    fn context<'a>(
        source: &'a SourceFile,
        parsed: &'a crate::source::ParsedFile,
        symbols: &'a Symbols,
        settings: &'a RuleSettings,
    ) -> CheckCtx<'a> {
        CheckCtx {
            source,
            root: parsed.tree.root_node(),
            settings,
            symbols,
        }
    }

    #[test]
    fn script_can_report_from_all_nodes() {
        let source = SourceFile::new(
            "A.java".into(),
            "class A { void f() { System.out.println(1); } }".into(),
        );
        let parsed = parse(&source);
        let symbols = Symbols::collect(parsed.tree.root_node(), &source.text);
        let settings = RuleSettings::default();
        let ctx = context(&source, &parsed, &symbols, &settings);
        let rule = ScriptRule {
            source: concat!(
                "function check(ctx)\n",
                "  for _, node in ipairs(ctx:all('method_invocation')) do\n",
                "    ctx:report(node, 'script finding')\n",
                "  end\n",
                "end\n",
            )
            .into(),
            label: "test.lua".into(),
        };
        let mut out = Vec::new();
        apply("custom-script", "default", &rule, &ctx, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].rule, "custom-script");
    }

    #[test]
    fn script_can_use_declared_types() {
        let source = SourceFile::new(
            "A.java".into(),
            "class A { void f(Integer count) { if (count == 1) {} } }".into(),
        );
        let parsed = parse(&source);
        let symbols = Symbols::collect(parsed.tree.root_node(), &source.text);
        let settings = RuleSettings::default();
        let ctx = context(&source, &parsed, &symbols, &settings);
        let rule = ScriptRule {
            source: concat!(
                "function check(ctx)\n",
                "  for _, node in ipairs(ctx:all('identifier')) do\n",
                "    if node.text == 'count' and ctx:type_of(node) == 'Integer' then\n",
                "      ctx:report(node, 'boxed comparison candidate')\n",
                "    end\n",
                "  end\n",
                "end\n",
            )
            .into(),
            label: "types.lua".into(),
        };
        let mut out = Vec::new();
        apply("custom-types", "default", &rule, &ctx, &mut out);
        // Both the declaration and the use are identifier nodes.
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn broken_script_is_reported_not_fatal() {
        let source = SourceFile::new("A.java".into(), "class A {}".into());
        let parsed = parse(&source);
        let symbols = Symbols::collect(parsed.tree.root_node(), &source.text);
        let settings = RuleSettings::default();
        let ctx = context(&source, &parsed, &symbols, &settings);
        let rule = ScriptRule {
            source: "function check(ctx) error('boom') end".into(),
            label: "bad.lua".into(),
        };
        let mut out = Vec::new();
        apply("bad-script", "default", &rule, &ctx, &mut out);
        assert!(out.is_empty());
    }
}
