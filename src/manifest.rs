use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Deserialize, Clone)]
pub struct Manifest {
    #[serde(default)]
    pub fixture: Vec<Fixture>,
}
#[derive(Debug, Deserialize, Clone)]
pub struct Fixture {
    pub name: String,
    pub component: PathBuf,
    #[serde(default)]
    pub arguments: Vec<String>,
    #[serde(default)]
    pub environment_allowlist: Vec<String>,
    #[serde(default)]
    pub preopened_directories: Vec<PathBuf>,
    pub expected_stdout: Option<String>,
    pub expected_stderr: Option<String>,
    pub expected_exit_status: Option<i32>,
    #[serde(default = "default_timeout")]
    pub timeout_seconds: u64,
    #[serde(default)]
    pub required_runtime_capabilities: BTreeSet<Capability>,
}
fn default_timeout() -> u64 {
    10
}
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Arguments,
    Environment,
    FilesystemPreopen,
    NetworkSandbox,
}
#[derive(Debug, Error)]
pub enum ManifestError {
    #[error("could not read manifest: {0}")]
    Read(#[from] std::io::Error),
    #[error("invalid manifest: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("invalid fixture `{fixture}`: {reason}")]
    Invalid { fixture: String, reason: String },
}
pub fn load(path: &Path) -> Result<Manifest, ManifestError> {
    let m: Manifest = toml::from_str(&fs::read_to_string(path)?)?;
    validate(&m, path.parent().unwrap_or(Path::new(".")))?;
    Ok(m)
}
pub fn validate(manifest: &Manifest, base: &Path) -> Result<(), ManifestError> {
    let mut names = BTreeSet::new();
    for f in &manifest.fixture {
        if f.name.trim().is_empty() || !names.insert(&f.name) {
            return Err(ManifestError::Invalid {
                fixture: f.name.clone(),
                reason: "name must be non-empty and unique".into(),
            });
        }
        if f.timeout_seconds == 0 {
            return Err(ManifestError::Invalid {
                fixture: f.name.clone(),
                reason: "timeout_seconds must be positive".into(),
            });
        }
        for dir in &f.preopened_directories {
            validate_preopen(base, dir).map_err(|reason| ManifestError::Invalid {
                fixture: f.name.clone(),
                reason,
            })?;
        }
    }
    Ok(())
}
fn validate_preopen(base: &Path, dir: &Path) -> Result<(), String> {
    if dir.is_absolute() {
        return Err("preopened directory must be relative to the manifest".into());
    }
    let clean = base.join(dir);
    if clean
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("preopened directory must not contain `..`".into());
    }
    if !clean.is_dir() {
        return Err(format!(
            "preopened directory does not exist: {}",
            clean.display()
        ));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    #[test]
    fn rejects_escape_preopen() {
        let d = tempdir().unwrap();
        let m = Manifest {
            fixture: vec![Fixture {
                name: "x".into(),
                component: "x.wasm".into(),
                arguments: vec![],
                environment_allowlist: vec![],
                preopened_directories: vec!["../x".into()],
                expected_stdout: None,
                expected_stderr: None,
                expected_exit_status: None,
                timeout_seconds: 1,
                required_runtime_capabilities: BTreeSet::new(),
            }],
        };
        assert!(validate(&m, d.path()).is_err());
    }

    #[test]
    fn malformed_manifest_is_rejected() {
        let d = tempdir().unwrap();
        let path = d.path().join("broken.toml");
        fs::write(path.clone(), "[[fixture]\nname = [").unwrap();
        assert!(load(&path).is_err());
    }
}
