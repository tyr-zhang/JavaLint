//! End-to-end tests: real javac, real config discovery, real CLI.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Project {
    root: PathBuf,
}

impl Project {
    fn new() -> Self {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "javalint-test-{}-{id}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn write(&self, relative: &str, contents: &str) {
        let path = self.root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, contents).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_javalint"))
            .args(args)
            .current_dir(&self.root)
            .output()
            .unwrap()
    }

    fn stdout(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(
            output.status.success() || output.status.code() == Some(1),
            "stdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

const CONVENTIONS: &str = concat!(
    "@interface Transactional {}\n",
    "class Demo {\n",
    "  @Transactional\n",
    "  void run(Integer count) {\n",
    "    System.out.println(\"hello\");\n",
    "    if (count == 1) { return; }\n",
    "  }\n",
    "}\n",
);

#[test]
fn compile_phase_reports_syntax_errors() {
    let project = Project::new();
    project.write(
        "src/Broken.java",
        "class Broken { void f() { int x = 1 } }\n",
    );
    let output = project.run(&[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout.contains("== compile =="), "{stdout}");
    assert!(stdout.contains("syntax-error"), "{stdout}");
    assert!(stdout.contains("expected"), "{stdout}");
}

#[test]
fn lint_phase_reports_requested_conventions() {
    let project = Project::new();
    project.write("src/Demo.java", CONVENTIONS);
    let output = project.run(&[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1));
    for rule in [
        "system-out-print",
        "transactional-annotation",
        "boxed-number-equality",
    ] {
        assert!(stdout.contains(rule), "missing {rule}: {stdout}");
    }
    assert!(!stdout.contains("== compile =="), "{stdout}");
}

#[test]
fn config_disables_rules_and_overrides_severity() {
    let project = Project::new();
    project.write("src/Demo.java", CONVENTIONS);
    project.write(
        ".javalint/config.toml",
        "[compile]\nenabled = true\n\n[lint]\npreset = \"minimal\"\ndisable = [\"system-out-print\", \"boxed-number-equality\"]\n",
    );
    project.write(
        ".javalint/rules/builtin.toml",
        "[rules.\"transactional-annotation\"]\nseverity = \"error\"\n",
    );
    let stdout = project.stdout(&[]);
    assert!(
        stdout.contains("error [transactional-annotation]"),
        "{stdout}"
    );
    assert!(!stdout.contains("system-out-print"), "{stdout}");
    assert!(!stdout.contains("boxed-number-equality"), "{stdout}");
}

#[test]
fn custom_rules_directory_is_applied_and_json_is_valid() {
    let project = Project::new();
    project.write("src/Demo.java", "class Demo { /* TODO: clean up */ }\n");
    project.write(
        ".javalint/rules/custom/no-todo.toml",
        "[[rule]]\nid = \"no-todo\"\nseverity = \"warning\"\npattern = \"TODO\"\nmessage = \"Remove TODO comments.\"\n",
    );
    let stdout = project.stdout(&["--format", "json"]);
    let report: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    let diagnostics = report["diagnostics"].as_array().unwrap();
    assert!(
        diagnostics
            .iter()
            .any(|entry| entry["rule"] == "no-todo" && entry["line"] == 1),
        "{report}"
    );
    assert_eq!(report["summary"]["files"], 1);
}

#[test]
fn init_scaffolds_rules_directory_without_clobbering() {
    let project = Project::new();
    assert!(project.run(&["--init"]).status.success());
    for file in [
        ".javalint/config.toml",
        ".javalint/rules/builtin.toml",
        ".javalint/rules/custom/README.md",
    ] {
        assert!(project.root.join(file).is_file(), "missing {file}");
    }
    project.write(".javalint/config.toml", "# keep me\n");
    project.run(&["--init"]);
    assert_eq!(
        fs::read_to_string(project.root.join(".javalint/config.toml")).unwrap(),
        "# keep me\n"
    );
}

#[test]
fn no_compile_falls_back_to_parser_syntax_errors() {
    let project = Project::new();
    project.write(
        "src/Broken.java",
        "class Broken { void f() { int x = 1 } }\n",
    );
    let stdout = project.stdout(&["--no-compile"]);
    assert!(stdout.contains("== lint =="), "{stdout}");
    assert!(stdout.contains("syntax-error"), "{stdout}");
}

#[test]
fn paths_with_spaces_reach_javac() {
    let project = Project::new();
    project.write(
        "src/with space/Demo.java",
        "class Demo { void f() { System.out.println(1); } }\n",
    );
    let stdout = project.stdout(&[]);
    assert!(!stdout.contains("javac-error"), "{stdout}");
    assert!(stdout.contains("system-out-print"), "{stdout}");
}

#[test]
fn boxed_equality_ignores_null_comparisons() {
    let project = Project::new();
    project.write(
        "src/Demo.java",
        concat!(
            "class Demo {\n",
            "  void f() {\n",
            "    Integer a = Integer.valueOf(1);\n",
            "    if (a == 1) { return; }\n",
            "    if (a == null) { return; }\n",
            "  }\n",
            "}\n",
        ),
    );
    let stdout = project.stdout(&[]);
    assert_eq!(
        stdout.matches("boxed-number-equality").count(),
        1,
        "{stdout}"
    );
    assert!(!stdout.contains(":5:"), "{stdout}");
}

#[test]
fn missing_dependencies_can_be_downgraded() {
    let project = Project::new();
    project.write("src/Demo.java", "class Demo { Missing value; }\n");
    project.write(
        ".javalint/config.toml",
        "[compile]\nignore_missing_dependencies = true\n",
    );
    let output = project.run(&[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("javac-dependency"), "{stdout}");
}

const BOXED_FIXTURE: &str = concat!(
    "class Demo {\n",
    "  void f(Integer count) {\n",
    "    if (count == 1) { return; }\n",
    "  }\n",
    "}\n",
);

#[test]
fn ast_rule_with_type_predicate_matches_integer_equality() {
    let project = Project::new();
    project.write("src/Demo.java", BOXED_FIXTURE);
    project.write(
        ".javalint/config.toml",
        "[lint]\npreset = \"recommended\"\ndisable = [\"boxed-number-equality\"]\n",
    );
    project.write(
        ".javalint/rules/custom/ast.toml",
        r#"
[[rule]]
id = "integer-eq-one"
kind = "ast"
query = '''
(binary_expression
  left: (identifier) @left
  "=="
  right: (decimal_integer_literal) @right) @hit
'''
where = { left_type = ["Integer"] }
message = "Use equals() or unbox."
"#,
    );
    let stdout = project.stdout(&[]);
    assert!(stdout.contains("integer-eq-one"), "{stdout}");
    assert!(!stdout.contains("boxed-number-equality"), "{stdout}");
}

#[test]
fn script_rules_support_inline_and_script_path() {
    let project = Project::new();
    project.write(
        "src/Demo.java",
        "class Demo { void f() { System.out.println(1); // TODO clean\n } }\n",
    );
    project.write(
        ".javalint/rules/custom/scripts.toml",
        r#"
[[rule]]
id = "script-inline"
kind = "script"
message = "script found a print call"
script = '''
function check(ctx)
  for _, node in ipairs(ctx:all("method_invocation")) do
    if string.find(node.text, "println", 1, true) then ctx:report(node, nil) end
  end
end
'''

[[rule]]
id = "script-path"
kind = "script"
message = "script found a TODO"
script_path = "scripts/todo.lua"
"#,
    );
    project.write(
        ".javalint/rules/custom/scripts/todo.lua",
        "function check(ctx)\n  for _, n in ipairs(ctx:all('line_comment')) do\n    if string.find(n.text, 'TODO', 1, true) then ctx:report(n, nil) end\n  end\nend\n",
    );
    let stdout = project.stdout(&[]);
    assert!(stdout.contains("script-inline"), "{stdout}");
    assert!(stdout.contains("script-path"), "{stdout}");
}

#[test]
fn parameterised_templates_are_configurable() {
    let project = Project::new();
    project.write(
        "src/Demo.java",
        concat!(
            "class Demo {\n",
            "  void f(Integer count) throws InterruptedException {\n",
            "    Thread.sleep(1);\n",
            "    if (count == 1) { return; }\n",
            "  }\n",
            "}\n",
        ),
    );
    project.write(
        ".javalint/config.toml",
        "[lint]\npreset = \"recommended\"\ndisable = [\"boxed-number-equality\"]\n",
    );
    project.write(
        ".javalint/rules/custom/templates.toml",
        r#"
[[rule]]
id = "no-thread-sleep"
kind = "forbidden-call"
names = ["sleep"]
receivers = ["Thread"]
message = "No Thread.sleep in production code."

[[rule]]
id = "method-name-upper"
kind = "naming"
node = "method_declaration"
pattern = "^[A-Z]"
message = "Method names should start uppercase."

[[rule]]
id = "custom-typed-equality"
kind = "typed-equality"
types = ["Integer"]
message = "Custom typed equality fired."
"#,
    );
    let stdout = project.stdout(&[]);
    for rule in [
        "no-thread-sleep",
        "method-name-upper",
        "custom-typed-equality",
    ] {
        assert!(stdout.contains(rule), "missing {rule}: {stdout}");
    }
}

#[test]
fn broken_script_is_diagnosed_without_failing_the_run() {
    let project = Project::new();
    project.write("src/Demo.java", "class Demo {}\n");
    project.write(
        ".javalint/rules/custom/broken.toml",
        "[[rule]]\nid = 'broken-script'\nkind = 'script'\nmessage = 'x'\nscript = 'function check(ctx) error(\"boom\") end'\n",
    );
    let output = project.run(&[]);
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stderr).contains("broken-script"));
}

#[test]
fn unknown_rule_kind_is_a_tool_error() {
    let project = Project::new();
    project.write("src/Demo.java", "class Demo {}\n");
    project.write(
        ".javalint/rules/custom/bad.toml",
        "[[rule]]\nid = 'bad'\nkind = 'magic'\nmessage = 'x'\n",
    );
    let output = project.run(&[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown rule kind"));
}

const AI_STYLE_FIXTURE: &str = concat!(
    "import java.util.ArrayList;\n",
    "import java.util.List;\n",
    "class AiCode {\n",
    "  static List<String> cache = new ArrayList<>();\n",
    "  void f(String name) throws InterruptedException {\n",
    "    if (name == \"admin\") { return; }\n",
    "    Integer count = new Integer(1);\n",
    "    if (count == 1) { return; }\n",
    "    Thread.sleep(1);\n",
    "    String sql = \"SELECT * FROM users WHERE name='\" + name + \"'\";\n",
    "  }\n",
    "}\n",
);

#[test]
fn default_best_practice_pack_is_active_without_config() {
    let project = Project::new();
    project.write("src/AiCode.java", AI_STYLE_FIXTURE);
    let stdout = project.stdout(&[]);
    for rule in [
        "default-string-equality",
        "default-deprecated-boxed-constructor",
        "default-thread-sleep",
        "default-sql-concat",
        "mutable-static-field",
    ] {
        assert!(stdout.contains(rule), "missing {rule}: {stdout}");
    }
}

#[test]
fn project_config_replaces_the_default_pack() {
    let project = Project::new();
    project.write("src/AiCode.java", AI_STYLE_FIXTURE);
    project.write(
        ".javalint/config.toml",
        "[lint]\npreset = \"recommended\"\n",
    );
    let stdout = project.stdout(&[]);
    assert!(!stdout.contains("default-"), "{stdout}");
    assert!(stdout.contains("boxed-number-equality"), "{stdout}");
}

#[test]
fn init_materialises_default_pack_and_rules_can_be_disabled() {
    let project = Project::new();
    assert!(project.run(&["--init"]).status.success());
    let pack = project
        .root
        .join(".javalint/rules/custom/best-practices.toml");
    assert!(pack.is_file(), "missing best-practices.toml");
    project.write("src/AiCode.java", AI_STYLE_FIXTURE);
    project.write(
        ".javalint/config.toml",
        "[lint]\npreset = \"recommended\"\ndisable = [\"default-thread-sleep\"]\n",
    );
    let stdout = project.stdout(&[]);
    assert!(!stdout.contains("default-thread-sleep"), "{stdout}");
    assert!(stdout.contains("default-string-equality"), "{stdout}");
}

#[test]
fn builtin_ai_safety_rules_cover_switch_and_static_state() {
    let project = Project::new();
    project.write(
        "src/Demo.java",
        concat!(
            "import java.util.HashMap;\n",
            "import java.util.Map;\n",
            "class Demo {\n",
            "  static Map<String, String> cache = new HashMap<>();\n",
            "  void f(int option) {\n",
            "    switch (option) {\n",
            "      case 1: run();\n",
            "      case 2: break;\n",
            "    }\n",
            "  }\n",
            "  void run() {}\n",
            "}\n",
        ),
    );
    project.write(
        ".javalint/config.toml",
        "[lint]\npreset = \"recommended\"\n",
    );
    let stdout = project.stdout(&[]);
    for rule in [
        "mutable-static-field",
        "switch-without-default",
        "switch-fallthrough",
    ] {
        assert!(stdout.contains(rule), "missing {rule}: {stdout}");
    }
    assert!(!stdout.contains("default-"), "{stdout}");
}
