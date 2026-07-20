use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::artifact::{ArtifactKind, inspect_path};
use crate::manifest::Fixture;
use crate::runtime::{Runtime, RuntimeKind};
use crate::{CapabilityResult, MatrixResult, ResultStatus};

const OUTPUT_LIMIT: usize = 1024 * 1024;

pub fn run_fixture(runtime: Option<&Runtime>, fixture: &Fixture, base: &Path) -> MatrixResult {
    let artifact = base.join(&fixture.component);
    let fixture_name = fixture.name.clone();
    let Some(runtime) = runtime else {
        return result(
            fixture_name,
            artifact,
            "missing".into(),
            None,
            vec![],
            ResultStatus::MissingRuntime,
            None,
            String::new(),
            "runtime not installed".into(),
            0,
            false,
            CapabilityResult::NotRequested,
        );
    };
    let version = runtime.version.clone();
    let capability_result = check_capabilities(runtime, fixture);
    if let CapabilityResult::Unavailable { .. } = capability_result {
        return result(
            fixture_name,
            artifact,
            runtime.kind.name().into(),
            version,
            vec![],
            ResultStatus::CapabilityUnavailable,
            None,
            String::new(),
            String::new(),
            0,
            false,
            capability_result,
        );
    }
    let info = match inspect_path(&artifact) {
        Ok(i) => i,
        Err(e) => {
            return result(
                fixture_name,
                artifact,
                runtime.kind.name().into(),
                version,
                vec![],
                ResultStatus::UnsupportedFormat,
                None,
                String::new(),
                e.to_string(),
                0,
                false,
                capability_result,
            );
        }
    };
    if info.kind == ArtifactKind::Unsupported {
        return result(
            fixture_name,
            artifact,
            runtime.kind.name().into(),
            version,
            vec![],
            ResultStatus::UnsupportedFormat,
            None,
            String::new(),
            "not a supported WebAssembly binary".into(),
            0,
            false,
            capability_result,
        );
    }
    let parent_environment = std::env::vars().collect();
    let (mut command, display) =
        build_command_with_env(runtime, fixture, base, &artifact, &parent_environment);
    let started = Instant::now();
    let child = match command.spawn() {
        Ok(c) => c,
        Err(e) => {
            return result(
                fixture_name,
                artifact,
                runtime.kind.name().into(),
                version,
                display,
                ResultStatus::ExecutionFailed,
                None,
                String::new(),
                e.to_string(),
                started.elapsed().as_millis(),
                false,
                capability_result,
            );
        }
    };
    let (status, stdout, stderr, timed_out) =
        capture(child, Duration::from_secs(fixture.timeout_seconds));
    let duration = started.elapsed().as_millis();
    let exit = status.and_then(|s| s.code());
    let mut outcome = if timed_out {
        ResultStatus::Timeout
    } else if exit.unwrap_or(1) != 0 {
        ResultStatus::RuntimeCrash
    } else {
        ResultStatus::Passed
    };
    if outcome == ResultStatus::Passed && !matches_expectations(fixture, &stdout, &stderr, exit) {
        outcome = ResultStatus::ExpectationMismatch
    }
    result(
        fixture_name,
        artifact,
        runtime.kind.name().into(),
        version,
        display,
        outcome,
        exit,
        stdout,
        stderr,
        duration,
        timed_out,
        capability_result,
    )
}
#[allow(clippy::too_many_arguments)]
fn result(
    fixture: String,
    artifact: PathBuf,
    runtime: String,
    version: Option<String>,
    command: Vec<String>,
    status: ResultStatus,
    exit: Option<i32>,
    stdout: String,
    stderr: String,
    duration: u128,
    timed_out: bool,
    cap: CapabilityResult,
) -> MatrixResult {
    MatrixResult {
        fixture,
        artifact: artifact.display().to_string(),
        runtime,
        runtime_version: version,
        command,
        status,
        exit_status: exit,
        stdout,
        stderr,
        duration_ms: duration,
        timed_out,
        capability_result: cap,
    }
}
fn check_capabilities(runtime: &Runtime, fixture: &Fixture) -> CapabilityResult {
    for c in &fixture.required_runtime_capabilities {
        if !runtime.capabilities.contains(c) {
            return CapabilityResult::Unavailable {
                capability: format!("{c:?}"),
                reason: "adapter cannot verify that this runtime enforces it".into(),
            };
        }
    }
    CapabilityResult::Satisfied
}
fn build_command_with_env(
    runtime: &Runtime,
    fixture: &Fixture,
    base: &Path,
    artifact: &Path,
    parent_environment: &BTreeMap<String, String>,
) -> (Command, Vec<String>) {
    let mut cmd = Command::new(&runtime.path);
    cmd.env_clear()
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut shown = vec![runtime.path.display().to_string()];
    match runtime.kind {
        RuntimeKind::Wasmtime => {
            cmd.arg("run");
            shown.push("run".into());
        }
        RuntimeKind::Wasmer | RuntimeKind::WasmEdge => {}
    }
    for key in &fixture.environment_allowlist {
        if let Some(value) = parent_environment.get(key) {
            let arg = format!("--env={key}={value}");
            cmd.arg(arg);
            shown.push(format!("--env={key}=<redacted>"));
        }
    }
    for dir in &fixture.preopened_directories {
        let dir = base.join(dir);
        let arg = format!("--dir={}", dir.display());
        cmd.arg(&arg);
        shown.push(arg);
    }
    cmd.arg(artifact);
    shown.push(artifact.display().to_string());
    for arg in &fixture.arguments {
        cmd.arg(arg);
        shown.push(arg.clone());
    }
    (cmd, shown)
}
fn capture(
    mut child: std::process::Child,
    timeout: Duration,
) -> (Option<std::process::ExitStatus>, String, String, bool) {
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let reader =
        |stream: Option<std::process::ChildStdout>| thread::spawn(move || read_limited(stream));
    let out_handle = reader(stdout);
    let err_handle = thread::spawn(move || read_limited_stderr(stderr));
    let start = Instant::now();
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if start.elapsed() >= timeout => {
                timed_out = true;
                let _ = child.kill();
                break child.wait().ok();
            }
            Err(_) => break None,
            _ => thread::sleep(Duration::from_millis(5)),
        }
    };
    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();
    (status, stdout, stderr, timed_out)
}
fn read_limited(mut stream: Option<std::process::ChildStdout>) -> String {
    read_any(&mut stream)
}
fn read_limited_stderr(mut stream: Option<std::process::ChildStderr>) -> String {
    read_any(&mut stream)
}
fn read_any<R: Read>(stream: &mut Option<R>) -> String {
    let mut data = Vec::new();
    let mut truncated = false;
    if let Some(reader) = stream {
        let mut buffer = [0; 8192];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => {
                    let remaining = OUTPUT_LIMIT.saturating_sub(data.len());
                    data.extend_from_slice(&buffer[..n.min(remaining)]);
                    truncated |= n > remaining;
                }
                Err(_) => break,
            }
        }
    }
    let text = String::from_utf8_lossy(&data).into_owned();
    if truncated {
        format!("{text}\n[output truncated]")
    } else {
        text
    }
}
fn matches_expectations(f: &Fixture, stdout: &str, stderr: &str, exit: Option<i32>) -> bool {
    f.expected_stdout.as_ref().is_none_or(|v| v == stdout)
        && f.expected_stderr.as_ref().is_none_or(|v| v == stderr)
        && f.expected_exit_status.is_none_or(|v| Some(v) == exit)
}
pub fn matrix(fixtures: &[Fixture], runtimes: &[Runtime], base: &Path) -> Vec<MatrixResult> {
    let by_kind: BTreeMap<_, _> = runtimes.iter().map(|r| (r.kind, r)).collect();
    let mut results = Vec::new();
    for f in fixtures {
        for kind in RuntimeKind::all() {
            results.push(run_fixture(by_kind.get(&kind).copied(), f, base));
        }
    }
    results.sort_by(|a, b| (&a.fixture, &a.runtime).cmp(&(&b.fixture, &b.runtime)));
    results
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::{collections::BTreeSet, fs};
    use tempfile::tempdir;
    fn fixture(timeout: u64) -> Fixture {
        Fixture {
            name: "x".into(),
            component: "x.wasm".into(),
            arguments: vec![],
            environment_allowlist: vec![],
            preopened_directories: vec![],
            expected_stdout: None,
            expected_stderr: None,
            expected_exit_status: None,
            timeout_seconds: timeout,
            required_runtime_capabilities: BTreeSet::new(),
        }
    }
    #[test]
    fn timeout_terminates() {
        let d = tempdir().unwrap();
        fs::write(d.path().join("x.wasm"), b"\0asm\x01\0\0\0").unwrap();
        let script = d.path().join("runtime");
        fs::write(&script, "#!/bin/sh\nsleep 2\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let r = Runtime {
            kind: RuntimeKind::Wasmer,
            path: script,
            version: None,
            capabilities: BTreeSet::new(),
        };
        let v = run_fixture(Some(&r), &fixture(1), d.path());
        assert_eq!(v.status, ResultStatus::Timeout);
    }

    #[test]
    fn fake_adapters_build_expected_commands() {
        let d = tempdir().unwrap();
        let f = fixture(1);
        for kind in RuntimeKind::all() {
            let runtime = Runtime {
                kind,
                path: d.path().join(kind.name()),
                version: None,
                capabilities: BTreeSet::new(),
            };
            let (_, shown) = build_command_with_env(
                &runtime,
                &f,
                d.path(),
                &d.path().join("x.wasm"),
                &BTreeMap::new(),
            );
            if kind == RuntimeKind::Wasmtime {
                assert_eq!(shown[1], "run");
            } else {
                assert_eq!(shown.len(), 2);
            }
        }
    }

    #[test]
    fn output_is_limited() {
        let mut stream = Some(Cursor::new(vec![b'x'; OUTPUT_LIMIT + 1]));
        let output = read_any(&mut stream);
        assert!(output.ends_with("[output truncated]"));
        assert!(output.len() <= OUTPUT_LIMIT + "\n[output truncated]".len());
    }

    #[test]
    fn environment_is_filtered() {
        let d = tempdir().unwrap();
        let script = d.path().join("runtime");
        let runtime = Runtime {
            kind: RuntimeKind::Wasmer,
            path: script,
            version: None,
            capabilities: BTreeSet::new(),
        };
        let mut f = fixture(1);
        f.environment_allowlist = vec!["ALLOWED".into(), "DENIED".into()];
        let parent_environment = BTreeMap::from([
            ("ALLOWED".into(), "yes".into()),
            ("OTHER".into(), "secret".into()),
        ]);
        let (command, shown) = build_command_with_env(
            &runtime,
            &f,
            d.path(),
            &d.path().join("x.wasm"),
            &parent_environment,
        );
        let environment = command
            .get_envs()
            .filter_map(|(key, value)| value.map(|value| (key.to_owned(), value.to_owned())))
            .collect::<Vec<_>>();
        assert!(environment.is_empty());
        assert!(shown.join(" ").contains("ALLOWED=<redacted>"));
        assert!(!shown.join(" ").contains("yes"));
        assert!(!shown.join(" ").contains("OTHER"));
    }
}
