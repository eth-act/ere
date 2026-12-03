use anyhow::{Context, Error};
use ere_compiler_core::Elf;
use ere_prover_core::{ProverResource, zkVMProver};
use tracing::info;

use crate::{NewProver, construct_zkvm};

pub fn run<P: zkVMProver>(
    new_prover: NewProver<P>,
    elf: Elf,
    resource: ProverResource,
) -> Result<(), Error> {
    construct_zkvm(new_prover, elf, resource)?
        .preprocess()
        .context("failed to preprocess")?;
    info!("preprocessed the ELF");
    Ok(())
}
