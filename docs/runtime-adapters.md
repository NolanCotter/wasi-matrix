# Runtime adapter guide

Adapters are deliberately small command builders. Discovery checks explicit `--runtime NAME=PATH` paths first, then the executable name on `PATH`; it never downloads anything.

| Adapter | Base invocation | Environment and directories |
|---|---|---|
| Wasmtime | `wasmtime run FILE` | `--env=KEY=VALUE`, `--dir=PATH` |
| Wasmer | `wasmer FILE` | `--env=KEY=VALUE`, `--dir=PATH` |
| WasmEdge | `wasmedge FILE` | `--env=KEY=VALUE`, `--dir=PATH` |

Each adapter reports its `--version` first non-empty line. Add an adapter by giving it a unique name, deterministic discovery order, version parser, capability declaration, and fake-executable tests. Only claim a capability when the adapter proves the selected runtime enforces it.
