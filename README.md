# WASI Matrix

WASI Matrix is a local-first, open-source Rust CLI that determines whether WebAssembly modules and components work across installed runtimes and records a reproducible compatibility matrix.

It supports local Wasmtime, Wasmer, and WasmEdge adapters. It never downloads runtimes. A result is an observation from the selected local runtime, not a security guarantee.

## Quick start

```sh
cargo install --path .
wasi-matrix runtimes
wasi-matrix inspect fixture.wasm
wasi-matrix init
wasi-matrix test wasi-matrix.toml
wasi-matrix report --format markdown
```

Use an explicit executable when it is not on `PATH`:

```sh
wasi-matrix --runtime wasmtime=/opt/wasmtime/bin/wasmtime test wasi-matrix.toml
```

`test` writes deterministic JSON, Markdown, and static HTML output under `.wasi-matrix/`. See [the manifest specification](docs/manifest-spec.md), [adapter guide](docs/runtime-adapters.md), and [terminology](docs/terminology.md).

## Safety model

The child process starts with an empty environment. Only names in `environment_allowlist` are copied from the parent environment. No directories are preopened unless listed in the manifest. Runtime adapters do not claim network sandboxing: `network_sandbox` is reported unavailable unless an adapter can demonstrate runtime enforcement.

Commands and reports redact environment values. Do not put secrets in positional arguments or artifact paths.

## Development

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release --workspace
git diff --check
```

Contributions are welcome; read [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md).
