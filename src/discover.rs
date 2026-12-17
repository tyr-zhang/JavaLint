//! Collect `.java` files from the requested targets.

use std::path::PathBuf;

use anyhow::{bail, Context, Result};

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
