use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::{Path, PathBuf};
use wasi_matrix::artifact::inspect_path;
use wasi_matrix::manifest::{Fixture, load};
use wasi_matrix::report;
use wasi_matrix::runner::{matrix, run_fixture};
use wasi_matrix::runtime::discover;

#[derive(Parser)]
#[command(
    name = "wasi-matrix",
    version,
    about = "Record local WebAssembly runtime compatibility"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
    #[arg(long="runtime", value_parser=parse_runtime, global=true, help="Override discovery with NAME=PATH (repeatable)")]
    runtimes: Vec<(String, PathBuf)>,
}
#[derive(Subcommand)]
enum Commands {
    Runtimes,
    Inspect {
        file: PathBuf,
    },
    Run {
        file: PathBuf,
        #[arg(long, default_value_t = 10)]
        timeout: u64,
    },
    Test {
        manifest: PathBuf,
    },
    Report {
        #[arg(long,value_enum,default_value_t=ReportFormat::Terminal)]
        format: ReportFormat,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    Init,
}
#[derive(ValueEnum, Clone)]
enum ReportFormat {
    Terminal,
    Json,
    Markdown,
    Html,
}
fn parse_runtime(raw: &str) -> Result<(String, PathBuf), String> {
    let (name, path) = raw
        .split_once('=')
        .ok_or_else(|| "must use NAME=PATH".to_owned())?;
    match name.to_ascii_lowercase().as_str() {
        "wasmtime" | "wasmer" | "wasmedge" => Ok((name.into(), PathBuf::from(path))),
        _ => Err("runtime must be wasmtime, wasmer, or wasmedge".into()),
    }
}
fn main() -> Result<()> {
    let cli = Cli::parse();
    let runtimes = discover(&cli.runtimes);
    match cli.command {
        Commands::Runtimes => {
            println!("runtime\tpath\tversion\tcapabilities");
            for r in runtimes {
                println!(
                    "{}\t{}\t{}\t{}",
                    r.kind.name(),
                    r.path.display(),
                    r.version.unwrap_or_else(|| "unknown".into()),
                    r.capabilities
                        .iter()
                        .map(|c| format!("{c:?}"))
                        .collect::<Vec<_>>()
                        .join(",")
                );
            }
        }
        Commands::Inspect { file } => println!(
            "{}",
            serde_json::to_string_pretty(
                &inspect_path(&file).with_context(|| format!("inspecting {}", file.display()))?
            )?
        ),
        Commands::Run { file, timeout } => {
            let fixture = Fixture {
                name: file
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                component: file.clone(),
                arguments: vec![],
                environment_allowlist: vec![],
                preopened_directories: vec![],
                expected_stdout: None,
                expected_stderr: None,
                expected_exit_status: None,
                timeout_seconds: timeout,
                required_runtime_capabilities: Default::default(),
            };
            let results = runtimes
                .iter()
                .map(|r| run_fixture(Some(r), &fixture, Path::new(".")))
                .collect();
            persist_and_print(results)?;
        }
        Commands::Test { manifest } => {
            let m = load(&manifest)?;
            let base = manifest.parent().unwrap_or(Path::new("."));
            persist_and_print(matrix(&m.fixture, &runtimes, base))?;
        }
        Commands::Report { format, output } => {
            let path = Path::new(".wasi-matrix/results.json");
            let data = std::fs::read_to_string(path)
                .context("no saved matrix; run `wasi-matrix test` first")?;
            let mut results: Vec<wasi_matrix::MatrixResult> = serde_json::from_str(&data)?;
            results = report::sorted(results);
            let rendered = match format {
                ReportFormat::Terminal => report::terminal(&results),
                ReportFormat::Json => serde_json::to_string_pretty(&results)?,
                ReportFormat::Markdown => report::markdown(&results),
                ReportFormat::Html => report::html(&results),
            };
            if let Some(path) = output {
                std::fs::write(path, rendered)?
            } else {
                print!("{rendered}")
            }
        }
        Commands::Init => init()?,
    };
    Ok(())
}
fn persist_and_print(results: Vec<wasi_matrix::MatrixResult>) -> Result<()> {
    report::write_all(results.clone(), Path::new(".wasi-matrix"))?;
    print!("{}", report::terminal(&report::sorted(results)));
    Ok(())
}
fn init() -> Result<()> {
    let path = Path::new("wasi-matrix.toml");
    if path.exists() {
        bail!("{} already exists", path.display())
    }
    std::fs::write(path, EXAMPLE_MANIFEST)?;
    println!("created {}", path.display());
    Ok(())
}
const EXAMPLE_MANIFEST: &str = r#"# WASI Matrix manifest. Paths are relative to this file.
[[fixture]]
name = "hello-preview1"
component = "fixtures/hello.wasm"
arguments = ["hello"]
environment_allowlist = ["LANG"]
preopened_directories = []
expected_stdout = "hello\\n"
expected_stderr = ""
expected_exit_status = 0
timeout_seconds = 5
required_runtime_capabilities = ["arguments", "environment"]
"#;
