mod discover;
mod render;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use anyhow::{Context, Result};
use clap::{Parser, ValueEnum};
use javalint_core::{config, Engine, Rule, RuleSettings};
use rayon::prelude::*;

/// javalint: a fast Java linter.
#[derive(Parser)]
#[command(name = "javalint", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Files or directories to check (default: the current directory).
    paths: Vec<PathBuf>,

    /// Output format.
    #[arg(long, value_enum, default_value = "stylish")]
    format: Format,

    /// Enable additional presets, categories, or rules (overrides config `select`).
    #[arg(long)]
    select: Vec<String>,

    /// Disable categories or rules (added to config `ignore`).
    #[arg(long)]
    ignore: Vec<String>,

    /// Fail (exit 1) when there are warnings, not only errors.
    #[arg(long)]
    strict: bool,

    /// Scaffold `.javalint/javalint.toml` in the current directory.
    #[arg(long)]
    init: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum Format {
    Stylish,
    Json,
    Sarif,
    Checkstyle,
}

#[derive(clap::Subcommand)]
enum Command {
    /// List all available rules with their category and default severity.
    Rules,
    /// Generate markdown documentation pages for all rules.
    GenDocs {
        /// Directory to write <rule-id>.md pages and index.md into.
        output_dir: PathBuf,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("javalint: {err:#}");
            ExitCode::from(2)
        }
    }
}

fn expand_csv(values: &[String]) -> Vec<String> {
    values
        .iter()
        .flat_map(|v| v.split(','))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn run(cli: Cli) -> Result<ExitCode> {
    if cli.init {
        return init_config();
    }

    let mut all = javalint_rules::all_rules();

    match &cli.command {
        Some(Command::Rules) => {
            list_rules(&all, &javalint_rules::presets());
            return Ok(ExitCode::SUCCESS);
        }
        Some(Command::GenDocs { output_dir }) => {
            gen_docs(&all, output_dir)?;
            return Ok(ExitCode::SUCCESS);
        }
        None => {}
    }

    let targets: Vec<PathBuf> = if cli.paths.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        cli.paths.clone()
    };

    let (config_path, file) = discover::config_for(&targets)?.unwrap_or_default();

    // Team-defined rules live beside the config: `.javalint/rules/*.toml`.
    // The directory's configuration is the source of truth for a project.
    let rules_dir = config_path
        .parent()
        .map(|p| p.join("rules"))
        .unwrap_or_default();
    let loaded = javalint_rules::load_rules_dir(&rules_dir)
        .with_context(|| format!("in {}", rules_dir.display()))?;
    all.extend(loaded.rules.clone());

    let select: Vec<String> = if !cli.select.is_empty() {
        expand_csv(&cli.select)
    } else if file.select.is_empty() {
        // With a rules manifest the directory drives enablement; bare runs
        // without one fall back to every built-in rule.
        if loaded.manifest.is_empty() && loaded.rules.is_empty() {
            vec!["recommended".to_string()]
        } else {
            vec![]
        }
    } else {
        file.select.clone()
    };
    let mut ignore = expand_csv(&file.ignore);
    ignore.extend(expand_csv(&cli.ignore));

    let presets = javalint_rules::presets();
    let resolved = config::resolve(
        &select,
        &ignore,
        &file.rules,
        &all,
        &presets,
        &loaded.rules,
        &loaded.manifest,
    )
    .with_context(|| format!("in {}", config_path.display()))?;
    let settings: HashMap<&'static str, RuleSettings> = config::settings_map(&resolved);

    let files = discover::java_files(&targets)?;
    if files.is_empty() {
        eprintln!("javalint: no .java files found under the given targets");
        return Ok(ExitCode::SUCCESS);
    }
    let file_count = files.len();

    let metas: Vec<&'static javalint_core::RuleMeta> = all.iter().map(|r| r.meta()).collect();
    let engine = Arc::new(Engine::new(all));
    let settings = Arc::new(settings);

    let outcomes: Vec<(
        PathBuf,
        Result<Vec<javalint_core::Violation>, std::io::Error>,
    )> = files
        .into_par_iter()
        .map(|path| {
            let result = std::fs::read_to_string(&path).map(|text| {
                let source = javalint_java::SourceFile::new(path.clone(), text);
                let parsed = javalint_java::parse(&source);
                engine.run(&source, &parsed, &settings)
            });
            (path, result)
        })
        .collect();

    let mut results = Vec::new();
    let mut unreadable = Vec::new();
    for (path, outcome) in outcomes {
        match outcome {
            Ok(violations) => results.push((path, violations)),
            Err(err) => unreadable.push((path, err)),
        }
    }
    if !unreadable.is_empty() {
        eprintln!(
            "javalint: {} file(s) could not be read as UTF-8 and were skipped:",
            unreadable.len()
        );
        for (path, err) in &unreadable {
            eprintln!("  {} ({})", path.display(), err);
        }
    }

    let results: Vec<_> = results.into_iter().filter(|(_, v)| !v.is_empty()).collect();
    let rendered: Vec<(&Path, Vec<javalint_core::Violation>)> = results
        .iter()
        .map(|(p, v)| (p.as_path(), v.clone()))
        .collect();

    let (errors, warnings) = match cli.format {
        Format::Stylish => render::stylish(&rendered),
        _ => {
            let count = |s: javalint_core::Severity| {
                rendered
                    .iter()
                    .flat_map(|(_, v)| v.iter())
                    .filter(|v| v.severity == s)
                    .count()
            };
            let summary = render::Summary {
                files_checked: file_count,
                errors: count(javalint_core::Severity::Error),
                warnings: count(javalint_core::Severity::Warning),
            };
            match cli.format {
                Format::Json => render::json(&rendered, &summary),
                Format::Sarif => render::sarif(&rendered, &metas),
                Format::Checkstyle => render::checkstyle(&rendered),
                Format::Stylish => unreachable!("handled above"),
            }
            (summary.errors, summary.warnings)
        }
    };

    if cli.format == Format::Stylish {
        let enabled = settings.len();
        println!(
            "Checked {} file{} with {} rule{}.",
            file_count,
            if file_count == 1 { "" } else { "s" },
            enabled,
            if enabled == 1 { "" } else { "s" },
        );
    }

    let fail = errors > 0 || (cli.strict && warnings > 0);
    Ok(if fail {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn list_rules(all: &[Arc<dyn Rule>], presets: &javalint_core::Presets) {
    let header = format!(
        "{:<32} {:<11} {:<8} {}",
        "RULE", "CATEGORY", "SEVERITY", "DESCRIPTION"
    );
    println!("{header}");
    for rule in all {
        let meta = rule.meta();
        println!(
            "{:<32} {:<11} {:<8} {}",
            meta.id,
            meta.category.name(),
            meta.default_severity.label(),
            meta.description
        );
    }
    println!();
    println!("Presets:");
    println!("  recommended (all rules)");
    let mut names: Vec<_> = presets.keys().copied().collect();
    names.sort();
    for name in names {
        println!("  {} ({} rules)", name, presets[name].len());
    }
}

fn gen_docs(all: &[Arc<dyn Rule>], output_dir: &Path) -> Result<()> {
    std::fs::create_dir_all(output_dir)?;
    let mut index = String::from("# Rules\n\n");
    for category in [
        javalint_core::Category::Naming,
        javalint_core::Category::Style,
        javalint_core::Category::Design,
        javalint_core::Category::Errorprone,
        javalint_core::Category::Unused,
        javalint_core::Category::Security,
    ] {
        index.push_str(&format!(
            "## {}\n\n| Rule | Severity | Description |\n|---|---|---|\n",
            category.name()
        ));
        for rule in all.iter().filter(|r| r.meta().category == category) {
            let meta = rule.meta();
            let doc = meta.docs.trim();
            std::fs::write(
                output_dir.join(format!("{}.md", meta.id)),
                format!("{doc}\n"),
            )?;
            index.push_str(&format!(
                "| [`{}`]({}.md) | {} | {} |\n",
                meta.id,
                meta.id,
                meta.default_severity.label(),
                meta.description
            ));
        }
        index.push('\n');
    }
    std::fs::write(output_dir.join("index.md"), index)?;
    println!(
        "Generated {} rule docs in {}",
        all.len(),
        output_dir.display()
    );
    Ok(())
}

/// Rule-tunable options emitted into generated manifests: (key, toml value).
fn rule_options(id: &str) -> &'static [(&'static str, &'static str)] {
    match id {
        "line-too-long" => &[("max", "120")],
        "method-too-long" => &[("max", "100")],
        "class-too-long" => &[("max", "200")],
        "too-many-parameters" => &[("max", "7")],
        "cyclomatic-complexity" => &[("max", "10")],
        "deep-nesting" => &[("max", "4")],
        "constant-name-upper-snake-case" => {
            &[("allow-names", "[\"log\", \"logger\", \"serialVersionUID\"]")]
        }
        _ => &[],
    }
}

fn init_config() -> Result<ExitCode> {
    let dir = PathBuf::from(javalint_core::config::CONFIG_DIR);
    let path = dir.join(javalint_core::config::CONFIG_FILE);
    if path.exists() {
        anyhow::bail!("{} already exists", path.display());
    }
    std::fs::create_dir_all(&dir)?;
    std::fs::create_dir_all(dir.join("rules"))?;
    // Materialise the real rule manifests: one file per preset, one
    // [[rule]] entry per rule with its default severity and options,
    // a self-documenting header, and a template for custom rules.
    let all = javalint_rules::all_rules();
    for (name, ids) in javalint_rules::presets() {
        let mut body = String::from(
            "# 本文件是项目检查配置的唯一事实来源（--init 生成，可自由修改）。\n#\n# 每个条目 [[rule]] 的字段：\n#   id       规则 ID\n#   severity \"error\" | \"warning\" | \"off\"（off = 关闭该规则）\n#   pattern  可选；填了即为【自定义正则规则】，逐行匹配 Java 源码\n#   message  可选；自定义规则的提示消息\n#   其余键   透传给规则作为参数（见下方 max / allow-names 示例）\n#\n# 禁用一条规则：注释掉整段，或把 severity 改为 \"off\"。\n# 本文件的条目优先于 javalint.toml 的 select/ignore；\n# javalint.toml 的 [rules.<id>] 又优先于本文件。\n\n",
        );
        for id in ids {
            let meta = all.iter().find(|r| r.meta().id == id).map(|r| r.meta());
            let severity = meta
                .map(|m| m.default_severity.label())
                .unwrap_or("warning");
            body.push_str(&format!(
                "[[rule]]\nid = \"{id}\"\nseverity = \"{severity}\"\n"
            ));
            for (key, value) in rule_options(id) {
                body.push_str(&format!("{key} = {value}\n"));
            }
            body.push('\n');
        }
        body.push_str(
            "# ─── 新增自定义规则示例（取消注释即可生效）───\n# [[rule]]\n# id = \"no-system-exit\"\n# severity = \"warning\"\n# pattern = 'System\\.exit\\('\n# message = \"业务代码禁止直接退出 JVM\"\n",
        );
        std::fs::write(dir.join("rules").join(format!("{name}.toml")), body)?;
    }
    std::fs::write(
        &path,
        r#"# javalint configuration — this directory is the source of truth for a project.
# Docs: https://github.com/tyrzhang/JavaLint

# The real rule manifests live in rules/*.toml (checkstyle + security,
# generated by --init). Entries there win over select/ignore here;
# [rules.<id>] below wins over the manifest. To disable a rule, comment
# it out in rules/*.toml, set its severity to "off", or use [rules.<id>].

# Optional extra selection on top of the manifests: presets ("checkstyle",
# "security", "recommended"), category names, or rule IDs.
select = []

# Disable rules or categories entirely (manifest entries win):
# ignore = ["line-too-long"]

# Final per-rule overrides (win over rules/*.toml):
# [rules.empty-catch]
# severity = "warning"
"#,
    )?;
    println!("Created {}", path.display());
    Ok(ExitCode::SUCCESS)
}
