//! javalint: compile first, lint second, configured entirely from `.javalint/`.

mod compile;
mod config;
mod diagnostic;
mod discover;
mod rules;
mod source;
mod symbols;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};

use compile::CompileReport;
use diagnostic::{exit_code, render_json, render_text, Diagnostic, Phase, Severity};
use rules::{ActiveRule, BUILTIN_RULES};
use source::{first_error_node, parse, SourceFile};

/// Compile-first Java linter with project-local rules.
#[derive(Parser)]
#[command(name = "javalint", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Java files or directories to check (default: current directory).
    paths: Vec<PathBuf>,

    /// Output format.
    #[arg(long, value_enum, default_value = "text")]
    format: Format,

    /// Skip javac and lint from parser output only.
    #[arg(long)]
    no_compile: bool,

    /// Fail on warnings as well as errors.
    #[arg(long)]
    strict: bool,

    /// Scaffold `.javalint/` in the current directory.
    #[arg(long)]
    init: bool,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Format {
    Text,
    Json,
}

#[derive(Subcommand)]
enum Command {
    /// List built-in rules and project-local custom rules.
    Rules,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("javalint: {error:#}");
            ExitCode::from(2)
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode> {
    let cwd = std::env::current_dir()?;
    if cli.init {
        let written = config::init(&cwd)?;
        if written.is_empty() {
            println!("javalint: .javalint/ already configured; nothing to do");
        } else {
            for path in written {
                println!("created {}", path.display());
            }
        }
        return Ok(ExitCode::SUCCESS);
    }

    let start = cli
        .paths
        .first()
        .map(PathBuf::as_path)
        .unwrap_or_else(|| std::path::Path::new("."));
    let loaded = config::discover(start)?;
    let active = rules::resolve(&loaded.config.lint, &loaded.root, loaded.path.is_none())
        .with_context(|| {
            loaded
                .path
                .as_ref()
                .map(|path| format!("in {}", path.display()))
                .unwrap_or_else(|| "in default configuration".to_string())
        })?;

    if let Some(Command::Rules) = cli.command {
        for meta in BUILTIN_RULES {
            println!(
                "{:<28} {:<12} {:<8} {}",
                meta.id,
                meta.category,
                meta.default_severity.as_str(),
                meta.description
            );
        }
        for rule in &active {
            if let ActiveRule::Custom { rule, .. } = rule {
                println!(
                    "{:<28} {:<12} {:<8} custom rule",
                    rule.id,
                    "custom",
                    rule.severity.as_str()
                );
            }
        }
        println!(
            "\nStrategies: {}. Active in this project: {} of {} rules (preset {}).",
            rules::presets().join(", "),
            active.len(),
            BUILTIN_RULES.len(),
            loaded.config.lint.preset
        );
        return Ok(ExitCode::SUCCESS);
    }

    let targets = if cli.paths.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        cli.paths.clone()
    };
    let files = discover::java_files(&targets)?;
    if files.is_empty() {
        eprintln!("javalint: no .java files found under the given targets");
        return Ok(ExitCode::SUCCESS);
    }

    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    if !cli.no_compile {
        let report: CompileReport = compile::run(&files, &loaded.config.compile, &loaded.root)?;
        diagnostics.extend(report.diagnostics);
    }

    for file in &files {
        let source = match SourceFile::read(file) {
            Ok(source) => source,
            Err(error) => {
                eprintln!("javalint: skipped {}: {error}", file.display());
                continue;
            }
        };
        let parsed = parse(&source);
        if parsed.has_error && cli.no_compile {
            if let Some(node) = first_error_node(&parsed.tree) {
                let (line, column) = source.line_col(node.start_byte());
                diagnostics.push(Diagnostic::new(
                    Phase::Lint,
                    Some(source.path.clone()),
                    line,
                    column,
                    Severity::Error,
                    "syntax-error",
                    "Java syntax error detected by the parser (javac compile phase disabled).",
                ));
            }
        }
        let symbols = symbols::Symbols::collect(parsed.tree.root_node(), &source.text);
        rules::check_file(&active, &source, &parsed, &symbols, &mut diagnostics);
    }

    diagnostics.sort_by_key(Diagnostic::sort_key);
    diagnostics.dedup();
    let code = exit_code(&diagnostics, cli.strict);
    match cli.format {
        Format::Text => print!(
            "{}",
            render_text(&diagnostics, &cwd, files.len(), active.len(), cli.strict,)
        ),
        Format::Json => print!(
            "{}",
            render_json(&diagnostics, files.len(), active.len(), cli.strict)?
        ),
    }
    Ok(ExitCode::from(code))
}
