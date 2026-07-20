use std::collections::BTreeSet;
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::manifest::Capability;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum RuntimeKind {
    Wasmtime,
    Wasmer,
    WasmEdge,
}
impl RuntimeKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Wasmtime => "wasmtime",
            Self::Wasmer => "wasmer",
            Self::WasmEdge => "wasmedge",
        }
    }
    pub fn all() -> [Self; 3] {
        [Self::Wasmtime, Self::Wasmer, Self::WasmEdge]
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct Runtime {
    pub kind: RuntimeKind,
    pub path: PathBuf,
    pub version: Option<String>,
    pub capabilities: BTreeSet<Capability>,
}
pub fn discover(overrides: &[(String, PathBuf)]) -> Vec<Runtime> {
    let mut runtimes = Vec::new();
    for kind in RuntimeKind::all() {
        let path = overrides
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(kind.name()))
            .map(|(_, p)| p.clone())
            .or_else(|| find_on_path(kind.name()));
        if let Some(path) = path.filter(|p| p.is_file()) {
            let version = version_of(&path);
            let capabilities = capabilities(kind);
            runtimes.push(Runtime {
                kind,
                path,
                version,
                capabilities,
            });
        }
    }
    runtimes.sort_by_key(|r| r.kind);
    runtimes
}
fn find_on_path(executable: &str) -> Option<PathBuf> {
    env::var_os("PATH")?
        .to_string_lossy()
        .split(':')
        .map(|p| Path::new(p).join(executable))
        .find(|p| p.is_file())
}
fn capabilities(_kind: RuntimeKind) -> BTreeSet<Capability> {
    BTreeSet::from([
        Capability::Arguments,
        Capability::Environment,
        Capability::FilesystemPreopen,
    ])
}
pub fn version_of(path: &Path) -> Option<String> {
    let output = Command::new(path).arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    parse_version(&text).or_else(|| parse_version(&String::from_utf8_lossy(&output.stderr)))
}
pub fn parse_version(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_owned())
        }
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_uses_first_nonempty_line() {
        assert_eq!(
            parse_version("\nwasmtime 19.0.0\n"),
            Some("wasmtime 19.0.0".into())
        );
    }
    #[test]
    fn all_names_unique() {
        let mut n = BTreeSet::new();
        for r in RuntimeKind::all() {
            assert!(n.insert(r.name()));
        }
    }
}
