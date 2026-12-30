//! `kind = "script"` rules: sandboxed Lua 5.4 with lazy UserData AST access.
//!
//! Scripts define a global `check(ctx)` function. Unlike eager AST table
//! serialisation, AST nodes are exposed via `mlua::UserData` backed by a flat
//! Rust arena: there is no depth cap, no node count cap, and no text truncation.
//!
//! Context API:
//! - `ctx:all(kind)` -> array of AST nodes
//! - `ctx:type_of(node)` -> lexically scoped declared type or `nil`
//! - `ctx:line(n)` -> 1-based source line
//! - `ctx:report(node|line, msg)` -> emit finding
//! - `ctx.text`, `ctx.path`
//!
//! Node API:
//! - `node.kind`, `node.text`, `node.line`, `node.col`, `node.byte`
//! - `node.parent` -> parent node or `nil`
//! - `node.children` -> array of child nodes
//! - `node:field(name)` -> named field child or `nil`

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::anyhow;
use mlua::{HookTriggers, Lua, LuaOptions, MetaMethod, StdLib, UserData, UserDataMethods, VmState};
use tree_sitter::Node;

use crate::diagnostic::Diagnostic;
use crate::source::SourceFile;

use super::CheckCtx;

const MAX_INSTRUCTIONS: usize = 500_000;

#[derive(Debug)]
pub struct ScriptRule {
    pub source: String,
    pub label: String,
}

impl ScriptRule {
    pub fn validate(&self) -> anyhow::Result<()> {
        let lua = new_lua().map_err(lua_error)?;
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

struct AstNodeData {
    kind: &'static str,
    start_byte: usize,
    end_byte: usize,
    line: usize,
    col: usize,
    parent: Option<usize>,
    children: Vec<usize>,
    fields: Vec<(&'static str, usize)>,
}

struct AstArena {
    source_text: String,
    path: String,
    lines: Vec<String>,
    nodes: Vec<AstNodeData>,
    by_kind: HashMap<&'static str, Vec<usize>>,
    /// (var_name, byte_offset) -> declared type resolved via scoped Symbols.
    scoped_types: HashMap<(String, usize), String>,
    fallback_types: HashMap<String, String>,
    findings: Mutex<Vec<Finding>>,
}

#[derive(Clone)]
struct LuaNode {
    arena: Arc<AstArena>,
    id: usize,
}

impl UserData for LuaNode {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Index, |lua, this, key: String| {
            let data = &this.arena.nodes[this.id];
            match key.as_str() {
                "kind" => Ok(mlua::Value::String(lua.create_string(data.kind)?)),
                "text" => {
                    let slice = &this.arena.source_text[data.start_byte..data.end_byte];
                    Ok(mlua::Value::String(lua.create_string(slice)?))
                }
                "line" => Ok(mlua::Value::Integer(data.line as i64)),
                "col" => Ok(mlua::Value::Integer(data.col as i64)),
                "byte" => Ok(mlua::Value::Integer(data.start_byte as i64)),
                "parent" => match data.parent {
                    Some(pid) => Ok(mlua::Value::UserData(lua.create_userdata(LuaNode {
                        arena: Arc::clone(&this.arena),
                        id: pid,
                    })?)),
                    None => Ok(mlua::Value::Nil),
                },
                "children" => {
                    let table = lua.create_table_with_capacity(data.children.len(), 0)?;
                    for (idx, &cid) in data.children.iter().enumerate() {
                        table.set(
                            idx + 1,
                            LuaNode {
                                arena: Arc::clone(&this.arena),
                                id: cid,
                            },
                        )?;
                    }
                    Ok(mlua::Value::Table(table))
                }
                _ => Ok(mlua::Value::Nil),
            }
        });

        methods.add_method("field", |lua, this, name: String| {
            let data = &this.arena.nodes[this.id];
            for &(fname, cid) in &data.fields {
                if fname == name {
                    return Ok(mlua::Value::UserData(lua.create_userdata(LuaNode {
                        arena: Arc::clone(&this.arena),
                        id: cid,
                    })?));
                }
            }
            Ok(mlua::Value::Nil)
        });
    }
}

#[derive(Clone)]
struct LuaContext {
    arena: Arc<AstArena>,
}

impl UserData for LuaContext {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Index, |lua, this, key: String| {
            match key.as_str() {
                "text" => Ok(mlua::Value::String(
                    lua.create_string(&this.arena.source_text)?,
                )),
                "path" => Ok(mlua::Value::String(lua.create_string(&this.arena.path)?)),
                _ => Ok(mlua::Value::Nil),
            }
        });

        methods.add_method("all", |lua, this, kind: String| {
            let ids = this
                .arena
                .by_kind
                .get(kind.as_str())
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let table = lua.create_table_with_capacity(ids.len(), 0)?;
            for (idx, &id) in ids.iter().enumerate() {
                table.set(
                    idx + 1,
                    LuaNode {
                        arena: Arc::clone(&this.arena),
                        id,
                    },
                )?;
            }
            Ok(table)
        });

        methods.add_method("type_of", |lua, this, target: mlua::Value| {
            if let mlua::Value::UserData(ud) = target {
                if let Ok(node) = ud.borrow::<LuaNode>() {
                    let data = &this.arena.nodes[node.id];
                    let text = &this.arena.source_text[data.start_byte..data.end_byte];
                    if let Some(ty) = this
                        .arena
                        .scoped_types
                        .get(&(text.to_string(), data.start_byte))
                        .or_else(|| this.arena.fallback_types.get(text))
                    {
                        return Ok(mlua::Value::String(lua.create_string(ty)?));
                    }
                }
            }
            Ok(mlua::Value::Nil)
        });

        methods.add_method("line", |lua, this, line_num: usize| {
            if line_num == 0 || line_num > this.arena.lines.len() {
                return Ok(mlua::Value::Nil);
            }
            Ok(mlua::Value::String(
                lua.create_string(&this.arena.lines[line_num - 1])?,
            ))
        });

        methods.add_method(
            "report",
            |_, this, (target, msg): (mlua::Value, Option<String>)| {
                let (line, col) = match target {
                    mlua::Value::UserData(ud) => {
                        if let Ok(node) = ud.borrow::<LuaNode>() {
                            let data = &this.arena.nodes[node.id];
                            (data.line, data.col)
                        } else {
                            (1, 1)
                        }
                    }
                    mlua::Value::Integer(n) => (usize::try_from(n).unwrap_or(1).max(1), 1),
                    mlua::Value::Number(n) => ((n as usize).max(1), 1),
                    _ => (1, 1),
                };
                this.arena
                    .findings
                    .lock()
                    .expect("findings lock")
                    .push(Finding {
                        line,
                        column: col,
                        message: msg,
                    });
                Ok(())
            },
        );
    }
}

pub fn apply(
    rule_id: &str,
    message: &str,
    fix: Option<&str>,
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
                ctx.report_at_with_fix(
                    rule_id,
                    finding.line,
                    finding.column,
                    text,
                    fix.map(str::to_string),
                    None,
                    out,
                );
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

    let arena = Arc::new(build_arena(ctx));
    let context = LuaContext {
        arena: Arc::clone(&arena),
    };

    lua.load(&rule.source).set_name(rule.label.clone()).exec()?;
    let check: mlua::Function = lua.globals().get("check").map_err(|_| {
        mlua::Error::RuntimeError("script must define a global check(ctx) function".into())
    })?;
    check.call::<()>(context)?;

    let findings = std::mem::take(&mut *arena.findings.lock().expect("findings lock"));
    Ok(findings)
}

fn build_arena(ctx: &CheckCtx<'_>) -> AstArena {
    let mut nodes = Vec::new();
    let mut by_kind: HashMap<&'static str, Vec<usize>> = HashMap::new();
    let mut scoped_types: HashMap<(String, usize), String> = HashMap::new();
    let mut fallback_types: HashMap<String, String> = HashMap::new();

    collect_node(
        ctx.root,
        None,
        ctx.source,
        ctx,
        &mut nodes,
        &mut by_kind,
        &mut scoped_types,
        &mut fallback_types,
    );

    let lines = (1..=ctx.source.line_count())
        .map(|n| ctx.source.line_text(n).to_string())
        .collect();

    AstArena {
        source_text: ctx.source.text.clone(),
        path: ctx.source.path.to_string_lossy().into_owned(),
        lines,
        nodes,
        by_kind,
        scoped_types,
        fallback_types,
        findings: Mutex::new(Vec::new()),
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_node(
    node: Node<'_>,
    parent: Option<usize>,
    source: &SourceFile,
    ctx: &CheckCtx<'_>,
    nodes: &mut Vec<AstNodeData>,
    by_kind: &mut HashMap<&'static str, Vec<usize>>,
    scoped_types: &mut HashMap<(String, usize), String>,
    fallback_types: &mut HashMap<String, String>,
) -> usize {
    let id = nodes.len();
    let (line, col) = source.line_col(node.start_byte());
    let kind = node.kind();
    if kind == "identifier" {
        let name = &source.text[node.byte_range()];
        if let Some(ty) = ctx.symbols.type_of_at(name, node.start_byte()) {
            scoped_types.insert((name.to_string(), node.start_byte()), ty.to_string());
            fallback_types
                .entry(name.to_string())
                .or_insert_with(|| ty.to_string());
        }
    }
    nodes.push(AstNodeData {
        kind,
        start_byte: node.start_byte(),
        end_byte: node.end_byte(),
        line,
        col,
        parent,
        children: Vec::new(),
        fields: Vec::new(),
    });
    by_kind.entry(kind).or_default().push(id);

    let mut children = Vec::new();
    let mut fields = Vec::new();
    let mut cursor = node.walk();
    for (idx, child) in node.children(&mut cursor).enumerate() {
        let cid = collect_node(
            child,
            Some(id),
            source,
            ctx,
            nodes,
            by_kind,
            scoped_types,
            fallback_types,
        );
        children.push(cid);
        if let Some(fname) = node.field_name_for_child(idx as u32) {
            fields.push((fname, cid));
        }
    }
    nodes[id].children = children;
    nodes[id].fields = fields;
    id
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
            java_version: None,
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
        apply("custom-script", "default", None, &rule, &ctx, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].rule, "custom-script");
    }

    #[test]
    fn script_handles_deep_nesting_and_parent_navigation() {
        // Depth > 12 (used to be silently truncated at MAX_DEPTH = 8).
        let source = SourceFile::new(
            "Deep.java".into(),
            "class Deep { void f() { if (true) { if (true) { if (true) { if (true) { if (true) { System.out.println(1); } } } } } } }".into(),
        );
        let parsed = parse(&source);
        let symbols = Symbols::collect(parsed.tree.root_node(), &source.text);
        let settings = RuleSettings::default();
        let ctx = context(&source, &parsed, &symbols, &settings);
        let rule = ScriptRule {
            source: concat!(
                "function check(ctx)\n",
                "  for _, node in ipairs(ctx:all('method_invocation')) do\n",
                "    if node.parent ~= nil then\n",
                "      ctx:report(node, node.parent.kind)\n",
                "    end\n",
                "  end\n",
                "end\n",
            )
            .into(),
            label: "deep.lua".into(),
        };
        let mut out = Vec::new();
        apply("deep-script", "default", None, &rule, &ctx, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].message, "expression_statement");
    }

    #[test]
    fn script_can_use_scoped_declared_types() {
        let source = SourceFile::new(
            "A.java".into(),
            "class A { void f(Integer count) { if (count == 1) {} } void g(int count) { if (count == 1) {} } }".into(),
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
                "      ctx:report(node, 'boxed')\n",
                "    end\n",
                "  end\n",
                "end\n",
            )
            .into(),
            label: "types.lua".into(),
        };
        let mut out = Vec::new();
        apply("custom-types", "default", None, &rule, &ctx, &mut out);
        // Only the 2 identifiers in `f` (decl + use), not the 2 in `g`.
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
        apply("bad-script", "default", None, &rule, &ctx, &mut out);
        assert!(out.is_empty());
    }
}
