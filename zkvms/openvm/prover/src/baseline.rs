use std::borrow::BorrowMut;

use openvm_circuit::{
    arch::instructions::{
        LocalOpcode, SystemOpcode, VM_DIGEST_WIDTH,
        exe::VmExe,
        instruction::Instruction,
        program::{Program, pc_to_idx},
    },
    system::program::{
        ProgramExecutionCols,
        trace::{compute_exe_commit_from_mem_config, instruction_operand_to_field},
    },
};
use openvm_sdk::{F, SC, keygen::AppProvingKey};
use openvm_sdk_config::SdkVmConfig;
use openvm_stark_sdk::openvm_stark_backend::{
    StarkEngine,
    p3_field::PrimeField32,
    p3_matrix::dense::RowMajorMatrix,
    p3_maybe_rayon::prelude::*,
    prover::{ColMajorMatrix, DeviceDataTransporter, TraceCommitter},
};

/// Returns the commit of `app_exe`, as `VirtualMachine::commit_program_on_device` and
/// `AppProver::app_exe_commit` do without the proving key.
pub(crate) fn app_exe_commit<E: StarkEngine<SC = SC>>(
    engine: &E,
    app_pk: &AppProvingKey<SdkVmConfig>,
    app_exe: &VmExe,
) -> [F; VM_DIGEST_WIDTH] {
    let trace = ColMajorMatrix::from_row_major(&generate_cached_trace(&app_exe.program));
    let trace = engine.device().transport_matrix_to_device(&trace);
    let (program_commit, _) = engine
        .device()
        .commit(&[&trace])
        .expect("the program trace commits");
    compute_exe_commit_from_mem_config(
        &program_commit,
        app_exe,
        &app_pk.app_vm_pk.vm_config.as_ref().memory_config,
    )
}

// Copied from https://github.com/openvm-org/openvm/blob/v2.x.0-preview.2/crates/vm/src/system/program/trace.rs,
// with `collect::<Vec<_>>` for `collect_vec` and the value of `EXIT_CODE_FAIL`.

fn generate_cached_trace<F: PrimeField32>(program: &Program) -> RowMajorMatrix<F> {
    let width = ProgramExecutionCols::<F>::width();
    // The pc_idx column contains PC indices (see [pc_to_idx]): byte PCs span 32 bits and do not fit
    // in a field element.
    let mut instructions = program
        .enumerate_by_pc()
        .into_iter()
        .map(|(pc, instruction, _)| (pc_to_idx(pc), instruction))
        .collect::<Vec<_>>();

    let padding = padding_instruction();
    while !instructions.len().is_power_of_two() {
        instructions.push((
            pc_to_idx(program.pc_base) + instructions.len() as u32,
            padding.clone(),
        ));
    }

    let mut rows = F::zero_vec(instructions.len() * width);
    rows.par_chunks_mut(width)
        .zip(instructions)
        .for_each(|(row, (pc_idx, instruction))| {
            let row: &mut ProgramExecutionCols<F> = row.borrow_mut();
            *row = ProgramExecutionCols {
                pc_idx: F::from_u32(pc_idx),
                opcode: F::from_usize(instruction.opcode.as_usize()),
                a: instruction_operand_to_field(instruction.a),
                b: instruction_operand_to_field(instruction.b),
                c: instruction_operand_to_field(instruction.c),
                d: instruction_operand_to_field(instruction.d),
                e: instruction_operand_to_field(instruction.e),
                f: instruction_operand_to_field(instruction.f),
                g: instruction_operand_to_field(instruction.g),
            };
        });

    RowMajorMatrix::new(rows, width)
}

fn padding_instruction() -> Instruction {
    Instruction::from_usize(SystemOpcode::TERMINATE.global_opcode(), [0, 0, 1])
}

#[cfg(test)]
mod tests {
    use ere_verifier_openvm::OpenVMProgramVk;
    use openvm_stark_sdk::{
        config::baby_bear_poseidon2::BabyBearPoseidon2CpuEngine, openvm_stark_backend::StarkEngine,
    };

    use crate::{
        baseline::app_exe_commit,
        prover::{cpu_sdk, tests::basic_elf, transpile},
    };

    #[test]
    fn test_baseline_matches_sdk() {
        let app_exe = transpile(&basic_elf()).unwrap();
        let sdk = cpu_sdk(None, None).unwrap();
        let engine = <BabyBearPoseidon2CpuEngine>::new(sdk.app_pk().app_vm_pk.get_params());
        let program_vk = OpenVMProgramVk::new(app_exe_commit(&engine, sdk.app_pk(), &app_exe));
        let baseline = program_vk.baseline();
        let expected = sdk.prover(app_exe).unwrap().generate_baseline();
        assert_eq!(format!("{baseline:?}"), format!("{expected:?}"));
    }
}
