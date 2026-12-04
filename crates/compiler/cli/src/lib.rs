use std::path::PathBuf;

use anyhow::{Context, Error};
use clap::Parser;
use ere_catalog::CompilerKind;
use ere_compiler_core::Compiler;
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(author, version)]
struct Args {
    /// Compiler kind to use
    #[arg(long, value_parser = <CompilerKind as core::str::FromStr>::from_str)]
    compiler_kind: CompilerKind,
    /// Directory of the guest program
    #[arg(long)]
    guest_dir: PathBuf,
    /// Directory where the compiled ELF will be written
    #[arg(long)]
    output_dir: PathBuf,
    /// Name of the output ELF file (optional)
    #[arg(long)]
    elf_name: Option<String>,
    /// Extra args forwarded to the underlying compiler
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    args: Vec<String>,
}

/// Runs the `ere-compiler` command line with `rust` for [`CompilerKind::Rust`] and
/// `rust_customized` for [`CompilerKind::RustCustomized`].
pub fn run(rust: impl Compiler, rust_customized: impl Compiler) -> Result<(), Error> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let args = Args::parse();

    // Create output directory if it doesn't exist
    if !args.output_dir.exists() {
        std::fs::create_dir_all(&args.output_dir)
            .with_context(|| "Failed to create output directory")?;
    }

    let elf = match args.compiler_kind {
        CompilerKind::Rust => rust.compile(args.guest_dir, &args.args)?,
        CompilerKind::RustCustomized => rust_customized.compile(args.guest_dir, &args.args)?,
    };

    if let Some(elf_name) = args.elf_name {
        let path = args.output_dir.join(elf_name);
        std::fs::write(&path, &elf).with_context(|| format!("Failed to write ELF to {path:?}"))?;
    }

    Ok(())
}
