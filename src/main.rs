//! javalint: fast Java linter with declarative Java rules for AI agents & teams.

mod compile;
mod config;
mod diagnostic;
mod discover;
mod rule_test;
mod rules;
mod source;
mod suppress;
mod symbols;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};

use compile::CompileReport;
use diagnostic::{
    exit_code, render_compact, render_json, render_text, Diagnostic, Phase, Severity,
};
use rules::{ActiveRule, BUILTIN_RULES};
use source::{first_error_node, format_ast, new_parser, parse, parse_with, SourceFile};
use suppress::Suppressions;

/// Fast Java linter with declarative Java rules, pattern matching, and optional javac compilation.
#[derive(Parser)]
#[command(name = "javalint", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Java files or directories to check (default: current directory).
    paths: Vec<PathBuf>,

    /// Use an explicit config file instead of discovering `.javalint/config.toml`.
    #[arg(short = 'c', long = "config", global = true)]
    config: Option<PathBuf>,

    /// Target Java major version (e.g. 8, 11, 17, 21; overrides config and auto-detection).
    #[arg(long = "java-version", global = true, value_parser = parse_java_version_cli)]
    java_version: Option<u8>,

    /// Output format.
    #[arg(long, value_enum, default_value = "text")]
    format: Format,

    /// Run javac compilation phase before linting (overrides config).
    #[arg(long, conflicts_with = "no_compile")]
    compile: bool,

    /// Skip javac and lint from tree-sitter AST only (default when compile.enabled is false).
    #[arg(long)]
    no_compile: bool,

    /// Fail on warnings as well as errors.
    #[arg(long)]
    strict: bool,

    /// Skip test files (`src/test/**`, `*Test.java`, `*Tests.java`, `*IT.java`, `*TestCase.java`).
    #[arg(long = "ignore-tests", alias = "no-tests")]
    ignore_tests: bool,

    /// Exclude files matching a glob pattern (repeatable, e.g. `--exclude "**/generated/**"`).
    #[arg(long = "exclude")]
    exclude: Vec<String>,

    /// Scaffold `.javalint/` in the target directory (default: current directory).
    #[arg(long)]
    init: bool,

    /// Overwrite existing `.javalint/` scaffold files when used with `--init`.
    #[arg(long, requires = "init")]
    force: bool,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Format {
    Text,
    Compact,
    Json,
}

#[derive(Subcommand)]
enum Command {
    /// List built-in rules and project-local custom rules.
    Rules,
    /// Run rule unit tests annotated with `// expect: <rule-id>`.
    Test {
        /// Test `.java` files or directories (defaults to the directories of declared rule files).
        paths: Vec<PathBuf>,
    },
    /// Print the tree-sitter-java AST of a `.java` file for rule authoring.
    Ast {
        /// Path to the `.java` file to inspect.
        file: PathBuf,
    },
}

fn parse_java_version_cli(raw: &str) -> Result<u8, String> {
    config::parse_java_version(raw).map_err(|e| e.to_string())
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
        let target_dir = cli.paths.first().cloned().unwrap_or_else(|| cwd.clone());
        let written = config::init(&target_dir, cli.force)?;
        if written.is_empty() {
            println!(
                "javalint: {} already configured; use --force to overwrite",
                target_dir.join(config::CONFIG_DIR).display()
            );
        } else {
            for path in written {
                println!("created {}", path.display());
            }
        }
        return Ok(ExitCode::SUCCESS);
    }

    if let Some(Command::Ast { file }) = &cli.command {
        let source =
            SourceFile::read(file).with_context(|| format!("reading {}", file.display()))?;
        let parsed = parse(&source);
        print!("{}", format_ast(parsed.tree.root_node(), &source));
        return Ok(ExitCode::SUCCESS);
    }

    let start = match &cli.command {
        Some(Command::Test { paths }) => paths
            .first()
            .map(PathBuf::as_path)
            .unwrap_or_else(|| Path::new(".")),
        _ => cli
            .paths
            .first()
            .map(PathBuf::as_path)
            .unwrap_or_else(|| Path::new(".")),
    };
    let loaded = match &cli.config {
        Some(path) => config::load_file(path)?,
        None => config::discover(start)?,
    };
    let java_version = loaded.effective_java_version(cli.java_version);
    let active = rules::resolve(&loaded, java_version).with_context(|| {
        loaded
            .path
            .as_ref()
            .map(|path| format!("in {}", path.display()))
            .unwrap_or_else(|| "in default configuration".to_string())
    })?;

    if let Some(Command::Rules) = cli.command {
        let builtin_active = active
            .iter()
            .filter(|r| matches!(r, ActiveRule::Builtin { .. }))
            .count();
        let custom_active = active.len() - builtin_active;
        for meta in BUILTIN_RULES {
            println!(
                "{:<34} {:<12} {:<8} {}",
                meta.id,
                meta.category,
                meta.default_severity.as_str(),
                meta.description
            );
        }
        for rule in &active {
            if let ActiveRule::Custom { rule, .. } = rule {
                println!(
                    "{:<34} {:<12} {:<8} {} ({})",
                    rule.id,
                    "custom",
                    rule.severity.as_str(),
                    rule.message,
                    rule.kind
                );
            }
        }
        println!(
            "\nAll {} built-in rules are enabled by default (disable/retune via [rules.\"<id>\"]). Active in this project: {} rules ({} built-in, {} custom).",
            BUILTIN_RULES.len(),
            active.len(),
            builtin_active,
            custom_active
        );
        return Ok(ExitCode::SUCCESS);
    }

    if let Some(Command::Test { paths }) = &cli.command {
        let mut fixture_dirs: Vec<PathBuf> = Vec::new();
        for path in loaded.resolved_rule_files() {
            if let Some(parent) = path.parent() {
                if !fixture_dirs.contains(&parent.to_path_buf()) {
                    fixture_dirs.push(parent.to_path_buf());
                }
            }
        }
        let summary = rule_test::run(
            paths,
            &loaded.root,
            &fixture_dirs,
            &active,
            java_version,
            loaded.config.lint.allow_ignore_errors,
        )?;
        print!("{}", summary.output);
        return Ok(if summary.failed == 0 {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        });
    }

    let targets = if cli.paths.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        cli.paths.clone()
    };
    let ignore_tests = cli.ignore_tests || loaded.config.lint.ignore_tests;
    let mut exclude_globs = loaded.config.lint.exclude.clone();
    exclude_globs.extend(cli.exclude.iter().cloned());
    let files = discover::filter_files(
        discover::java_files(&targets)?,
        &loaded.root,
        ignore_tests,
        &exclude_globs,
    )?;
    if files.is_empty() {
        eprintln!("javalint: no .java files found under the given targets");
        return Ok(ExitCode::SUCCESS);
    }

    let run_compile = if cli.compile {
        true
    } else if cli.no_compile {
        false
    } else {
        loaded.config.compile.enabled
    };

    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    if run_compile {
        let mut compile_cfg = loaded.config.compile;
        compile_cfg.enabled = true;
        let report: CompileReport = compile::run(&files, &compile_cfg, java_version, &loaded.root)?;
        diagnostics.extend(report.diagnostics);
    }

    let lint_diags = lint_files_parallel(
        &files,
        &loaded.root,
        &active,
        java_version,
        !run_compile,
        loaded.config.lint.allow_ignore_errors,
    );
    diagnostics.extend(lint_diags);

    diagnostics.sort_by_key(Diagnostic::sort_key);
    diagnostics.dedup();
    let code = exit_code(&diagnostics, cli.strict);
    match cli.format {
        Format::Text => print!(
            "{}",
            render_text(&diagnostics, &cwd, files.len(), active.len(), cli.strict)
        ),
        Format::Compact => print!("{}", render_compact(&diagnostics, &cwd)),
        Format::Json => print!(
            "{}",
            render_json(&diagnostics, files.len(), active.len(), cli.strict)?
        ),
    }
    Ok(ExitCode::from(code))
}

/// Lint all discovered files in parallel, reusing one tree-sitter Parser per worker thread.
fn lint_files_parallel(
    files: &[PathBuf],
    root: &Path,
    active: &[ActiveRule],
    java_version: Option<u8>,
    report_parser_syntax_errors: bool,
    allow_ignore_errors: bool,
) -> Vec<Diagnostic> {
    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(files.len().max(1));

    if workers <= 1 || files.len() < 4 {
        return lint_chunk(
            files,
            root,
            active,
            java_version,
            report_parser_syntax_errors,
            allow_ignore_errors,
        );
    }

    let chunk_size = files.len().div_ceil(workers);
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for chunk in files.chunks(chunk_size) {
            handles.push(scope.spawn(move || {
                lint_chunk(
                    chunk,
                    root,
                    active,
                    java_version,
                    report_parser_syntax_errors,
                    allow_ignore_errors,
                )
            }));
        }
        let mut all = Vec::new();
        for handle in handles {
            if let Ok(part) = handle.join() {
                all.extend(part);
            }
        }
        all
    })
}

fn lint_chunk(
    files: &[PathBuf],
    root: &Path,
    active: &[ActiveRule],
    java_version: Option<u8>,
    report_parser_syntax_errors: bool,
    allow_ignore_errors: bool,
) -> Vec<Diagnostic> {
    let mut parser = new_parser();
    let mut diagnostics = Vec::new();
    for file in files {
        let source = match SourceFile::read(file) {
            Ok(source) => source,
            Err(error) => {
                eprintln!("javalint: skipped {}: {error}", file.display());
                continue;
            }
        };
        let parsed = parse_with(&mut parser, &source);
        let suppressions = Suppressions::parse(&source);
        let mut file_diags = Vec::new();

        if parsed.has_error && report_parser_syntax_errors {
            if let Some(node) = first_error_node(&parsed.tree) {
                let (line, column) = source.line_col(node.start_byte());
                file_diags.push(Diagnostic::new(
                    Phase::Lint,
                    Some(source.path.clone()),
                    line,
                    column,
                    Severity::Error,
                    "syntax-error",
                    "Java syntax error detected by the parser.",
                ));
            }
        }

        let symbols = symbols::Symbols::collect(parsed.tree.root_node(), &source.text);
        let rel_path = file.strip_prefix(root).unwrap_or(file);
        rules::check_file(
            active,
            rel_path,
            &source,
            &parsed,
            &symbols,
            java_version,
            &mut file_diags,
        );
        file_diags.retain(|d| !suppressions.is_suppressed(d, allow_ignore_errors));
        diagnostics.extend(file_diags);
    }
    diagnostics
}
