use std::{
    fs,
    io::{self, Read},
    path::PathBuf,
    time::Duration,
};

use anyhow::{Context, Error};
use clap::Parser;
use ere_compiler_core::Elf;
use ere_prover_core::{ProverResource, zkVMProver};
use tracing::info;
use tracing_subscriber::{EnvFilter, Layer, layer::SubscriberExt, util::SubscriberInitExt};

mod commands;
mod metrics;
mod otel;

/// Ere server for zkVM program execution, proof generation and verification.
#[derive(Parser)]
#[command(
    author,
    version,
    override_usage = "ere-server [OPTIONS] [--elf-path <PATH> | --elf-url <URL>] <COMMAND>"
)]
struct Args {
    /// Port number for the server to listen on.
    #[arg(long, default_value = "3000")]
    port: u16,
    /// Mark `/health` as 503 if a single prove has been running longer than this many
    /// milliseconds. Disabled when not set.
    #[arg(long, env = "ERE_PROVE_TIMEOUT_MS")]
    prove_timeout_ms: Option<u64>,
    #[command(
        flatten,
        next_help_heading = "ELF source (read from stdin if none set)"
    )]
    elf: ElfSource,
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Args)]
#[group(multiple = false)]
struct ElfSource {
    /// Path to read the ELF from.
    #[arg(long)]
    elf_path: Option<PathBuf>,
    /// URL to download the ELF from.
    #[arg(long)]
    elf_url: Option<String>,
}

#[derive(clap::Subcommand)]
enum Command {
    #[command(flatten)]
    Server(ProverResource),
    /// Generate the ELF specific program verifying key and write to disk.
    Keygen {
        /// Path to write the encoded program verifying key.
        #[arg(long)]
        program_vk_path: String,
    },
    /// Build the disk caches that the prover reads for the ELF, without starting the prover.
    Preprocess,
}

/// Constructs the prover of one zkVM, for example `SP1Prover::new`.
pub type NewProver<P> = fn(Elf, ProverResource) -> Result<P, <P as zkVMProver>::Error>;

/// Runs the `ere-server` command line with the prover that `new_prover` constructs. The commands
/// `keygen` and `preprocess` construct the prover with `default_resource`. The server uses
/// `default_service_name` as the OpenTelemetry service name when `OTEL_SERVICE_NAME` is not set.
#[tokio::main]
pub async fn run<P: 'static + zkVMProver + Send + Sync>(
    new_prover: NewProver<P>,
    default_resource: ProverResource,
    default_service_name: &str,
) -> Result<(), Error> {
    let args = Args::parse();

    let (tracer_provider, otel_layer) = match &args.command {
        Command::Server(_) => crate::otel::init(default_service_name),
        Command::Keygen { .. } | Command::Preprocess => (None, None),
    };

    tracing_subscriber::registry()
        .with(otel_layer)
        .with(
            tracing_subscriber::fmt::layer()
                .compact()
                .with_filter(EnvFilter::from_default_env()),
        )
        .init();

    let elf = read_elf(args.elf).await?;

    match args.command {
        Command::Server(resource) => {
            let prove_timeout = args.prove_timeout_ms.map(Duration::from_millis);
            commands::server::run(new_prover, args.port, elf, resource, prove_timeout).await?
        }
        Command::Keygen { program_vk_path } => {
            commands::keygen::run(new_prover, elf, default_resource, &program_vk_path)?
        }
        Command::Preprocess => commands::preprocess::run(new_prover, elf, default_resource)?,
    }

    if let Some(provider) = tracer_provider {
        provider.shutdown().ok();
    }

    Ok(())
}

async fn read_elf(elf_source: ElfSource) -> Result<Elf, Error> {
    if let Some(path) = elf_source.elf_path {
        let bytes = fs::read(&path)
            .with_context(|| format!("failed to read ELF from {}", path.display()))?;
        info!("loaded ELF from {}", path.display());
        Ok(Elf(bytes))
    } else if let Some(url) = elf_source.elf_url {
        let bytes = reqwest::get(&url)
            .await
            .with_context(|| format!("failed to GET ELF from {url}"))?
            .error_for_status()
            .with_context(|| format!("bad response fetching ELF from {url}"))?
            .bytes()
            .await
            .with_context(|| format!("failed to read ELF body from {url}"))?
            .to_vec();
        info!("downloaded ELF from {url}");
        Ok(Elf(bytes))
    } else {
        let mut bytes = Vec::new();
        io::stdin()
            .read_to_end(&mut bytes)
            .context("failed to read ELF from stdin")?;
        info!("read ELF from stdin");
        Ok(Elf(bytes))
    }
}

pub(crate) fn construct_zkvm<P: zkVMProver>(
    new_prover: NewProver<P>,
    elf: Elf,
    resource: ProverResource,
) -> Result<P, Error> {
    new_prover(elf, resource).with_context(|| "failed to instantiate zkVMProver")
}
