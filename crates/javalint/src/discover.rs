use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// Collects `.java` files from the given targets, sorted and deduplicated.
/// Directory walks respect `.gitignore` (via the `ignore` crate).
pub fn java_files(paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for path in paths {
        if path.is_file() {
            if path.extension().is_some_and(|e| e == "java") {
                out.push(path.clone());
            }
        } else if path.is_dir() {
            let walker = ignore::WalkBuilder::new(path).build();
            for entry in walker {
                let entry = entry.with_context(|| format!("walking {}", path.display()))?;
                let p = entry.path();
                if p.is_file() && p.extension().is_some_and(|e| e == "java") {
                    out.push(p.to_path_buf());
                }
            }
        } else {
            anyhow::bail!("no such file or directory: {}", path.display());
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// Resolves the config path for a run: discovered from the first target,
/// falling back to no configuration (built-in defaults).
pub fn config_for(targets: &[PathBuf]) -> Result<Option<(PathBuf, javalint_core::ConfigFile)>> {
    let start: &Path = targets
        .first()
        .map(|p| p.as_path())
        .unwrap_or(Path::new("."));
    match javalint_core::discover_config(start) {
        Some(path) => Ok(Some((path.clone(), javalint_core::load_config(&path)?))),
        None => Ok(None),
    }
}
