_wasi_matrix() { COMPREPLY=( $(compgen -W 'runtimes inspect run test report init --runtime --help --version' -- "${COMP_WORDS[COMP_CWORD]}") ); }
complete -F _wasi_matrix wasi-matrix
