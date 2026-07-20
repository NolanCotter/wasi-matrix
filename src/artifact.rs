use std::fs;
use std::path::Path;

use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactKind {
    CoreModule,
    WasiPreview1Module,
    Component,
    Unsupported,
}

#[derive(Debug, Clone, Serialize)]
pub struct ArtifactInfo {
    pub kind: ArtifactKind,
    pub imports: Vec<String>,
    pub exports: Vec<String>,
}

#[derive(Debug, Error)]
pub enum ArtifactError {
    #[error("could not read artifact: {0}")]
    Read(#[from] std::io::Error),
    #[error("malformed WebAssembly: {0}")]
    Malformed(String),
}

pub fn inspect_path(path: &Path) -> Result<ArtifactInfo, ArtifactError> {
    inspect_bytes(&fs::read(path)?)
}

pub fn inspect_bytes(bytes: &[u8]) -> Result<ArtifactInfo, ArtifactError> {
    if bytes.len() < 8 || &bytes[..4] != b"\0asm" {
        return Ok(ArtifactInfo {
            kind: ArtifactKind::Unsupported,
            imports: vec![],
            exports: vec![],
        });
    }
    let version = &bytes[4..8];
    if version != [1, 0, 0, 0] && version != [10, 0, 0, 0] {
        return Ok(ArtifactInfo {
            kind: ArtifactKind::Unsupported,
            imports: vec![],
            exports: vec![],
        });
    }
    let component = version == [10, 0, 0, 0];
    let mut pos = 8;
    let mut imports = Vec::new();
    let mut exports = Vec::new();
    while pos < bytes.len() {
        let id = *bytes
            .get(pos)
            .ok_or_else(|| ArtifactError::Malformed("missing section id".into()))?;
        pos += 1;
        let size = read_uleb(bytes, &mut pos)? as usize;
        let end = pos
            .checked_add(size)
            .filter(|e| *e <= bytes.len())
            .ok_or_else(|| ArtifactError::Malformed("section extends past end".into()))?;
        let section = &bytes[pos..end];
        pos = end;
        if !component && id == 2 {
            imports = parse_core_imports(section)?;
        }
        if !component && id == 7 {
            exports = parse_core_exports(section)?;
        }
        // Component import/export sections are intentionally parsed conservatively: names are
        // extracted without interpreting evolving type encodings.
        if component && id == 10 {
            imports = parse_component_names(section)?;
        }
        if component && id == 11 {
            exports = parse_component_names(section)?;
        }
    }
    let kind = if component {
        ArtifactKind::Component
    } else if imports
        .iter()
        .any(|i| i.starts_with("wasi_snapshot_preview1::") || i.starts_with("wasi_unstable::"))
    {
        ArtifactKind::WasiPreview1Module
    } else {
        ArtifactKind::CoreModule
    };
    Ok(ArtifactInfo {
        kind,
        imports,
        exports,
    })
}

fn read_uleb(data: &[u8], pos: &mut usize) -> Result<u32, ArtifactError> {
    let mut value = 0u32;
    for shift in (0..35).step_by(7) {
        let byte = *data
            .get(*pos)
            .ok_or_else(|| ArtifactError::Malformed("truncated LEB128".into()))?;
        *pos += 1;
        value |= u32::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(ArtifactError::Malformed("invalid LEB128".into()))
}
fn read_name(data: &[u8], pos: &mut usize) -> Result<String, ArtifactError> {
    let len = read_uleb(data, pos)? as usize;
    let end = pos
        .checked_add(len)
        .filter(|e| *e <= data.len())
        .ok_or_else(|| ArtifactError::Malformed("truncated name".into()))?;
    let name = std::str::from_utf8(&data[*pos..end])
        .map_err(|_| ArtifactError::Malformed("non-UTF8 name".into()))?
        .to_owned();
    *pos = end;
    Ok(name)
}
fn skip_uleb(data: &[u8], pos: &mut usize) -> Result<(), ArtifactError> {
    let _ = read_uleb(data, pos)?;
    Ok(())
}
fn parse_core_imports(data: &[u8]) -> Result<Vec<String>, ArtifactError> {
    let mut pos = 0;
    let count = read_uleb(data, &mut pos)?;
    let mut out = Vec::new();
    for _ in 0..count {
        let module = read_name(data, &mut pos)?;
        let name = read_name(data, &mut pos)?;
        let kind = *data
            .get(pos)
            .ok_or_else(|| ArtifactError::Malformed("truncated import kind".into()))?;
        pos += 1;
        skip_import_type(data, &mut pos, kind)?;
        out.push(format!("{module}::{name}"));
    }
    if pos != data.len() {
        return Err(ArtifactError::Malformed("trailing import data".into()));
    }
    Ok(out)
}
fn skip_import_type(data: &[u8], pos: &mut usize, kind: u8) -> Result<(), ArtifactError> {
    match kind {
        0 | 4 => skip_uleb(data, pos),
        1 => {
            *pos += 1;
            skip_limits(data, pos)
        }
        2 => skip_limits(data, pos),
        3 => {
            *pos += 2;
            if *pos <= data.len() {
                Ok(())
            } else {
                Err(ArtifactError::Malformed("truncated global type".into()))
            }
        }
        _ => Err(ArtifactError::Malformed("unknown import kind".into())),
    }
}
fn skip_limits(data: &[u8], pos: &mut usize) -> Result<(), ArtifactError> {
    let flags = *data
        .get(*pos)
        .ok_or_else(|| ArtifactError::Malformed("truncated limits".into()))?;
    *pos += 1;
    skip_uleb(data, pos)?;
    if flags & 1 != 0 {
        skip_uleb(data, pos)?;
    }
    Ok(())
}
fn parse_core_exports(data: &[u8]) -> Result<Vec<String>, ArtifactError> {
    let mut pos = 0;
    let count = read_uleb(data, &mut pos)?;
    let mut out = Vec::new();
    for _ in 0..count {
        let name = read_name(data, &mut pos)?;
        if pos >= data.len() {
            return Err(ArtifactError::Malformed("truncated export kind".into()));
        };
        pos += 1;
        skip_uleb(data, &mut pos)?;
        out.push(name);
    }
    if pos != data.len() {
        return Err(ArtifactError::Malformed("trailing export data".into()));
    };
    Ok(out)
}
fn parse_component_names(data: &[u8]) -> Result<Vec<String>, ArtifactError> {
    let mut pos = 0;
    let count = read_uleb(data, &mut pos)?;
    let mut names = Vec::new();
    if count > 0 {
        names.push(read_name(data, &mut pos)?);
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn headers_are_classified() {
        assert_eq!(
            inspect_bytes(b"\0asm\x01\0\0\0").unwrap().kind,
            ArtifactKind::CoreModule
        );
        assert_eq!(
            inspect_bytes(b"\0asm\x0a\0\0\0").unwrap().kind,
            ArtifactKind::Component
        );
        assert_eq!(
            inspect_bytes(b"bad").unwrap().kind,
            ArtifactKind::Unsupported
        );
    }
    #[test]
    fn malformed_section_is_rejected() {
        assert!(inspect_bytes(b"\0asm\x01\0\0\0\x01\x7f").is_err());
    }
}
