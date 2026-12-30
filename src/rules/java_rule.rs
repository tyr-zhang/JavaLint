//! `kind = "java"` rules: high-level declarative rules expressed in Java
//! concepts (`class`, `method`, `field`, `call`, `new`, `annotation`,
//! `import`, `catch`) — no tree-sitter node names or scripting required.

use anyhow::{bail, Context, Result};
use regex::Regex;
use tree_sitter::Node;

use crate::diagnostic::Diagnostic;
use crate::source::{
    child_of_kind, invoked_name, node_annotations, node_modifiers, node_text, simple_name,
};
use crate::symbols::{normalize_type_name, Symbols};

use super::{each_node, CheckCtx};

const VALID_TARGETS: &[&str] = &[
    "class",
    "interface",
    "enum",
    "record",
    "method",
    "constructor",
    "field",
    "call",
    "new",
    "annotation",
    "import",
    "catch",
];

#[derive(Debug)]
pub struct JavaRule {
    target: String,
    names: Vec<String>,
    name_pattern: Option<Regex>,
    not_name_pattern: Option<Regex>,
    modifiers: Vec<String>,
    not_modifiers: Vec<String>,
    has_annotation: Vec<String>,
    not_annotation: Vec<String>,
    types: Vec<String>,
    receivers: Vec<String>,
    in_annotation: Vec<String>,
    not_in_annotation: Vec<String>,
    in_class_pattern: Option<Regex>,
    not_in_class_pattern: Option<Regex>,
    import_pattern: Option<Regex>,
    max_lines: Option<usize>,
    empty: Option<bool>,
}

impl JavaRule {
    pub fn from_params(params: &toml::Value) -> Result<Self> {
        let Some(table) = params.as_table() else {
            bail!("kind \"java\" requires a `target` parameter");
        };
        let target = table
            .get("target")
            .and_then(toml::Value::as_str)
            .context(
                "kind \"java\" requires a `target` string (e.g. \"method\", \"call\", \"field\")",
            )?
            .to_string();
        if !VALID_TARGETS.contains(&target.as_str()) {
            bail!(
                "unknown target {target:?} for kind \"java\" (expected one of: {})",
                VALID_TARGETS.join(", ")
            );
        }

        let allowed_keys = [
            "target",
            "name",
            "names",
            "name_pattern",
            "not_name_pattern",
            "modifiers",
            "not_modifiers",
            "has_annotation",
            "not_annotation",
            "type",
            "types",
            "receiver",
            "receivers",
            "in_annotation",
            "not_in_annotation",
            "in_class_pattern",
            "not_in_class_pattern",
            "import_pattern",
            "max_lines",
            "empty",
        ];
        for key in table.keys() {
            if !allowed_keys.contains(&key.as_str()) {
                bail!("unknown parameter {key:?} for kind \"java\"");
            }
        }

        let mut names = string_list(table, "names")?;
        names.extend(string_list(table, "name")?);

        let mut types = string_list(table, "types")?;
        types.extend(string_list(table, "type")?);

        let mut receivers = string_list(table, "receivers")?;
        receivers.extend(string_list(table, "receiver")?);

        let max_lines = match table.get("max_lines") {
            Some(v) => {
                let n = v
                    .as_integer()
                    .and_then(|i| usize::try_from(i).ok())
                    .context("`max_lines` must be a non-negative integer")?;
                Some(n)
            }
            None => None,
        };
        let empty = match table.get("empty") {
            Some(v) => Some(v.as_bool().context("`empty` must be a boolean")?),
            None => None,
        };

        Ok(Self {
            target,
            names,
            name_pattern: opt_regex(table, "name_pattern")?,
            not_name_pattern: opt_regex(table, "not_name_pattern")?,
            modifiers: string_list(table, "modifiers")?,
            not_modifiers: string_list(table, "not_modifiers")?,
            has_annotation: string_list(table, "has_annotation")?,
            not_annotation: string_list(table, "not_annotation")?,
            types,
            receivers,
            in_annotation: string_list(table, "in_annotation")?,
            not_in_annotation: string_list(table, "not_in_annotation")?,
            in_class_pattern: opt_regex(table, "in_class_pattern")?,
            not_in_class_pattern: opt_regex(table, "not_in_class_pattern")?,
            import_pattern: opt_regex(table, "import_pattern")?,
            max_lines,
            empty,
        })
    }

    pub fn check(
        &self,
        rule_id: &str,
        message: &str,
        fix: Option<&str>,
        ctx: &CheckCtx<'_>,
        symbols: &Symbols,
        out: &mut Vec<Diagnostic>,
    ) {
        let kinds: &[&str] = match self.target.as_str() {
            "class" => &["class_declaration"],
            "interface" => &["interface_declaration"],
            "enum" => &["enum_declaration"],
            "record" => &["record_declaration"],
            "method" => &["method_declaration"],
            "constructor" => &["constructor_declaration", "compact_constructor_declaration"],
            "field" => &["field_declaration"],
            "call" => &["method_invocation"],
            "new" => &["object_creation_expression"],
            "annotation" => &["marker_annotation", "annotation"],
            "import" => &["import_declaration"],
            "catch" => &["catch_clause"],
            _ => return,
        };

        for kind in kinds {
            each_node(ctx.root, kind, &mut |node| {
                if self.matches_node(node, ctx, symbols) {
                    ctx.report_with_fix(rule_id, node, message, fix.map(str::to_string), None, out);
                }
            });
        }
    }

    fn matches_node(&self, node: Node<'_>, ctx: &CheckCtx<'_>, symbols: &Symbols) -> bool {
        let text = &ctx.source.text;

        // 1. Name matching
        if !self.names.is_empty() || self.name_pattern.is_some() || self.not_name_pattern.is_some()
        {
            let candidates = extract_names(self.target.as_str(), node, text);
            if candidates.is_empty() {
                return false;
            }
            if !self.names.is_empty()
                && !candidates
                    .iter()
                    .any(|cand| self.names.iter().any(|wanted| wanted == cand))
            {
                return false;
            }
            if let Some(re) = &self.name_pattern {
                if !candidates.iter().any(|cand| re.is_match(cand)) {
                    return false;
                }
            }
            if let Some(re) = &self.not_name_pattern {
                if candidates.iter().any(|cand| re.is_match(cand)) {
                    return false;
                }
            }
        }

        // 2. Import pattern matching
        if let Some(re) = &self.import_pattern {
            let raw = node_text(node, text)
                .trim()
                .strip_prefix("import")
                .unwrap_or("")
                .trim()
                .trim_start_matches("static ")
                .trim()
                .trim_end_matches(';')
                .trim();
            if !re.is_match(raw) {
                return false;
            }
        }

        // 3. Modifiers
        if !self.modifiers.is_empty() || !self.not_modifiers.is_empty() {
            let mods = node_modifiers(node, text);
            for required in &self.modifiers {
                if !mods.iter().any(|m| m == required) {
                    return false;
                }
            }
            for forbidden in &self.not_modifiers {
                if mods.iter().any(|m| m == forbidden) {
                    return false;
                }
            }
        }

        // 4. Annotations directly on this node
        if !self.has_annotation.is_empty() || !self.not_annotation.is_empty() {
            let anns = node_annotations(node, text);
            for required in &self.has_annotation {
                let req = simple_name(required);
                if !anns.contains(&req) {
                    return false;
                }
            }
            for forbidden in &self.not_annotation {
                let forb = simple_name(forbidden);
                if anns.contains(&forb) {
                    return false;
                }
            }
        }

        // 5. Type matching (field type, method return type, `new Type(...)`, call receiver type)
        if !self.types.is_empty() {
            let Some(ty) = extract_type(self.target.as_str(), node, text, symbols) else {
                return false;
            };
            if !self
                .types
                .iter()
                .any(|wanted| type_matches_simple_or_fqn(&ty, wanted, symbols))
            {
                return false;
            }
        }

        // 6. Receiver matching (for `target = "call"`)
        if !self.receivers.is_empty()
            && !call_matches_receiver(node, text, symbols, &self.receivers)
        {
            return false;
        }

        // 7. Enclosing annotation context
        if !self.in_annotation.is_empty() || !self.not_in_annotation.is_empty() {
            let enclosing = enclosing_annotations(node, text);
            for required in &self.in_annotation {
                let req = simple_name(required);
                if !enclosing.contains(&req) {
                    return false;
                }
            }
            for forbidden in &self.not_in_annotation {
                let forb = simple_name(forbidden);
                if enclosing.contains(&forb) {
                    return false;
                }
            }
        }

        // 8. Enclosing class name pattern
        if self.in_class_pattern.is_some() || self.not_in_class_pattern.is_some() {
            let class_name = enclosing_type_name(node, text);
            if let Some(re) = &self.in_class_pattern {
                if !class_name.is_some_and(|name| re.is_match(name)) {
                    return false;
                }
            }
            if let Some(re) = &self.not_in_class_pattern {
                if class_name.is_some_and(|name| re.is_match(name)) {
                    return false;
                }
            }
        }

        // 9. Line length limit on node
        if let Some(max) = self.max_lines {
            let start = ctx.source.line_col(node.start_byte()).0;
            let end = ctx.source.line_col(node.end_byte()).0;
            if end < start + max {
                return false;
            }
        }

        // 10. Empty block check
        if let Some(expect_empty) = self.empty {
            let Some(block) = child_of_kind(node, "block") else {
                return false;
            };
            let mut cursor = block.walk();
            let has_stmt = block
                .children(&mut cursor)
                .any(|c| c.is_named() && !c.kind().contains("comment"));
            let is_empty = !has_stmt;
            if is_empty != expect_empty {
                return false;
            }
        }

        true
    }
}

pub fn call_matches_receiver(
    node: Node<'_>,
    text: &str,
    symbols: &Symbols,
    receivers: &[String],
) -> bool {
    if let Some(object) = node.child_by_field_name("object") {
        let obj_text = node_text(object, text).trim();
        let obj_simple = simple_name(obj_text);
        if receivers
            .iter()
            .any(|wanted| wanted == obj_text || simple_name(wanted) == obj_simple)
        {
            return true;
        }
        // Check declared type of receiver expression (e.g. `restTemplate.getForObject(...)`).
        if let Some(ty) = symbols.expr_type(object, text) {
            if receivers
                .iter()
                .any(|wanted| type_matches_simple_or_fqn(&ty, wanted, symbols))
            {
                return true;
            }
        }
        return false;
    }

    // Unqualified call: check static imports (`import static java.lang.Thread.sleep;`).
    if let Some(method_name) = invoked_name(node, text) {
        if let Some(owner) = symbols.static_import_owner(method_name) {
            let owner_simple = simple_name(owner);
            if receivers
                .iter()
                .any(|wanted| wanted == owner || simple_name(wanted) == owner_simple)
            {
                return true;
            }
        }
        for owner in symbols.static_wildcard_owners() {
            let owner_simple = simple_name(owner);
            if receivers
                .iter()
                .any(|wanted| wanted == owner || simple_name(wanted) == owner_simple)
            {
                return true;
            }
        }
    }
    false
}

fn extract_names<'text>(target: &str, node: Node<'_>, text: &'text str) -> Vec<&'text str> {
    match target {
        "call" => invoked_name(node, text).into_iter().collect(),
        "new" => node
            .child_by_field_name("type")
            .map(|ty| {
                let raw = node_text(ty, text);
                let head = raw.split('<').next().unwrap_or(raw).trim();
                simple_name(head)
            })
            .into_iter()
            .collect(),
        "annotation" => {
            let raw = node_text(node, text);
            let name = raw
                .trim_start_matches('@')
                .split(['(', ' ', '\t', '\n'])
                .next()
                .unwrap_or("");
            if name.is_empty() {
                Vec::new()
            } else {
                vec![simple_name(name)]
            }
        }
        "field" => {
            let mut out = Vec::new();
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.kind() == "variable_declarator" {
                    if let Some(name) = child
                        .child_by_field_name("name")
                        .or_else(|| child_of_kind(child, "identifier"))
                    {
                        out.push(node_text(name, text));
                    }
                }
            }
            out
        }
        "import" => {
            let raw = node_text(node, text)
                .trim()
                .strip_prefix("import")
                .unwrap_or("")
                .trim()
                .trim_start_matches("static ")
                .trim()
                .trim_end_matches(';')
                .trim();
            if raw.is_empty() {
                Vec::new()
            } else {
                vec![raw, simple_name(raw)]
            }
        }
        _ => node
            .child_by_field_name("name")
            .map(|n| node_text(n, text))
            .into_iter()
            .collect(),
    }
}

fn extract_type(target: &str, node: Node<'_>, text: &str, symbols: &Symbols) -> Option<String> {
    match target {
        "field" | "method" | "new" => {
            let ty = node.child_by_field_name("type")?;
            Some(normalize_type_name(node_text(ty, text)))
        }
        "call" => {
            let obj = node.child_by_field_name("object")?;
            symbols
                .expr_type(obj, text)
                .or_else(|| Some(normalize_type_name(node_text(obj, text))))
        }
        _ => None,
    }
}

fn type_matches_simple_or_fqn(actual: &str, expected: &str, symbols: &Symbols) -> bool {
    if expected.contains('.') {
        if simple_name(expected) != actual {
            return false;
        }
        if let Some(imported) = symbols.resolve_import(actual) {
            return imported == expected;
        }
        let pkg = expected.rsplit_once('.').map(|(p, _)| p).unwrap_or("");
        return pkg == "java.lang" || symbols.wildcard_imports().iter().any(|w| w == pkg);
    }
    actual == expected
}

fn enclosing_annotations<'text>(node: Node<'_>, text: &'text str) -> Vec<&'text str> {
    let mut out = Vec::new();
    let mut current = Some(node);
    while let Some(cur) = current {
        if matches!(
            cur.kind(),
            "method_declaration"
                | "constructor_declaration"
                | "class_declaration"
                | "interface_declaration"
                | "enum_declaration"
                | "record_declaration"
                | "field_declaration"
        ) {
            out.extend(node_annotations(cur, text));
        }
        current = cur.parent();
    }
    out
}

fn enclosing_type_name<'text>(node: Node<'_>, text: &'text str) -> Option<&'text str> {
    let mut current = Some(node);
    while let Some(cur) = current {
        if matches!(
            cur.kind(),
            "class_declaration"
                | "interface_declaration"
                | "enum_declaration"
                | "record_declaration"
        ) {
            if let Some(name) = cur.child_by_field_name("name") {
                return Some(node_text(name, text));
            }
        }
        current = cur.parent();
    }
    None
}

fn string_list(table: &toml::map::Map<String, toml::Value>, key: &str) -> Result<Vec<String>> {
    let Some(value) = table.get(key) else {
        return Ok(Vec::new());
    };
    if let Some(single) = value.as_str() {
        return Ok(vec![single.to_string()]);
    }
    let arr = value
        .as_array()
        .with_context(|| format!("`{key}` must be a string or array of strings"))?;
    arr.iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .with_context(|| format!("`{key}` must contain only strings"))
        })
        .collect()
}

fn opt_regex(table: &toml::map::Map<String, toml::Value>, key: &str) -> Result<Option<Regex>> {
    let Some(value) = table.get(key) else {
        return Ok(None);
    };
    let raw = value
        .as_str()
        .with_context(|| format!("`{key}` must be a regex string"))?;
    Ok(Some(
        Regex::new(raw).with_context(|| format!("invalid regex in `{key}`"))?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RuleSettings;
    use crate::source::{parse, SourceFile};

    #[test]
    fn catches_private_transactional_method() {
        let src = concat!(
            "class OrderService {\n",
            "  @Transactional\n",
            "  private void save() {}\n",
            "  @Transactional\n",
            "  public void update() {}\n",
            "}\n",
        );
        let source = SourceFile::new("OrderService.java".into(), src.into());
        let parsed = parse(&source);
        let symbols = Symbols::collect(parsed.tree.root_node(), &source.text);
        let settings = RuleSettings::default();
        let ctx = CheckCtx {
            source: &source,
            root: parsed.tree.root_node(),
            settings: &settings,
            symbols: &symbols,
            java_version: None,
        };
        let params: toml::Value = toml::from_str(
            "target = 'method'\nhas_annotation = ['Transactional']\nmodifiers = ['private']\n",
        )
        .unwrap();
        let rule = JavaRule::from_params(&params).unwrap();
        let mut out = Vec::new();
        rule.check(
            "no-private-tx",
            "msg",
            Some("make public"),
            &ctx,
            &symbols,
            &mut out,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].line, 2);
        assert_eq!(out[0].fix.as_deref(), Some("make public"));
    }

    #[test]
    fn catches_call_inside_transactional_method() {
        let src = concat!(
            "class Svc {\n",
            "  RestTemplate restTemplate;\n",
            "  @Transactional\n",
            "  void bad() { restTemplate.getForObject(\"url\", String.class); }\n",
            "  void ok() { restTemplate.getForObject(\"url\", String.class); }\n",
            "}\n",
        );
        let source = SourceFile::new("Svc.java".into(), src.into());
        let parsed = parse(&source);
        let symbols = Symbols::collect(parsed.tree.root_node(), &source.text);
        let settings = RuleSettings::default();
        let ctx = CheckCtx {
            source: &source,
            root: parsed.tree.root_node(),
            settings: &settings,
            symbols: &symbols,
            java_version: None,
        };
        let params: toml::Value = toml::from_str(
            "target = 'call'\nreceiver = 'RestTemplate'\nin_annotation = ['Transactional']\n",
        )
        .unwrap();
        let rule = JavaRule::from_params(&params).unwrap();
        let mut out = Vec::new();
        rule.check(
            "no-http-in-tx",
            "no http in tx",
            None,
            &ctx,
            &symbols,
            &mut out,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].line, 4);
    }
}
