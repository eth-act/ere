use std::{borrow::Borrow, sync::LazyLock};

use ere_verifier_core::{ExitCode, PublicValues, zkVMVerifier};
use sp1_hypercube::PrimeField32;
use sp1_recursion_executor::{RECURSIVE_PROOF_NUM_PV_ELTS, RecursionPublicValues};
use sp1_verifier::{SP1ProofMode, compressed::SP1CompressedVerifier};

use crate::{Error, SP1ProgramVk, SP1Proof};

const NAME: &str = "sp1";
const SDK_VERSION: &str = "v6.10.0";

/// Circuit version that an accepted proof carries in `sp1_version`, from <https://github.com/succinctlabs/sp1/blob/v6.10.0/crates/prover/src/lib.rs#L19>.
pub const SP1_CIRCUIT_VERSION: &str = "v6.1.0";

static COMPRESSED_VERIFIER: LazyLock<SP1CompressedVerifier> =
    LazyLock::new(SP1CompressedVerifier::new);

/// Verifier bound to a specific compiled guest program.
#[derive(Clone, Copy, Debug)]
pub struct SP1Verifier {
    program_vk: SP1ProgramVk,
}

impl SP1Verifier {
    /// Creates a new verifier bound to `program_vk`.
    pub fn new(program_vk: SP1ProgramVk) -> Self {
        LazyLock::force(&COMPRESSED_VERIFIER);
        Self { program_vk }
    }
}

impl zkVMVerifier for SP1Verifier {
    type ProgramVk = SP1ProgramVk;
    type Proof = SP1Proof;
    type Error = Error;

    fn program_vk(&self) -> &SP1ProgramVk {
        &self.program_vk
    }

    fn verify(&self, proof: &SP1Proof) -> Result<PublicValues, Error> {
        let (exit_code, public_values) = self.verify_any_exit_code(proof)?;
        if exit_code != ExitCode(0) {
            return Err(Error::ExecutionFailed(exit_code.0));
        }
        Ok(public_values)
    }

    fn verify_any_exit_code(&self, proof: &SP1Proof) -> Result<(ExitCode, PublicValues), Error> {
        let exit_code = extract_exit_code(&proof.0.proof)?;

        let Some(compressed_proof) = proof.0.proof.try_as_compressed_ref() else {
            return Err(Error::UnexpectedProofKind(proof.0.mode()));
        };

        let public_values = proof.0.public_values.as_slice();

        if proof.0.sp1_version != SP1_CIRCUIT_VERSION {
            return Err(Error::UnexpectedSp1Version);
        }

        COMPRESSED_VERIFIER.verify_compressed_with_public_values(
            compressed_proof,
            public_values,
            &self.program_vk.0,
        )?;

        Ok((exit_code, public_values.into()))
    }

    fn name(&self) -> &'static str {
        NAME
    }

    fn sdk_version(&self) -> &'static str {
        SDK_VERSION
    }
}

/// Exit code that a compressed proof commits to. A canonical KoalaBear element is less than 2^31,
/// so it fits into an `i32`.
pub fn extract_exit_code(proof: &sp1_verifier::SP1Proof) -> Result<ExitCode, Error> {
    let Some(proof) = proof.try_as_compressed_ref() else {
        return Err(Error::UnexpectedProofKind(SP1ProofMode::from(proof)));
    };
    (proof.proof.public_values.len() == RECURSIVE_PROOF_NUM_PV_ELTS)
        .then(|| {
            let public_values: &RecursionPublicValues<_> =
                proof.proof.public_values.as_slice().borrow();
            ExitCode(public_values.exit_code.as_canonical_u32() as i32)
        })
        .ok_or(Error::ExitCodeExtractionFailed)
}

#[cfg(test)]
mod tests {
    use ere_util_build::{detect_dep_version, workspace};

    use super::*;

    #[test]
    fn sdk_version() {
        let cargo_lock = workspace().unwrap().join("Cargo.lock");
        assert_eq!(
            SDK_VERSION,
            detect_dep_version(&cargo_lock, "ere-verifier-sp1", "sp1-verifier")
        );
    }
}
