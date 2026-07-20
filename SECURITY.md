# Security policy

Please report suspected vulnerabilities privately to the maintainers of the repository rather than opening a public issue. Include a minimal reproduction, affected version, impact, and any suggested mitigation.

WASI Matrix invokes executables already installed on the local machine. Treat test artifacts and configured runtime paths as code you trust. Its limits and adapter flags reduce accidental access but are not a security guarantee.
