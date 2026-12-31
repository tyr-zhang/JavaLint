//! Collect `.java` files from the requested targets.

use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};
use globset::{Glob, GlobSetBuilder};

/// Sorted, deduplicated `.java` files. Directory walks honour `.gitignore`.
pub fn java_files(paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for path in paths {
        if path.is_file() {
            if path
                .extension()
                .is_some_and(|extension| extension == "java")
            {
                found.push(path.clone());
            }
        } else if path.is_dir() {
            for entry in ignore::WalkBuilder::new(path).build() {
                let entry = entry.with_context(|| format!("walking {}", path.display()))?;
                let candidate = entry.path();
                if candidate.is_file()
                    && candidate
                        .extension()
                        .is_some_and(|extension| extension == "java")
                {
                    found.push(candidate.to_path_buf());
                }
            }
        } else {
            bail!("no such file or directory: {}", path.display());
        }
    }
    found.sort();
    found.dedup();
    Ok(found)
}

/// Filter discovered `.java` files according to `ignore_tests` and global `exclude` globs.
pub fn filter_files(
    files: Vec<PathBuf>,
    root: &Path,
    ignore_tests: bool,
    exclude_globs: &[String],
) -> Result<Vec<PathBuf>> {
    let exclude_set = if exclude_globs.is_empty() {
        None
    } else {
        let mut builder = GlobSetBuilder::new();
        for raw in exclude_globs {
            let glob = Glob::new(raw)
                .with_context(|| format!("invalid glob {raw:?} in exclude configuration"))?;
            builder.add(glob);
        }
        Some(builder.build()?)
    };

    Ok(files
        .into_iter()
        .filter(|path| {
            let rel = path.strip_prefix(root).unwrap_or(path);
            if ignore_tests && (is_test_file(rel) || is_test_file(path)) {
                return false;
            }
            if let Some(set) = &exclude_set {
                if set.is_match(rel) || set.is_match(path) {
                    return false;
                }
            }
            true
        })
        .collect())
}

/// Returns true if `path` looks like a Java test source file:
/// - resides under a `src/test/` directory (Maven/Gradle standard, including multi-module), OR
/// - file name ends with `Test.java`, `Tests.java`, `IT.java`, or `TestCase.java`.
pub fn is_test_file(path: &Path) -> bool {
    let comps: Vec<&str> = path
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => s.to_str(),
            _ => None,
        })
        .collect();
    for pair in comps.windows(2) {
        if pair[0] == "src" && pair[1] == "test" {
            return true;
        }
    }
    if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
        if name.ends_with("Test.java")
            || name.ends_with("Tests.java")
            || name.ends_with("IT.java")
            || name.ends_with("TestCase.java")
        {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_standard_java_test_paths() {
        assert!(is_test_file(Path::new(
            "app/src/test/java/com/example/FooHelper.java"
        )));
        assert!(is_test_file(Path::new("src/test/Foo.java")));
        assert!(is_test_file(Path::new(
            "src/main/java/OrderServiceTest.java"
        )));
        assert!(is_test_file(Path::new("src/main/java/OrderIT.java")));
        assert!(!is_test_file(Path::new(
            "app/src/main/java/com/example/OrderService.java"
        )));
        assert!(!is_test_file(Path::new(
            "app/src/main/java/com/example/ContestService.java"
        )));
    }
}
