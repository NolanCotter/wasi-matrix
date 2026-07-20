use crate::MatrixResult;
use anyhow::Result;
use std::fmt::Write;
use std::fs;
use std::path::Path;
pub fn sorted(mut results: Vec<MatrixResult>) -> Vec<MatrixResult> {
    results.sort_by(|a, b| (&a.fixture, &a.runtime).cmp(&(&b.fixture, &b.runtime)));
    results
}
pub fn terminal(results: &[MatrixResult]) -> String {
    let mut out = String::from("fixture\truntime\tstatus\tduration_ms\n");
    for r in results {
        let _ = writeln!(
            out,
            "{}\t{}\t{:?}\t{}",
            r.fixture, r.runtime, r.status, r.duration_ms
        );
    }
    out
}
pub fn markdown(results: &[MatrixResult]) -> String {
    let mut out = String::from("| Fixture | Runtime | Status | Duration |\n|---|---|---|---:|\n");
    for r in results {
        let _ = writeln!(
            out,
            "| {} | {} | {:?} | {} ms |",
            r.fixture, r.runtime, r.status, r.duration_ms
        );
    }
    out
}
pub fn html(results: &[MatrixResult]) -> String {
    let rows = results
        .iter()
        .map(|r| {
            format!(
                "<tr><td>{}</td><td>{}</td><td>{:?}</td><td>{} ms</td></tr>",
                escape(&r.fixture),
                escape(&r.runtime),
                r.status,
                r.duration_ms
            )
        })
        .collect::<String>();
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>WASI Matrix</title><style>body{{font-family:system-ui;margin:2rem}}td,th{{padding:.4rem;border:1px solid #ccc}}table{{border-collapse:collapse}}</style></head><body><h1>WASI Matrix</h1><table><tr><th>Fixture</th><th>Runtime</th><th>Status</th><th>Duration</th></tr>{rows}</table></body></html>"
    )
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
pub fn write_all(results: Vec<MatrixResult>, directory: &Path) -> Result<()> {
    let results = sorted(results);
    fs::create_dir_all(directory)?;
    fs::write(
        directory.join("results.json"),
        serde_json::to_string_pretty(&results)?,
    )?;
    fs::write(directory.join("report.md"), markdown(&results))?;
    fs::write(directory.join("report.html"), html(&results))?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CapabilityResult, ResultStatus};
    fn one(name: &str) -> MatrixResult {
        MatrixResult {
            fixture: name.into(),
            artifact: String::new(),
            runtime: "wasmer".into(),
            runtime_version: None,
            command: vec![],
            status: ResultStatus::Passed,
            exit_status: Some(0),
            stdout: String::new(),
            stderr: String::new(),
            duration_ms: 1,
            timed_out: false,
            capability_result: CapabilityResult::Satisfied,
        }
    }
    #[test]
    fn deterministic() {
        assert_eq!(
            terminal(&sorted(vec![one("b"), one("a")])),
            terminal(&sorted(vec![one("a"), one("b")]))
        );
    }
}
