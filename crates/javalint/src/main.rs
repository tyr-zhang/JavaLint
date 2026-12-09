mod discover;
mod render;

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use anyhow::{Context, Result};
use clap::{Parser, ValueEnum};
use javalint_core::{config, Engine, RuleSettings};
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

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Format {
    Stylish,
}

#[derive(clap::Subcommand)]
enum Command {
    /// List all available rules with their category and default severity.
    Rules,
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

fn run(cli: Cli) -> Result<ExitCode> {
    if cli.init {
        return init_config();
    }

    let all = javalint_rules::all_rules();

    if let Some(Command::Rules) = cli.command {
        list_rules(&all);
        return Ok(ExitCode::SUCCESS);
    }

    let targets: Vec<PathBuf> = if cli.paths.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        cli.paths.clone()
    };

    let config = discover::config_for(&targets)?;
    let (config_path, file) = match config {
        Some(found) => found,
        None => (PathBuf::new(), javalint_core::ConfigFile::default()),
    };

    let select: Vec<String> = if !cli.select.is_empty() {
        cli.select.clone()
    } else if file.select.is_empty() {
        vec!["recommended".to_string()]
    } else {
        file.select.clone()
    };
    let mut ignore = file.ignore.clone();
    ignore.extend(cli.ignore.iter().cloned());

    let resolved = config::resolve(&select, &ignore, &file.rules, &all)
        .with_context(|| format!("in {}", config_path.display()))?;
    let settings: HashMap<&'static str, RuleSettings> = config::settings_map(&resolved);

    let files = discover::java_files(&targets)?;
    if files.is_empty() {
        eprintln!("javalint: no .java files found under the given targets");
        return Ok(ExitCode::SUCCESS);
    }

    let file_count = files.len();
    let engine = Arc::new(Engine::new(all));
    let settings = Arc::new(settings);

    let results: Vec<(PathBuf, Vec<javalint_core::Violation>)> = files
        .into_par_iter()
        .filter_map(|path| {
            let source = javalint_java::SourceFile::read(&path).ok()?;
            let parsed = javalint_java::parse(&source);
            let violations = engine.run(&source, &parsed, &settings);
            Some((path, violations))
        })
        .collect();

    let results: Vec<_> = results.into_iter().filter(|(_, v)| !v.is_empty()).collect();
    let rendered: Vec<(&std::path::Path, Vec<javalint_core::Violation>)> = results
        .iter()
        .map(|(p, v)| (p.as_path(), v.clone()))
        .collect();
    let (errors, warnings) = render::Stylish::new().render(&rendered);

    println!(
        "Checked {} file{} with {} rule{}.",
        file_count,
        if file_count == 1 { "" } else { "s" },
        engine.rule_count(),
        if engine.rule_count() == 1 { "" } else { "s" },
    );

    let fail = errors > 0 || (cli.strict && warnings > 0);
    Ok(if fail {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn list_rules(all: &[Arc<dyn javalint_core::Rule>]) {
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
}

fn init_config() -> Result<ExitCode> {
    let dir = PathBuf::from(javalint_core::config::CONFIG_DIR);
    let path = dir.join(javalint_core::config::CONFIG_FILE);
    if path.exists() {
        anyhow::bail!("{} already exists", path.display());
    }
    std::fs::create_dir_all(&dir)?;
    std::fs::write(
        &path,
        r#"# javalint configuration
# Docs: https://github.com/your-org/javalint

# Presets: "recommended". Entries may also be category names
# (naming, style, design, errorprone, unused) or rule IDs.
select = ["recommended"]

# Disable rules or categories entirely:
# ignore = ["line-too-long"]

# Per-rule overrides and options:
# [rules.empty-catch]
# severity = "warning"
"#,
    )?;
    println!("Created {}", path.display());
    Ok(ExitCode::SUCCESS)
}
