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
    let output = project.run(&["--compile"]);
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
    for rule in ["system-out-print", "boxed-number-equality"] {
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
        "[compile]\nenabled = true\n\n[lint]\nrule_files = [\"rules/builtin.toml\"]\n\n[rules.\"boxed-number-equality\"]\nenabled = false\n",
    );
    project.write(
        ".javalint/rules/builtin.toml",
        "[rules.\"system-out-print\"]\nseverity = \"error\"\n",
    );
    let stdout = project.stdout(&[]);
    assert!(stdout.contains("error [system-out-print]"), "{stdout}");
    assert!(!stdout.contains("boxed-number-equality"), "{stdout}");
}

#[test]
fn declared_custom_rule_file_is_applied_and_json_is_valid() {
    let project = Project::new();
    project.write("src/Demo.java", "class Demo { /* TODO: clean up */ }\n");
    project.write(
        ".javalint/config.toml",
        "[lint]\nrule_files = [\"rules/no-todo.toml\"]\n",
    );
    project.write(
        ".javalint/rules/no-todo.toml",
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
        ".javalint/rules/custom.toml",
    ] {
        assert!(project.root.join(file).is_file(), "missing {file}");
    }

    project.write(".javalint/config.toml", "# keep me\n");
    project.run(&["--init"]);
    assert_eq!(
        fs::read_to_string(project.root.join(".javalint/config.toml")).unwrap(),
        "# keep me\n"
    );

    // `--init --force <dir>` initializes a target directory and overwrites scaffold files.
    let sub = project.root.join("subproj");
    assert!(project
        .run(&["--init", sub.to_str().unwrap()])
        .status
        .success());
    assert!(sub.join(".javalint/config.toml").is_file());
    assert!(sub.join(".javalint/rules/builtin.toml").is_file());
    assert!(sub.join(".javalint/rules/custom.toml").is_file());
    project.write("subproj/.javalint/config.toml", "# custom\n");
    assert!(project
        .run(&["--init", "--force", sub.to_str().unwrap()])
        .status
        .success());
    assert!(fs::read_to_string(sub.join(".javalint/config.toml"))
        .unwrap()
        .contains("[lint]"));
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
        "class Demo { void f(String a) { if (a == \"x\") {} } }\n",
    );
    let stdout = project.stdout(&["--compile"]);
    assert!(!stdout.contains("javac-error"), "{stdout}");
    assert!(stdout.contains("string-equality"), "{stdout}");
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
        "[compile]\nenabled = true\nignore_missing_dependencies = true\n",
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
        "[lint]\nrule_files = [\"rules/ast.toml\"]\n\n[rules.\"boxed-number-equality\"]\nenabled = false\n",
    );
    project.write(
        ".javalint/rules/ast.toml",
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
        ".javalint/config.toml",
        "[lint]\nrule_files = [\"rules/scripts.toml\"]\n",
    );
    project.write(
        ".javalint/rules/scripts.toml",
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
        ".javalint/rules/scripts/todo.lua",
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
        "[lint]\nrule_files = [\"rules/templates.toml\"]\n\n[rules.\"boxed-number-equality\"]\nenabled = false\n",
    );
    project.write(
        ".javalint/rules/templates.toml",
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
        ".javalint/config.toml",
        "[lint]\nrule_files = [\"rules/broken.toml\"]\n",
    );
    project.write(
        ".javalint/rules/broken.toml",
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
        ".javalint/config.toml",
        "[lint]\nrule_files = [\"rules/bad.toml\"]\n",
    );
    project.write(
        ".javalint/rules/bad.toml",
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
    "    System.out.println(sql); // TODO: remove debug output\n",
    "  }\n",
    "}\n",
);

#[test]
fn all_builtin_rules_are_active_by_default() {
    let project = Project::new();
    project.write("src/AiCode.java", AI_STYLE_FIXTURE);
    let stdout = project.stdout(&[]);
    for rule in [
        "string-equality",
        "boxed-number-equality",
        "mutable-static-field",
        "system-out-print",
        "todo-comment",
    ] {
        assert!(stdout.contains(rule), "missing {rule}: {stdout}");
    }
    assert!(!stdout.contains("default-"), "{stdout}");
}

#[test]
fn builtin_rules_can_be_disabled_in_config() {
    let project = Project::new();
    project.write("src/AiCode.java", AI_STYLE_FIXTURE);
    project.write(
        "javalint.toml",
        "[rules.\"string-equality\"]\nenabled = false\n",
    );
    let stdout = project.stdout(&[]);
    assert!(!stdout.contains("string-equality"), "{stdout}");
    assert!(stdout.contains("boxed-number-equality"), "{stdout}");
}

#[test]
fn init_keeps_default_rules_active_and_individually_disableable() {
    let project = Project::new();
    assert!(project.run(&["--init"]).status.success());
    assert!(project.root.join(".javalint/config.toml").is_file());
    assert!(project.root.join(".javalint/rules/builtin.toml").is_file());
    assert!(project.root.join(".javalint/rules/custom.toml").is_file());
    project.write("src/AiCode.java", AI_STYLE_FIXTURE);
    project.write(
        ".javalint/rules/builtin.toml",
        "[rules.\"mutable-static-field\"]\nenabled = false\n",
    );
    let stdout = project.stdout(&[]);
    assert!(!stdout.contains("mutable-static-field"), "{stdout}");
    assert!(stdout.contains("string-equality"), "{stdout}");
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
    let stdout = project.stdout(&[]);
    for rule in [
        "mutable-static-field",
        "switch-fallthrough",
        "switch-without-default",
    ] {
        assert!(stdout.contains(rule), "missing {rule}: {stdout}");
    }
}

#[test]
fn pattern_rule_with_compact_output_and_interpolated_fix() {
    let project = Project::new();
    project.write(
        "src/Order.java",
        concat!(
            "class Order {\n",
            "  void check(String status) {\n",
            "    if (status == \"PAID\") { return; }\n",
            "    if (status == null) { return; }\n",
            "  }\n",
            "}\n",
        ),
    );
    project.write(
        ".javalint/config.toml",
        "[lint]\nrule_files = [\"rules/patterns.toml\"]\n",
    );
    project.write(
        ".javalint/rules/patterns.toml",
        r#"
[[rule]]
id = "no-str-eq"
kind = "pattern"
patterns = ["$A == $B", "$A != $B"]
where = { A_type = ["String"], B_not_text = "null" }
severity = "error"
message = "Compare $A with equals()."
fix = "Use Objects.equals($A, $B)."
"#,
    );
    let stdout = project.stdout(&["--format", "compact"]);
    assert!(
        stdout.contains("error [no-str-eq] Compare status with equals(). | fix: Use Objects.equals(status, \"PAID\")."),
        "{stdout}"
    );
    assert_eq!(stdout.matches("no-str-eq").count(), 1, "{stdout}");
}

#[test]
fn java_declarative_rule_supports_annotations_modifiers_and_exclude() {
    let project = Project::new();
    project.write(
        "src/main/java/OrderService.java",
        concat!(
            "import java.util.Date;\n",
            "class OrderService {\n",
            "  @Transactional\n",
            "  private void badTx() {}\n",
            "}\n",
        ),
    );
    project.write(
        "src/test/java/OrderServiceTest.java",
        concat!(
            "import java.util.Date;\n",
            "class OrderServiceTest {\n",
            "  @Transactional\n",
            "  private void testHelper() {}\n",
            "}\n",
        ),
    );
    project.write(
        ".javalint/config.toml",
        "[lint]\nrule_files = [\"rules/java-rules.toml\"]\n\n[rules.\"private-spring-aop\"]\nenabled = false\n",
    );
    project.write(
        ".javalint/rules/java-rules.toml",
        r#"
[[rule]]
id = "no-private-tx"
kind = "java"
target = "method"
has_annotation = ["Transactional"]
modifiers = ["private"]
exclude = ["**/test/**", "**/*Test.java"]
severity = "error"
message = "@Transactional on private method."
fix = "Make method public."

[[rule]]
id = "no-legacy-date"
kind = "java"
target = "import"
import_pattern = '^java\.util\.Date$'
exclude = ["**/test/**"]
severity = "warning"
message = "Use java.time instead of java.util.Date."
"#,
    );
    let stdout = project.stdout(&["--format", "compact"]);
    assert!(stdout.contains("OrderService.java"), "{stdout}");
    assert!(!stdout.contains("OrderServiceTest.java"), "{stdout}");
    assert!(stdout.contains("no-private-tx"), "{stdout}");
    assert!(stdout.contains("no-legacy-date"), "{stdout}");
}

#[test]
fn inline_suppression_respects_allow_ignore_errors() {
    let project = Project::new();
    project.write(
        "src/Demo.java",
        concat!(
            "class Demo {\n",
            "  void f(Integer a) {\n",
            "    // javalint:ignore system-out-print -- intentional CLI output\n",
            "    System.out.println(a);\n",
            "    if (a == 1) {} // javalint:ignore boxed-number-equality\n",
            "  }\n",
            "}\n",
        ),
    );
    project.write(
        ".javalint/config.toml",
        "[lint]\nallow_ignore_errors = false\n",
    );
    let stdout = project.stdout(&[]);
    assert!(!stdout.contains("system-out-print"), "{stdout}");
    // Error-level rule cannot be bypassed by inline ignore when allow_ignore_errors = false.
    assert!(stdout.contains("boxed-number-equality"), "{stdout}");

    project.write(
        ".javalint/config.toml",
        "[lint]\nallow_ignore_errors = true\n",
    );
    let stdout2 = project.stdout(&[]);
    assert!(!stdout2.contains("boxed-number-equality"), "{stdout2}");
}

#[test]
fn rule_self_test_command_verifies_expect_annotations() {
    let project = Project::new();
    project.write(
        ".javalint/config.toml",
        "[lint]\nrule_files = [\"rules/no-sleep.toml\"]\n",
    );
    project.write(
        ".javalint/rules/no-sleep.toml",
        r#"
[[rule]]
id = "no-sleep"
kind = "pattern"
pattern = "Thread.sleep($...)"
severity = "error"
message = "No Thread.sleep."
"#,
    );
    project.write(
        ".javalint/rules/no-sleep.test.java",
        concat!(
            "// rule: no-sleep\n",
            "class SleepTest {\n",
            "  void f() throws Exception {\n",
            "    Thread.sleep(10); // expect: no-sleep\n",
            "    System.out.println(\"ok\");\n",
            "  }\n",
            "}\n",
        ),
    );
    let output = project.run(&["test"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.contains("PASS"), "{stdout}");

    // Now break the expectation to confirm `javalint test` fails with exit code 1.
    project.write(
        ".javalint/rules/no-sleep.test.java",
        concat!(
            "// rule: no-sleep\n",
            "class SleepTest {\n",
            "  void f() throws Exception {\n",
            "    Thread.sleep(10);\n",
            "  }\n",
            "}\n",
        ),
    );
    let fail = project.run(&["test"]);
    assert_eq!(fail.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&fail.stdout).contains("FAIL"));
}

#[test]
fn ast_subcommand_prints_readable_tree() {
    let project = Project::new();
    project.write("src/A.java", "class A { void f() {} }\n");
    let output = project.run(&["ast", "src/A.java"]);
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("class_declaration"), "{stdout}");
    assert!(stdout.contains("method_declaration"), "{stdout}");
}

#[test]
fn regressions_scope_isolation_and_switch_control_flow() {
    let project = Project::new();
    project.write(
        "src/Regressions.java",
        concat!(
            "import static java.lang.Thread.sleep;\n",
            "class Regressions {\n",
            "  void methodA() { Integer x = 1; if (x == 1) {} }\n",
            "  void methodB() { int x = 1; if (x == 1) {} }\n",
            "  void switches(int a, int b) {\n",
            "    switch (a) {\n",
            "      case 1:\n",
            "        switch (b) { default: break; }\n",
            "        if (a > 0) { return; } else { break; }\n",
            "      case 2: { break; }\n",
            "    }\n",
            "  }\n",
            "  void staticSleep() throws Exception { sleep(1); }\n",
            "}\n",
        ),
    );
    let stdout = project.stdout(&["--format", "compact"]);
    // Only methodA's Integer x == 1 fires; methodB's int x == 1 must NOT fire.
    assert_eq!(
        stdout.matches("boxed-number-equality").count(),
        1,
        "{stdout}"
    );
    // Outer switch has no default even though inner switch has one.
    assert_eq!(
        stdout.matches("switch-without-default").count(),
        1,
        "{stdout}"
    );
    // Both case 1 (if/else return/break) and case 2 ({ break; }) terminate cleanly.
    assert!(!stdout.contains("switch-fallthrough"), "{stdout}");
}

#[test]
fn runtime_correctness_rules_catch_real_bugs() {
    let project = Project::new();
    project.write(
        "src/RuntimeBugs.java",
        concat!(
            "import java.math.BigDecimal;\n",
            "import java.util.*;\n",
            "class RuntimeBugs {\n",
            "  static List<String> SHARED = new ArrayList<>();\n",
            "  int id;\n",
            "  @Override public boolean equals(Object o) { return o == this; }\n",
            "  @Transactional private void hiddenTx() {}\n",
            "  int run(String s, Integer n, BigDecimal a, BigDecimal b, List<String> items, double d) {\n",
            "    if (s == \"ok\") {}\n",
            "    if (n == 200) {}\n",
            "    if (n == n) {}\n",
            "    if (d != d) {}\n", // valid NaN check -> must NOT trigger self-comparison
            "    BigDecimal bad = new BigDecimal(0.1);\n",
            "    if (a.equals(b)) {}\n",
            "    if (s == null && s.isEmpty()) {}\n",
            "    if (s != null || s.length() > 0) {}\n",
            "    for (String item : items) { items.remove(item); }\n",
            "    for (String item : items) { items.remove(item); break; }\n", // safe exit -> no CME
            "    try { return 1; } catch (Exception e) {} finally { return 2; }\n",
            "  }\n",
            "  void styleOnly() { System.out.println(\"not a runtime bug\"); /* TODO */ }\n",
            "}\n",
        ),
    );
    let stdout = project.stdout(&["--format", "compact", "src/"]);
    for expected in [
        "[mutable-static-field]",
        "[equals-without-hashcode]",
        "[private-spring-aop]",
        "[string-equality]",
        "[boxed-number-equality]",
        "[self-comparison]",
        "[bigdecimal-double-constructor]",
        "[bigdecimal-equals]",
        "[inverted-null-check]",
        "[collection-remove-in-foreach]",
        "[empty-catch]",
        "[return-in-finally]",
    ] {
        assert!(stdout.contains(expected), "missing {expected}:\n{stdout}");
    }
    // NaN check `d != d` and `items.remove(item); break;` must NOT false-positive.
    assert_eq!(stdout.matches("[self-comparison]").count(), 1, "{stdout}");
    assert_eq!(
        stdout.matches("[collection-remove-in-foreach]").count(),
        1,
        "{stdout}"
    );
    // Style/convention rules are also active by default.
    assert!(stdout.contains("system-out-print"), "{stdout}");
    assert!(stdout.contains("todo-comment"), "{stdout}");
}

#[test]
fn ignore_tests_and_global_exclude_skip_test_and_generated_files() {
    let project = Project::new();
    project.write(
        "src/main/java/OrderService.java",
        "class OrderService { void f(String s) { if (s == \"ok\") {} } }\n",
    );
    project.write(
        "src/test/java/OrderHelper.java",
        "class OrderHelper { void f() { try {} catch (Exception e) {} } }\n",
    );
    project.write(
        "src/main/java/OrderServiceTest.java",
        "class OrderServiceTest { void f() { try {} catch (Exception e) {} } }\n",
    );
    project.write(
        "src/main/java/generated/GenDto.java",
        "class GenDto { void f(String s) { if (s == \"x\") {} } }\n",
    );

    // Default scans all 4 files.
    let all = project.stdout(&["--format", "compact"]);
    assert!(all.contains("OrderService.java"), "{all}");
    assert!(all.contains("OrderHelper.java"), "{all}");
    assert!(all.contains("OrderServiceTest.java"), "{all}");
    assert!(all.contains("GenDto.java"), "{all}");

    // `--ignore-tests` + `--exclude` skips test files and generated files.
    let filtered = project.stdout(&[
        "--ignore-tests",
        "--exclude",
        "**/generated/**",
        "--format",
        "compact",
    ]);
    assert!(filtered.contains("OrderService.java"), "{filtered}");
    assert!(!filtered.contains("OrderHelper.java"), "{filtered}");
    assert!(!filtered.contains("OrderServiceTest.java"), "{filtered}");
    assert!(!filtered.contains("GenDto.java"), "{filtered}");

    // `lint.ignore_tests = true` and `lint.exclude` in config work identically.
    project.write(
        ".javalint/config.toml",
        "[lint]\nignore_tests = true\nexclude = [\"**/generated/**\"]\n",
    );
    let from_cfg = project.stdout(&["--format", "compact"]);
    assert!(from_cfg.contains("OrderService.java"), "{from_cfg}");
    assert!(!from_cfg.contains("OrderHelper.java"), "{from_cfg}");
    assert!(!from_cfg.contains("OrderServiceTest.java"), "{from_cfg}");
    assert!(!from_cfg.contains("GenDto.java"), "{from_cfg}");
}

#[test]
fn nested_java8_switch_statement_is_not_flagged_as_switch_expression() {
    let project = Project::new();
    project.write(
        "src/NestedSwitch.java",
        concat!(
            "class NestedSwitch {\n",
            "  int run(int a, String b) {\n",
            "    switch (a) {\n",
            "      case 1:\n",
            "        switch (b) {\n",
            "          case \"x\": return 1;\n",
            "          default: return 2;\n",
            "        }\n",
            "      default: return 0;\n",
            "    }\n",
            "  }\n",
            "}\n",
        ),
    );
    let out = project.stdout(&["--java-version", "8", "--format", "compact", "src/"]);
    assert!(!out.contains("java-version-feature"), "{out}");
}

#[test]
fn explicit_config_file_with_inline_rules_and_declared_rule_files() {
    let project = Project::new();
    project.write(
        "src/Demo.java",
        concat!(
            "import java.util.Date;\n",
            "class Demo {\n",
            "  void f(int x) { if (x == x) {} }\n",
            "}\n",
        ),
    );
    // Standalone user-created config file with inline [[rule]] and [rules.*] override.
    project.write(
        "team-lint.toml",
        r#"
[lint]
rule_files = ["extra-rules/date.toml"]

[[rule]]
id = "inline-no-self-eq"
kind = "pattern"
pattern = "$X == $X"
severity = "error"
message = "Self comparison on $X."
"#,
    );
    project.write(
        "extra-rules/date.toml",
        r#"
[[rule]]
id = "flat-no-date"
kind = "java"
target = "import"
import_pattern = '^java\.util\.Date$'
severity = "warning"
message = "Avoid java.util.Date."
"#,
    );
    let stdout = project.stdout(&["-c", "team-lint.toml", "--format", "compact", "src/"]);
    assert!(stdout.contains("inline-no-self-eq"), "{stdout}");
    assert!(stdout.contains("flat-no-date"), "{stdout}");
}

#[test]
fn java_version_guard_catches_newer_syntax_and_adapts_fixes() {
    let project = Project::new();
    // Auto-detect Java 8 from pom.xml without even needing javalint.toml.
    project.write(
        "pom.xml",
        "<project><properties><java.version>1.8</java.version></properties></project>\n",
    );
    project.write(
        "src/Modern.java",
        concat!(
            "import java.util.*;\n",
            "sealed interface S permits Modern {\n",
            "  private void helper() {}\n",
            "}\n",
            "final class Modern implements S {\n",
            "  static List<String> CACHE = new ArrayList<>();\n",
            "  record Point(int x) {}\n",
            "  void demo(Object o, int n) {\n",
            "    var xs = List.of(\"a\");\n",
            "    String tb = \"\"\"\nhello\n\"\"\";\n",
            "    int r = switch (n) { case 1 -> 1; default -> 2; };\n",
            "    if (o instanceof String s) { s.length(); }\n",
            "  }\n",
            "}\n",
        ),
    );
    let out8 = project.stdout(&["--format", "compact", "src/"]);
    assert!(out8.contains("[java-version-feature]"), "{out8}");
    assert!(out8.contains("List.of() requires Java 9+"), "{out8}");
    assert!(
        out8.contains("Private interface methods require Java 9+"),
        "{out8}"
    );
    assert!(
        out8.contains("`var` local variable inference requires Java 10+"),
        "{out8}"
    );
    assert!(
        out8.contains("Switch expressions / arrow `case ->` require Java 14+"),
        "{out8}"
    );
    assert!(
        out8.contains("Text blocks (`\"\"\"`) require Java 15+"),
        "{out8}"
    );
    assert!(
        out8.contains("`record` declarations require Java 16+"),
        "{out8}"
    );
    assert!(
        out8.contains("Pattern matching for `instanceof` requires Java 16+"),
        "{out8}"
    );
    assert!(
        out8.contains("`sealed` / `permits` types require Java 17+"),
        "{out8}"
    );
    // mutable-static-field adapts fix for Java 8!
    assert!(
        out8.contains("Collections.unmodifiableList()"),
        "expected Java 8 fix hint: {out8}"
    );

    // Overriding via CLI `--java-version 17` clears all version errors and restores List.of() fix.
    let out17 = project.stdout(&["--java-version", "17", "--format", "compact", "src/"]);
    assert!(!out17.contains("[java-version-feature]"), "{out17}");
    assert!(
        out17.contains("List.of()/Set.of()/Map.of()"),
        "expected Java 17 fix hint: {out17}"
    );
}

#[test]
fn custom_rules_respect_min_java_and_max_java() {
    let project = Project::new();
    project.write(
        "javalint.toml",
        r#"
java_version = 8

[[rule]]
id = "java8-only-rule"
kind = "regex"
pattern = 'TARGET'
max_java = 8
severity = "warning"
message = "Java 8 rule fired"

[[rule]]
id = "java17-only-rule"
kind = "regex"
pattern = 'TARGET'
min_java = 17
severity = "warning"
message = "Java 17 rule fired"
"#,
    );
    project.write("src/Demo.java", "class Demo { String s = \"TARGET\"; }\n");

    let out8 = project.stdout(&["--format", "compact", "src/"]);
    assert!(out8.contains("java8-only-rule"), "{out8}");
    assert!(!out8.contains("java17-only-rule"), "{out8}");

    let out17 = project.stdout(&["--java-version", "17", "--format", "compact", "src/"]);
    assert!(!out17.contains("java8-only-rule"), "{out17}");
    assert!(out17.contains("java17-only-rule"), "{out17}");
}

#[test]
fn definite_bigdecimal_rules_avoid_false_positives() {
    let project = Project::new();
    project.write(
        "src/BigDecimalBugs.java",
        concat!(
            "import java.math.BigDecimal;\n",
            "import java.math.RoundingMode;\n",
            "class BigDecimalBugs {\n",
            "  void run(BigDecimal amount, BigDecimal other) {\n",
            "    amount.add(other);\n",
            "    amount.multiply(new BigDecimal(\"2\")).setScale(2);\n",
            "    BigDecimal ok = amount.add(other);\n",
            "    new BigDecimal(\"1\").divide(new BigDecimal(\"3\"));\n",
            "    BigDecimal.valueOf(1).divide(BigDecimal.valueOf(3));\n",
            "    BigDecimal rounded = new BigDecimal(\"1\").divide(new BigDecimal(\"3\"), RoundingMode.HALF_UP);\n",
            "    BigDecimal exact = new BigDecimal(\"1\").divide(new BigDecimal(\"4\"));\n",
            "    BigDecimal scaled = new BigDecimal(\"1\").divide(new BigDecimal(\"3\"), 2, RoundingMode.HALF_UP);\n",
            "    new BigDecimal(\"1\").divide(BigDecimal.ZERO);\n",
            "    BigDecimal.ONE.divide(new BigDecimal(\"0\"));\n",
            "  }\n",
            "}\n",
        ),
    );
    let out = project.stdout(&["--format", "compact", "src/"]);
    assert_eq!(
        out.matches("[bigdecimal-ignored-result]").count(),
        6,
        "{out}"
    );
    assert_eq!(
        out.matches("[bigdecimal-divide-without-rounding]").count(),
        2,
        "{out}"
    );
    assert_eq!(out.matches("[division-by-zero]").count(), 2, "{out}");
}

#[test]
fn definite_zero_divisor_and_overflow_rules_are_proven() {
    let project = Project::new();
    project.write(
        "src/ArithmeticBugs.java",
        concat!(
            "class ArithmeticBugs {\n",
            "  void run(int a, double d) {\n",
            "    int zero = 0;\n",
            "    int x = 10 / zero;\n",
            "    int zero2 = 1 - 1;\n",
            "    int y = 10 % zero2;\n",
            "    double ok = d / 0;\n",
            "    int max = Integer.MAX_VALUE;\n",
            "    int bad = max + 1;\n",
            "    long lmax = Long.MAX_VALUE;\n",
            "    long badLong = lmax * 2;\n",
            "    int counter = Integer.MAX_VALUE;\n",
            "    counter++;\n",
            "    int total = Integer.MAX_VALUE;\n",
            "    total += 1;\n",
            "    int safe = a + 1;\n",
            "    int mid = 100;\n",
            "    int sum = mid * 20;\n",
            "  }\n",
            "}\n",
        ),
    );
    let out = project.stdout(&["--format", "compact", "src/"]);
    assert_eq!(out.matches("[division-by-zero]").count(), 2, "{out}");
    assert_eq!(out.matches("[integer-overflow]").count(), 4, "{out}");
}

#[test]
fn definite_nullable_unboxing_and_lost_cause_rules() {
    let project = Project::new();
    project.write(
        "src/NullAndCause.java",
        concat!(
            "import javax.annotation.Nullable;\n",
            "class NullAndCause {\n",
            "  int f(@Nullable Integer count, Integer known) {\n",
            "    int a = count;\n",
            "    int b = count + 1;\n",
            "    int c = known;\n",
            "    Integer nul = null;\n",
            "    int d = nul;\n",
            "    return count;\n",
            "  }\n",
            "  int guarded(@Nullable Integer count) {\n",
            "    if (count != null) {\n",
            "      return count;\n",
            "    }\n",
            "    return 0;\n",
            "  }\n",
            "  void cause() {\n",
            "    try { work(); } catch (Exception ex) {\n",
            "      throw new RuntimeException(\"failed\");\n",
            "    }\n",
            "    try { work(); } catch (Exception ex) {\n",
            "      throw new RuntimeException(\"failed: \" + ex.getMessage());\n",
            "    }\n",
            "    try { work(); } catch (Exception ex) {\n",
            "      throw new RuntimeException(\"failed\", ex);\n",
            "    }\n",
            "    try { work(); } catch (Exception ex) {\n",
            "      throw ex;\n",
            "    }\n",
            "  }\n",
            "  void work() throws Exception {}\n",
            "}\n",
        ),
    );
    let out = project.stdout(&["--format", "compact", "src/"]);
    assert_eq!(out.matches("[nullable-unboxing]").count(), 4, "{out}");
    assert_eq!(out.matches("[exception-lost]").count(), 2, "{out}");
}

#[test]
fn declared_rule_files_support_both_sections_and_precedence() {
    let project = Project::new();
    project.write(
        "src/Demo.java",
        concat!(
            "class Demo {\n",
            "  void f() {\n",
            "    System.out.println(\"x\");\n",
            "    // TODO: first-marker second-marker\n",
            "  }\n",
            "}\n",
        ),
    );
    project.write(
        ".javalint/config.toml",
        concat!(
            "[lint]\n",
            "rule_files = [\"rules/first.toml\", \"rules/second.toml\"]\n",
            "\n",
            "[rules.\"system-out-print\"]\n",
            "severity = \"error\"\n",
            "\n",
            "[rules.\"second-only\"]\n",
            "enabled = false\n",
        ),
    );
    project.write(
        ".javalint/rules/first.toml",
        concat!(
            "[rules.\"system-out-print\"]\n",
            "severity = \"warning\"\n",
            "[rules.\"todo-comment\"]\n",
            "severity = \"warning\"\n",
            "\n",
            "[[rule]]\n",
            "id = \"first-only\"\n",
            "kind = \"regex\"\n",
            "pattern = 'first-marker'\n",
            "message = \"first rule fired\"\n",
        ),
    );
    project.write(
        ".javalint/rules/second.toml",
        concat!(
            "[rules.\"todo-comment\"]\n",
            "severity = \"error\"\n",
            "\n",
            "[[rule]]\n",
            "id = \"second-only\"\n",
            "kind = \"regex\"\n",
            "pattern = 'second-marker'\n",
            "message = \"second rule fired\"\n",
        ),
    );
    let stdout = project.stdout(&["--format", "compact"]);
    // Inline config beats declared rule files; later file beats earlier file.
    assert!(stdout.contains("error [system-out-print]"), "{stdout}");
    assert!(stdout.contains("error [todo-comment]"), "{stdout}");
    assert!(stdout.contains("first-only"), "{stdout}");
    assert!(!stdout.contains("second-only"), "{stdout}");
}

#[test]
fn missing_declared_rule_files_are_skipped_gracefully() {
    let project = Project::new();
    project.write(
        "src/Demo.java",
        "class Demo { void f(String s) { if (s == \"x\") {} } }\n",
    );
    project.write(
        ".javalint/config.toml",
        "[lint]\nrule_files = [\"rules/missing.toml\"]\n",
    );
    let stdout = project.stdout(&["--format", "compact"]);
    assert!(stdout.contains("string-equality"), "{stdout}");
}

#[test]
fn undeclared_rule_file_is_not_loaded() {
    let project = Project::new();
    project.write("src/Demo.java", "class Demo { /* MARKER */ }\n");
    project.write(".javalint/config.toml", "[lint]\nrule_files = []\n");
    project.write(
        ".javalint/rules/custom.toml",
        "[[rule]]\nid = 'undeclared-rule'\nkind = 'regex'\npattern = 'MARKER'\nmessage = 'should not fire'\n",
    );
    let stdout = project.stdout(&["--format", "compact"]);
    assert!(!stdout.contains("undeclared-rule"), "{stdout}");
}

#[test]
fn unknown_rule_id_and_invalid_severity_are_tool_errors() {
    let project = Project::new();
    project.write("src/Demo.java", "class Demo {}\n");
    project.write(
        ".javalint/config.toml",
        "[rules.\"no-such-rule\"]\nseverity = \"error\"\n",
    );
    let out = project.run(&[]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("unknown rule"),
        "{:?}",
        String::from_utf8_lossy(&out.stderr)
    );

    project.write(
        ".javalint/config.toml",
        "[rules.\"string-equality\"]\nseverity = \"fatal\"\n",
    );
    let out2 = project.run(&[]);
    assert_eq!(out2.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&out2.stderr).contains("invalid severity"),
        "{:?}",
        String::from_utf8_lossy(&out2.stderr)
    );
}

#[test]
fn severity_off_and_enabled_false_disable_rules() {
    let project = Project::new();
    project.write(
        "src/Demo.java",
        "class Demo { void f(String s) { System.out.println(s); /* TODO */ if (s == \"x\") {} } }\n",
    );
    project.write(
        ".javalint/config.toml",
        "[rules.\"system-out-print\"]\nseverity = \"off\"\n\n[rules.\"todo-comment\"]\nenabled = false\n",
    );
    let stdout = project.stdout(&["--format", "compact"]);
    assert!(!stdout.contains("system-out-print"), "{stdout}");
    assert!(!stdout.contains("todo-comment"), "{stdout}");
    assert!(stdout.contains("string-equality"), "{stdout}");
}

#[test]
fn rules_subcommand_lists_all_builtins_without_presets() {
    let project = Project::new();
    let out = project.run(&["rules"]);
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("All 25 built-in rules are enabled by default"),
        "{stdout}"
    );
    assert!(!stdout.contains("Strategies:"), "{stdout}");
    assert!(!stdout.contains("preset"), "{stdout}");
}

#[test]
fn init_template_explicitly_configures_all_builtin_rules() {
    let project = Project::new();
    assert!(project.run(&["--init"]).status.success());
    let builtin = fs::read_to_string(project.root.join(".javalint/rules/builtin.toml")).unwrap();
    let rules_out = String::from_utf8_lossy(&project.run(&["rules"]).stdout).to_string();
    let ids: Vec<&str> = rules_out
        .lines()
        .filter(|line| line.contains("error ") || line.contains("warning "))
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    assert_eq!(
        ids.len(),
        25,
        "unexpected built-in rule listing: {rules_out}"
    );
    for id in ids {
        assert!(
            builtin.contains(&format!("[rules.\"{id}\"]")),
            "builtin.toml template missing explicit config for {id}"
        );
    }
    assert_eq!(builtin.matches("[rules.\"").count(), 25);
}

#[test]
fn bigdecimal_double_constructor_accepts_exact_binary_values() {
    let project = Project::new();
    project.write(
        "src/BigDecimalExact.java",
        concat!(
            "import java.math.BigDecimal;\n",
            "class BigDecimalExact {\n",
            "  void run(double known, float f) {\n",
            "    BigDecimal a = new BigDecimal(0.00);\n",
            "    BigDecimal b = new BigDecimal(0.0);\n",
            "    BigDecimal c = new BigDecimal(-0.00);\n",
            "    BigDecimal d = new BigDecimal(2.5);\n",
            "    BigDecimal e = new BigDecimal(0.125);\n",
            "    BigDecimal f1 = new BigDecimal(1000.0);\n",
            "    BigDecimal g = new BigDecimal(1.5f);\n",
            "    double exact = 0.00;\n",
            "    BigDecimal h = new BigDecimal(exact);\n",
            "    BigDecimal bad1 = new BigDecimal(0.1);\n",
            "    BigDecimal bad2 = new BigDecimal(0.01);\n",
            "    BigDecimal bad3 = new BigDecimal(123.45);\n",
            "    double inexact = 0.1;\n",
            "    BigDecimal bad4 = new BigDecimal(inexact);\n",
            "  }\n",
            "}\n",
        ),
    );
    let stdout = project.stdout(&["--format", "compact", "src/"]);
    assert_eq!(
        stdout.matches("[bigdecimal-double-constructor]").count(),
        4,
        "{stdout}"
    );
    for bad in ["0.1", "0.01", "123.45", "inexact"] {
        assert!(
            stdout.contains(&format!("new BigDecimal({bad})")),
            "missing inexact case {bad}: {stdout}"
        );
    }
}
