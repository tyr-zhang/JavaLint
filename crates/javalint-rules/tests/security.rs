mod common;

use javalint_rules::presets;
use javalint_rules::security;
use std::sync::Arc;

fn security_rules() -> Vec<Arc<dyn javalint_core::Rule>> {
    security::rules()
}

#[test]
fn hardcoded_credential() {
    common::expect_clean(
        security_rules(),
        "class A {\n    String user = System.getenv(\"DB_USER\");\n}\n",
    );
    let src = "class A {\n    private static final String DB_PASSWORD = \"hunter2\";\n    String apiKey = \"sk-live-1\";\n    String userName = \"alice\";\n}\n";
    let v = common::run_rules(security_rules(), src);
    let lines: Vec<usize> = v
        .iter()
        .filter(|x| x.rule_id == "hardcoded-credential")
        .map(|x| x.line)
        .collect();
    assert_eq!(lines, vec![2, 3], "userName must not be flagged");
}

#[test]
fn weak_hash() {
    common::expect_clean(
        security_rules(),
        "class A {\n    void m() throws Exception {\n        java.security.MessageDigest.getInstance(\"SHA-256\");\n    }\n}\n",
    );
    let src = "class A {\n    void m() throws Exception {\n        java.security.MessageDigest.getInstance(\"MD5\");\n    }\n}\n";
    let v = common::run_rules(security_rules(), src);
    assert!(v.iter().any(|x| x.rule_id == "weak-hash" && x.line == 3));
}

#[test]
fn weak_encryption() {
    common::expect_clean(
        security_rules(),
        "class A {\n    void m() throws Exception {\n        javax.crypto.Cipher.getInstance(\"AES/GCM/NoPadding\");\n    }\n}\n",
    );
    let src = "class A {\n    void m() throws Exception {\n        javax.crypto.Cipher.getInstance(\"DES\");\n        javax.crypto.Cipher.getInstance(\"AES\");\n    }\n}\n";
    let v = common::run_rules(security_rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "weak-encryption" && x.line == 3));
    assert!(v
        .iter()
        .any(|x| x.rule_id == "weak-encryption" && x.line == 4));
}

#[test]
fn predictable_random() {
    common::expect_clean(
        security_rules(),
        "class A {\n    void m() {\n        long x = new java.security.SecureRandom().nextLong();\n    }\n}\n",
    );
    let src = "class A {\n    void m() {\n        long x = new Random().nextLong();\n        double y = Math.random();\n    }\n}\n";
    let v = common::run_rules(security_rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "predictable-random" && x.line == 3));
    assert!(v
        .iter()
        .any(|x| x.rule_id == "predictable-random" && x.line == 4));
}

#[test]
fn sql_injection_concat() {
    common::expect_clean(
        security_rules(),
        "class A {\n    void m(java.sql.Statement s) throws Exception {\n        s.executeQuery(\"SELECT 1\");\n    }\n}\n",
    );
    let src = "class A {\n    void m(java.sql.Statement s, String id) throws Exception {\n        s.executeQuery(\"SELECT * FROM t WHERE id = \" + id);\n    }\n}\n";
    let v = common::run_rules(security_rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "sql-injection-concat" && x.line == 3));
}

#[test]
fn insecure_deserialization() {
    common::expect_clean(
        security_rules(),
        "class A {\n    void m(java.io.InputStream in) throws Exception {\n        new java.io.BufferedReader(new java.io.InputStreamReader(in)).readLine();\n    }\n}\n",
    );
    let src = "class A {\n    void m(java.io.InputStream in) throws Exception {\n        new java.io.ObjectInputStream(in).readObject();\n    }\n}\n";
    let v = common::run_rules(security_rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "insecure-deserialization" && x.line == 3));
}

#[test]
fn xxe_unsafe_xml() {
    let safe = "class A {\n    void m() throws Exception {\n        javax.xml.parsers.DocumentBuilderFactory f = javax.xml.parsers.DocumentBuilderFactory.newInstance();\n        f.setFeature(\"http://apache.org/xml/features/disallow-doctype-decl\", true);\n        Object b = f.newDocumentBuilder();\n    }\n}\n";
    common::expect_clean(security_rules(), safe);
    let src = "class A {\n    void m() throws Exception {\n        javax.xml.parsers.DocumentBuilderFactory.newInstance().newDocumentBuilder();\n    }\n}\n";
    let v = common::run_rules(security_rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "xxe-unsafe-xml" && x.line == 3));
}

#[test]
fn security_preset_resolves() {
    let all = javalint_rules::all_rules();
    let resolved = javalint_core::config::resolve(
        &["security".to_string()],
        &[],
        &std::collections::BTreeMap::new(),
        &all,
        &presets(),
        &[],
        &[],
    )
    .unwrap();
    assert_eq!(
        resolved.rules.len(),
        presets().get("security").unwrap().len()
    );
}

#[test]
fn chained_calls_report_exactly_once() {
    // `executeQuery(...).next()` and `getInstance("MD5").digest(...)`:
    // the outer call's TEXT contains the inner sink, but only the inner
    // sink itself is the finding — no duplicates.
    let src = "class A {\n    void m(java.sql.Statement s, String p) throws Exception {\n        return s.executeQuery(\"SELECT * FROM t WHERE p='\" + p + \"'\").next();\n    }\n}\n";
    let v = common::run_rules(security_rules(), src);
    let sql: Vec<&_> = v
        .iter()
        .filter(|x| x.rule_id == "sql-injection-concat")
        .collect();
    assert_eq!(sql.len(), 1, "must report once, got {v:#?}");

    let src2 = "class A {\n    String m(String s) throws Exception {\n        return new String(java.security.MessageDigest.getInstance(\"MD5\").digest(s.getBytes()));\n    }\n}\n";
    let v2 = common::run_rules(security_rules(), src2);
    let weak: Vec<&_> = v2.iter().filter(|x| x.rule_id == "weak-hash").collect();
    assert_eq!(weak.len(), 1, "must report once, got {v2:#?}");
}
