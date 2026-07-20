# Compatibility terminology

- **Core module**: a binary with the WebAssembly core version header.
- **WASI Preview 1 module**: a core module importing `wasi_snapshot_preview1` or `wasi_unstable`.
- **Component**: a binary with the Component Model version header.
- **Missing runtime**: no selected local executable exists.
- **Unsupported format**: input is not a supported, parseable Wasm binary.
- **Runtime crash**: the runtime exited unsuccessfully without a timeout.
- **Timeout**: the controlled wall-clock limit was reached and the child was terminated.
- **Expectation mismatch**: execution completed but configured stdout, stderr, or exit status differed.
- **Capability unavailable**: a required capability is not verified by the adapter.
