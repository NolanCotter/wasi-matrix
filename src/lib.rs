//! Local, reproducible compatibility checks for WebAssembly artifacts.

pub mod artifact;
pub mod manifest;
pub mod report;
pub mod runner;
pub mod runtime;

use serde::{Deserialize, Serialize};

/// The stable result schema persisted by the CLI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MatrixResult {
    pub fixture: String,
    pub artifact: String,
    pub runtime: String,
    pub runtime_version: Option<String>,
    pub command: Vec<String>,
    pub status: ResultStatus,
    pub exit_status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u128,
    pub timed_out: bool,
    pub capability_result: CapabilityResult,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum ResultStatus {
    Passed,
    UnsupportedFormat,
    MissingRuntime,
    RuntimeCrash,
    Timeout,
    ExpectationMismatch,
    CapabilityUnavailable,
    ExecutionFailed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityResult {
    Satisfied,
    Unavailable { capability: String, reason: String },
    NotRequested,
}
