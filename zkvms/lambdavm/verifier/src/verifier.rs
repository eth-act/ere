use ere_verifier_core::{ExitCode, PublicValues, zkVMVerifier};
use lambda_vm_prover::{GoldilocksCubicProofOptions, verify_with_options};

use crate::{Error, LambdaVMProgramVk, LambdaVMProof};

const NAME: &str = "lambdavm";
const SDK_VERSION: &str = "v0.1.0";

/// FRI blowup factor that proofs are generated and verified with.
///
/// A proof does not carry its proof options, so the prover and the verifier
/// must agree on them.
///
/// According to https://github.com/yetanotherco/lambda_vm/blob/v0.1.0/bin/cli/src/main.rs#L215-L217.
pub const BLOWUP_FACTOR: u8 = 2;

/// Verifier bound to a specific compiled guest program.
///
/// Implements [`zkVMVerifier`]. Holds the [`LambdaVMProgramVk`], the guest ELF
/// needed to authenticate proofs.
#[derive(Clone, Debug)]
pub struct LambdaVMVerifier {
    program_vk: LambdaVMProgramVk,
}

impl LambdaVMVerifier {
    /// Creates a new verifier bound to `program_vk`.
    pub fn new(program_vk: LambdaVMProgramVk) -> Self {
        Self { program_vk }
    }
}

impl zkVMVerifier for LambdaVMVerifier {
    type ProgramVk = LambdaVMProgramVk;
    type Proof = LambdaVMProof;
    type Error = Error;

    fn program_vk(&self) -> &LambdaVMProgramVk {
        &self.program_vk
    }

    fn verify(&self, proof: &LambdaVMProof) -> Result<PublicValues, Error> {
        let options = GoldilocksCubicProofOptions::with_blowup(BLOWUP_FACTOR)
            .map_err(|err| Error::InvalidProofOptions(err.to_string()))?;

        if !verify_with_options(&proof.0, &self.program_vk.0, &options, None, None)? {
            return Err(Error::InvalidProof);
        }

        Ok(proof.0.public_output.as_slice().into())
    }

    fn verify_any_exit_code(
        &self,
        proof: &LambdaVMProof,
    ) -> Result<(ExitCode, PublicValues), Error> {
        self.verify(proof)
            .map(|public_values| (ExitCode(0), public_values))
    }

    fn name(&self) -> &'static str {
        NAME
    }

    fn sdk_version(&self) -> &'static str {
        SDK_VERSION
    }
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
            detect_dep_version(&cargo_lock, "ere-verifier-lambdavm", "lambda-vm-prover")
        );
    }
}
