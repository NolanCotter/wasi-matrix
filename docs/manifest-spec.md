# Manifest specification

WASI Matrix consumes TOML. A manifest contains one or more `[[fixture]]` tables. All paths are relative to the manifest.

| Field | Type | Required | Meaning |
|---|---|---:|---|
| `name` | string | yes | Unique fixture identifier. |
| `component` | path | yes | Module or component under test. |
| `arguments` | string array | no | Guest command arguments. |
| `environment_allowlist` | string array | no | Parent environment variable names to copy. |
| `preopened_directories` | path array | no | Existing relative directories made available to the guest. `..` and absolute paths are rejected. |
| `expected_stdout` | string | no | Exact stdout expectation. |
| `expected_stderr` | string | no | Exact stderr expectation. |
| `expected_exit_status` | integer | no | Expected process status. |
| `timeout_seconds` | integer | no | Positive wall-clock limit; defaults to 10. |
| `required_runtime_capabilities` | capability array | no | `arguments`, `environment`, `filesystem_preopen`, `network_sandbox`. |

The process environment is empty unless a listed variable exists in the caller's environment. Network sandboxing is never assumed; it must be explicitly supported by an adapter.
