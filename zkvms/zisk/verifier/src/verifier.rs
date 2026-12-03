use ere_verifier_core::{ExitCode, PublicValues, zkVMVerifier};
use zisk_verifier::{VADCOP_FINAL_COMPRESSED_VK_BLAKE3, verify_vadcop_final};

use crate::{Error, ZiskProgramVk, ZiskProof};

const NAME: &str = "zisk";
const SDK_VERSION: &str = "v1.4.0-alpha";

/// Hash family of [`VADCOP_FINAL_COMPRESSED_VK_BLAKE3`]. Proofs from any other family cannot
/// authenticate against it and are rejected.
pub const VADCOP_FINAL_HASH_FAMILY: &str = "blake3";

/// Verifier bound to a specific compiled guest program.
///
/// Implements [`zkVMVerifier`]. Holds the pre-computed [`ZiskProgramVk`]
/// needed to authenticate proofs.
#[derive(Clone, Copy, Debug)]
pub struct ZiskVerifier {
    program_vk: ZiskProgramVk,
}

impl ZiskVerifier {
    /// Creates a new verifier bound to `program_vk`.
    pub fn new(program_vk: ZiskProgramVk) -> Self {
        Self { program_vk }
    }
}

impl zkVMVerifier for ZiskVerifier {
    type ProgramVk = ZiskProgramVk;
    type Proof = ZiskProof;
    type Error = Error;

    fn program_vk(&self) -> &ZiskProgramVk {
        &self.program_vk
    }

    fn verify(&self, proof: &ZiskProof) -> Result<PublicValues, Self::Error> {
        let (program_vk, public_values) = proof.program_vk_and_public_values()?;

        ensure_program_vk_matches(self.program_vk, program_vk)?;

        if !verify_vadcop_final(&proof.0, &VADCOP_FINAL_COMPRESSED_VK_BLAKE3) {
            return Err(Error::InvalidProof);
        }

        Ok(public_values)
    }

    fn verify_any_exit_code(
        &self,
        proof: &ZiskProof,
    ) -> Result<(ExitCode, PublicValues), Self::Error> {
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

/// Returns [`Error::UnexpectedProgramVk`] when a proof's embedded `program_vk` does not match the
/// one preprocessed at construction time.
pub fn ensure_program_vk_matches(expected: ZiskProgramVk, got: ZiskProgramVk) -> Result<(), Error> {
    if expected != got {
        return Err(Error::UnexpectedProgramVk { expected, got });
    }
    Ok(())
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
            detect_dep_version(&cargo_lock, "ere-verifier-zisk", "zisk-verifier")
        );
    }
}
