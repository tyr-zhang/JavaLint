//! Team-defined Lua rules from `.javalint/rules/*.lua`.
//!
//! A script declares a metadata table and a `check` function; the engine
//! hands it the file's syntax tree as plain Lua tables. Node tables expose
//! `kind`, `text` (first 200 chars), `line`/`col` (1-based),
//! `end_line`/`end_col`, `children` (recursive), `start`/`finish` (byte
//! offsets). `ctx.path` is the file path; `ctx:report(line, message)`
//! records a finding. The script runs in a sandboxed Lua 5.4 state
//! (coroutine/table/string/math only — no io/os/debug); a script error
//! skips that file for that rule and is reported on stderr — it never
//! aborts the run. Example:
//!
//! ```lua
//! RULE = { id = "no-system-exit", severity = "error",
//!          description = "业务代码禁止直接退出 JVM" }
//! local function visit(node, fn)
//!   fn(node)
//!   for _, child in ipairs(node.children or {}) do visit(child, fn) end
//! end
//! function check(ctx)
//!   visit(ctx.root, function(node)
//!     if node.kind == "method_invocation" and node.text:find("%.exit%(") then
//!       ctx:report(node.line, "业务代码禁止直接退出 JVM")
//!     end
//!   end)
//! end
//! ```

use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use mlua::{Function, Lua, StdLib, Table, Value};

use javalint_core::{Category, Pass, RawFinding, Rule, RuleContext, RuleMeta, Severity};

const MAX_NODES: usize = 50_000;
const MAX_DEPTH: usize = 24;
const MAX_TEXT: usize = 200;

/// Fixed preamble executed before every user script: wires up findings
/// collection so report() has no Rust-side closure.
const PREAMBLE: &str = r#"
__findings = {}
function __report(a, b, c)
  local line, message
  if type(a) == "table" then line, message = b, c else line, message = a, b end
  table.insert(__findings, {line = line, message = message})
end
function __collect()
  return __findings
end
"#;

struct LuaRule {
    meta: &'static RuleMeta,
    source: String,
}

impl Rule for LuaRule {
    fn meta(&self) -> &'static RuleMeta {
        self.meta
    }

    fn pass(&self) -> Pass {
        Pass::File
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let lua = match new_sandbox() {
            Ok(lua) => lua,
            Err(err) => {
                eprintln!(
                    "javalint: lua rule `{}`: cannot start Lua: {err}",
                    self.meta.id
                );
                return vec![];
            }
        };
        let full = format!("{PREAMBLE}\n{}", self.source);
        if let Err(err) = lua.load(&full).exec() {
            eprintln!(
                "javalint: lua rule `{}` failed on {} (script): {err}",
                self.meta.id,
                ctx.source.path.display()
            );
            return vec![];
        }
        let check: Function = match lua.globals().get("check") {
            Ok(f) => f,
            Err(_) => {
                eprintln!(
                    "javalint: lua rule `{}` defines no check() — skipped for {}",
                    self.meta.id,
                    ctx.source.path.display()
                );
                return vec![];
            }
        };

        let ctx_table: Table = match lua.create_table() {
            Ok(t) => t,
            Err(err) => {
                eprintln!("javalint: lua rule `{}`: {err}", self.meta.id);
                return vec![];
            }
        };
        ctx_table
            .set("path", ctx.source.path.display().to_string())
            .ok();
        let report: Function = match lua.globals().get("__report") {
            Ok(f) => f,
            Err(err) => {
                eprintln!("javalint: lua rule `{}`: {err}", self.meta.id);
                return vec![];
            }
        };
        ctx_table.set("report", report).ok();
        let mut budget = MAX_NODES;
        let root = match node_to_table(&lua, ctx.tree.root_node(), ctx.text(), 0, &mut budget) {
            Ok(root) => root,
            Err(err) => {
                eprintln!("javalint: lua rule `{}`: tree error {err}", self.meta.id);
                return vec![];
            }
        };
        ctx_table.set("root", root).ok();

        if let Err(err) = check.call::<()>(ctx_table) {
            eprintln!(
                "javalint: lua rule `{}` failed on {} (check): {err}",
                self.meta.id,
                ctx.source.path.display()
            );
            return vec![];
        }

        let collect: Function = match lua.globals().get("__collect") {
            Ok(f) => f,
            Err(err) => {
                eprintln!("javalint: lua rule `{}`: {err}", self.meta.id);
                return vec![];
            }
        };
        let mut findings = Vec::new();
        if let Ok(Value::Table(list)) = collect.call::<Value>(()) {
            for item in list.sequence_values::<Table>().flatten() {
                let line: usize = item.get("line").unwrap_or(0);
                let message: String = item.get("message").unwrap_or_default();
                if line >= 1 && line <= ctx.source.line_count() {
                    let range = ctx.source.line_range(line);
                    let indent = ctx.text()[range.clone()].len()
                        - ctx.text()[range.clone()].trim_start().len();
                    findings.push(RawFinding::new(range.start + indent..range.end, message));
                }
            }
        }
        findings
    }
}

fn new_sandbox() -> Result<Lua> {
    // Coroutine + table + string + math only: no io, no os, no debug.
    let stdlib = StdLib::COROUTINE | StdLib::TABLE | StdLib::STRING | StdLib::MATH;
    Lua::new_with(stdlib, mlua::LuaOptions::default())
        .map_err(|err| anyhow::anyhow!("lua start: {err}"))
}

fn node_to_table(
    lua: &Lua,
    node: tree_sitter::Node<'_>,
    text: &str,
    depth: usize,
    budget: &mut usize,
) -> std::result::Result<Table, mlua::Error> {
    if *budget == 0 || depth > MAX_DEPTH {
        return lua.create_table(); // empty stand-in beyond the caps
    }
    *budget -= 1;
    let table = lua.create_table()?;
    let range = node.byte_range();
    let node_text = &text[range.clone()];
    table.set("kind", node.kind())?;
    table.set(
        "text",
        if node_text.len() > MAX_TEXT {
            let mut cut = MAX_TEXT;
            while !node_text.is_char_boundary(cut) {
                cut -= 1;
            }
            &node_text[..cut]
        } else {
            node_text
        },
    )?;
    table.set("line", node.start_position().row + 1)?;
    table.set("col", node.start_position().column + 1)?;
    table.set("end_line", node.end_position().row + 1)?;
    table.set("end_col", node.end_position().column + 1)?;
    table.set("start", range.start)?;
    table.set("finish", range.end)?;

    let children_list = lua.create_table()?;
    let mut cursor = node.walk();
    for (i, child) in node.children(&mut cursor).enumerate() {
        children_list.set(i + 1, node_to_table(lua, child, text, depth + 1, budget)?)?;
    }
    table.set("children", children_list)?;
    Ok(table)
}

/// Reads `RULE`/`check` globals from a `.lua` file and returns the rule.
/// A script without a `RULE` table (e.g. a fully commented template) is
/// skipped silently; a script with broken syntax or a missing `check` is
/// a load error.
pub fn load_lua_rule(path: &Path) -> Result<Option<Arc<dyn Rule>>> {
    let source = std::fs::read_to_string(path)
        .with_context(|| format!("cannot read lua rule {}", path.display()))?;
    let lua = new_sandbox().context("cannot start Lua")?;
    lua.load(&source)
        .exec()
        .map_err(|err| anyhow::anyhow!("invalid lua rule {}: {err}", path.display()))?;
    let rule_table: Option<Table> = lua.globals().get("RULE").map_err(anyhow_err)?;
    let Some(rule_table) = rule_table else {
        return Ok(None); // template/comment-only file
    };
    let id: String = rule_table
        .get("id")
        .map_err(|err| anyhow::anyhow!("lua rule: RULE.id required: {err}"))?;
    let severity = match rule_table
        .get::<Option<String>>("severity")
        .map_err(anyhow_err)?
    {
        None => Severity::Warning,
        Some(raw) => match raw.as_str() {
            "error" => Severity::Error,
            "warning" => Severity::Warning,
            other => anyhow::bail!("lua rule `{id}`: bad severity `{other}`"),
        },
    };
    let description: String = rule_table
        .get::<Option<String>>("description")
        .map_err(anyhow_err)?
        .unwrap_or_else(|| format!("Matched lua rule `{id}`."));
    let check: Option<Function> = lua.globals().get("check").map_err(anyhow_err)?;
    if check.is_none() {
        anyhow::bail!("lua rule `{id}`: `check(ctx)` function is required");
    }
    let meta: &'static RuleMeta = Box::leak(Box::new(RuleMeta {
        id: leak(&id),
        category: Category::Custom,
        default_severity: severity,
        description: leak(&description),
        docs: "",
    }));
    Ok(Some(Arc::new(LuaRule { meta, source })))
}

fn anyhow_err(err: mlua::Error) -> anyhow::Error {
    anyhow::anyhow!("{err}")
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

/// Reads every `*.lua` under `dir` as team-defined rules.
pub fn load_lua_rules(dir: &Path) -> Result<Vec<Arc<dyn Rule>>> {
    let mut out = Vec::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    let mut entries: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "lua"))
        .collect();
    entries.sort();
    for path in entries {
        if let Some(rule) = load_lua_rule(&path)? {
            out.push(rule);
        }
    }
    Ok(out)
}
