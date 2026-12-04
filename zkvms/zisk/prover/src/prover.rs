use std::time::Duration;

use ere_compiler_core::Elf;
use ere_prover_core::{
    CommonError, CostEstimation, CostProfile, ExitCode, Input, ProverResource, PublicValues,
    zkVMProver,
};
use ere_verifier_zisk::{ZiskProof, ZiskVerifier};

use crate::{error::Error, sdk::ZiskSdk};

pub struct ZiskProver {
    elf: Elf,
    sdk: ZiskSdk,
    verifier: ZiskVerifier,
}

impl ZiskProver {
    pub fn new(elf: Elf, resource: ProverResource) -> Result<Self, Error> {
        let sdk = ZiskSdk::new(&elf, resource)?;
        let verifier = ZiskVerifier::new(sdk.program_vk());
        Ok(Self { elf, sdk, verifier })
    }
}

impl zkVMProver for ZiskProver {
    type Verifier = ZiskVerifier;
    type Error = Error;

    fn preprocess(&self) -> Result<(), Error> {
        self.sdk.preprocess()
    }

    fn verifier(&self) -> &ZiskVerifier {
        &self.verifier
    }

    fn setup(&mut self, elf: Elf) -> Result<(), Error> {
        if self.elf == elf {
            return Ok(());
        }

        self.sdk.setup(&elf)?;
        self.verifier = ZiskVerifier::new(self.sdk.program_vk());
        self.elf = elf;
        Ok(())
    }

    fn execute(&self, input: &Input) -> Result<(PublicValues, Duration), Error> {
        if input.proofs.is_some() {
            Err(CommonError::unsupported_input("no dedicated proofs stream"))?
        }

        self.sdk.execute(input)
    }

    fn execute_estimated_cost(
        &self,
        input: &Input,
    ) -> Result<(PublicValues, CostEstimation), Error> {
        if input.proofs.is_some() {
            Err(CommonError::unsupported_input("no dedicated proofs stream"))?
        }

        self.sdk.execute_estimated_cost(input)
    }

    fn profile(&self, input: &Input) -> Result<(PublicValues, CostProfile), Error> {
        if input.proofs.is_some() {
            Err(CommonError::unsupported_input("no dedicated proofs stream"))?
        }

        self.sdk.profile(input)
    }

    fn prove(&self, input: &Input) -> Result<(PublicValues, ZiskProof, Duration), Error> {
        if input.proofs.is_some() {
            Err(CommonError::unsupported_input("no dedicated proofs stream"))?
        }

        let (public_values, proof, proving_time) = self.sdk.prove(input)?;

        Ok((public_values, proof, proving_time))
    }

    fn prove_any_exit_code(
        &self,
        input: &Input,
    ) -> Result<(ExitCode, PublicValues, ZiskProof, Duration), Error> {
        self.prove(input)
            .map(|(public_values, proof, duration)| (ExitCode(0), public_values, proof, duration))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::{Mutex, MutexGuard, OnceLock};

    use ere_compiler_core::{Compiler, Elf};
    use ere_compiler_zisk::ZiskRustRv64imaCustomized;
    use ere_prover_core::{Input, ProverResource, RemoteProverConfig, zkVMProver};
    use ere_util_test::{
        codec::BincodeLegacy,
        host::{
            TestCase, profile_root_cost, run_zkvm_execute, run_zkvm_execute_estimated_cost,
            run_zkvm_profile, run_zkvm_profile_without_function_symbols,
            run_zkvm_profile_zkvm_interface, run_zkvm_prove, run_zkvm_switchable,
            testing_guest_directory,
        },
        program::{basic::BasicProgram, zkvm_interface},
    };
    use zisk_core::STACK_SIZE;
    use zisk_prover_backend::GuestProgram;
    use zisk_rom_setup::{get_assembly_file_paths_from_id, get_elf_data_hash};
    use zisk_transpiler_common::ZiskTranspiler;
    use ziskemu::{MEM_WRITE_COST, ROM_READ_COST};

    use crate::{
        prover::ZiskProver,
        sdk::local::{build_setup_binaries, compute_program_vk},
    };

    pub(crate) fn basic_elf() -> Elf {
        static ELF: OnceLock<Elf> = OnceLock::new();
        ELF.get_or_init(|| {
            ZiskRustRv64imaCustomized
                .compile(testing_guest_directory("zisk", "basic_rust"), &[])
                .unwrap()
        })
        .clone()
    }

    fn zkvm_interface_elf() -> Elf {
        static ELF: OnceLock<Elf> = OnceLock::new();
        ELF.get_or_init(|| {
            ZiskRustRv64imaCustomized
                .compile(testing_guest_directory("zisk", "zkvm_interface"), &[])
                .unwrap()
        })
        .clone()
    }

    pub(crate) fn zkvm() -> MutexGuard<'static, ZiskProver> {
        static ZKVM: OnceLock<Mutex<ZiskProver>> = OnceLock::new();
        ZKVM.get_or_init(|| {
            let resource = if cfg!(feature = "cuda") {
                ProverResource::Gpu
            } else {
                ProverResource::Cpu
            };
            Mutex::new(ZiskProver::new(basic_elf(), resource).unwrap())
        })
        .lock()
        .unwrap()
    }

    pub(crate) fn with_basic_elf<T: zkVMProver>(mut zkvm: MutexGuard<T>) -> MutexGuard<T> {
        zkvm.setup(basic_elf()).unwrap();
        zkvm
    }

    fn with_zkvm_interface<T: zkVMProver>(mut zkvm: MutexGuard<T>) -> MutexGuard<T> {
        zkvm.setup(zkvm_interface_elf()).unwrap();
        zkvm
    }

    #[test]
    fn test_deterministic_program_vk() {
        let program = GuestProgram::from_bytes("guest", basic_elf().0);
        let resource = if cfg!(feature = "cuda") {
            ProverResource::Gpu
        } else {
            ProverResource::Cpu
        };
        let program_vk = || compute_program_vk(&resource, &program).unwrap();
        assert_eq!(program_vk(), program_vk());
    }

    #[test]
    fn test_preprocess() {
        let elf = basic_elf();
        let cache_dir = tempfile::tempdir().unwrap();
        build_setup_binaries(&elf, cache_dir.path()).unwrap();
        for binary in
            get_assembly_file_paths_from_id(&get_elf_data_hash(&elf), cache_dir.path(), false)
        {
            assert!(binary.exists(), "{} is missing", binary.display());
        }
    }

    #[test]
    fn test_execute() {
        let zkvm = with_basic_elf(zkvm());
        let test_case = BasicProgram::<BincodeLegacy>::valid_test_case();
        run_zkvm_execute(&*zkvm, &test_case);
    }

    #[test]
    fn test_execute_invalid_test_case() {
        let zkvm = with_basic_elf(zkvm());
        for input in [
            Input::new(),
            BasicProgram::<BincodeLegacy>::invalid_test_case().input(),
        ] {
            zkvm.execute(&input).unwrap_err();
        }
    }

    #[test]
    fn test_execute_estimated_cost() {
        let zkvm = with_basic_elf(zkvm());
        let test_case = BasicProgram::<BincodeLegacy>::valid_test_case();
        run_zkvm_execute_estimated_cost(&*zkvm, &test_case);
    }

    #[test]
    fn test_profile() {
        let zkvm = with_basic_elf(zkvm());
        let test_case = BasicProgram::<BincodeLegacy>::valid_test_case();
        let profile = run_zkvm_profile(&*zkvm, &test_case);
        let estimation = profile.cost_estimation();
        assert_eq!(
            profile_root_cost(&profile, "[base]"),
            estimation.cost["base"]
        );
        // The steps spend each `memory` cell except the ones of the ROM and RAM init.
        let rom = ZiskTranspiler::new(&basic_elf()).run().unwrap();
        assert_eq!(
            profile_root_cost(&profile, "[init]"),
            rom.get_rom_init_64bit_words() as u64 * ROM_READ_COST
                + rom.get_ram_init_64bit_words() as u64 * MEM_WRITE_COST
        );
        assert!(profile.peak_stack_bytes < STACK_SIZE);
    }

    #[test]
    fn test_profile_invalid_test_case() {
        let zkvm = with_basic_elf(zkvm());
        for input in [
            Input::new(),
            BasicProgram::<BincodeLegacy>::invalid_test_case().input(),
        ] {
            zkvm.profile(&input).unwrap_err();
        }

        // Should be able to recover
        let test_case = BasicProgram::<BincodeLegacy>::valid_test_case();
        run_zkvm_profile(&*zkvm, &test_case);
    }

    #[test]
    fn test_profile_zkvm_interface() {
        let zkvm = with_zkvm_interface(zkvm());
        run_zkvm_profile_zkvm_interface(&*zkvm);
    }

    #[test]
    fn test_profile_elf_without_function_symbols() {
        let test_case = BasicProgram::<BincodeLegacy>::valid_test_case();
        run_zkvm_profile_without_function_symbols(&mut *zkvm(), basic_elf(), &test_case);
    }

    #[test]
    fn test_prove() {
        let zkvm = with_basic_elf(zkvm());
        let test_case = BasicProgram::<BincodeLegacy>::valid_test_case();
        run_zkvm_prove(&*zkvm, &test_case);
    }

    #[test]
    fn test_prove_invalid_test_case() {
        let zkvm = with_basic_elf(zkvm());
        for input in [
            Input::new(),
            BasicProgram::<BincodeLegacy>::invalid_test_case().input(),
        ] {
            assert!(zkvm.prove(&input).is_err());
        }

        // Should be able to recover
        let test_case = BasicProgram::<BincodeLegacy>::valid_test_case();
        run_zkvm_prove(&*zkvm, &test_case);
    }

    #[test]
    #[ignore = "Requires ZisK cluster running"]
    fn test_cluster_prove() {
        let elf = basic_elf();
        let zkvm = ZiskProver::new(
            elf,
            ProverResource::Cluster(RemoteProverConfig {
                endpoint: "http://127.0.0.1:7000".to_string(),
                ..Default::default()
            }),
        )
        .unwrap();

        let test_case = BasicProgram::<BincodeLegacy>::valid_test_case();
        run_zkvm_prove(&zkvm, &test_case);
    }

    #[test]
    fn test_execute_zkvm_interface() {
        let zkvm = with_zkvm_interface(zkvm());
        for test_case in zkvm_interface::test_cases() {
            run_zkvm_execute(&*zkvm, &test_case);
        }
    }

    #[test]
    fn test_execute_switchable() {
        run_zkvm_switchable(&mut *zkvm(), basic_elf(), zkvm_interface_elf(), false);
    }

    #[test]
    fn test_prove_switchable() {
        run_zkvm_switchable(&mut *zkvm(), basic_elf(), zkvm_interface_elf(), true);
    }
}
