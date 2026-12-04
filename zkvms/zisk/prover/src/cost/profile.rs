use ere_prover_core::{Frame, PeakMemory, StackPointerWrite};
use zisk_core::{
    InstContext, SRC_IND, SRC_MEM, STORE_IND, STORE_MEM, STORE_REG, ZiskInst, ZiskOperationType,
    zisk_ops::{OpStats, ZiskOp},
};
use zisk_sm_arith::ArithFrops;
use zisk_sm_binary::{BinaryBasicFrops, BinaryExtensionFrops};
use ziskemu::{BINARY_ADD_HI_COST, MAIN_COST, StatsCosts};

use crate::cost::COMPONENTS;

// Copies of private constants of the emulator statistics.
// https://github.com/0xPolygonHermez/zisk/blob/v1.4.0-alpha/emulator/src/stats/stats.rs#L120-L126
const HI32_MASK: u64 = 0xFFFF_FFFF_0000_0000;
const CHEAP_ADD_HI0: usize = 0;
const CHEAP_ADD_HIF: usize = 1;
const CHEAP_VARIANT_COUNT: usize = 2;
const CHEAP_VARIANTS: [(u8, &str, u64); CHEAP_VARIANT_COUNT] = [
    (ZiskOp::ADD, "add_hi0", BINARY_ADD_HI_COST),
    (ZiskOp::ADD, "add_hif", BINARY_ADD_HI_COST),
];

/// Cost that the steps have spent, in the order of `COMPONENTS`. It is the report cost without
/// `BASE_COST` and the ROM and RAM init.
/// https://github.com/0xPolygonHermez/zisk/blob/v1.4.0-alpha/emulator/src/stats/stats.rs#L2847-L2855
pub(crate) fn running_cost(costs: &StatsCosts) -> [u64; COMPONENTS.len()] {
    [
        0,
        costs.precompiled_ops_cost(),
        costs.mops.get_cost(),
        costs.base_ops_cost(),
        costs.steps * MAIN_COST,
    ]
}

/// How the step of `instruction` writes `x2`.
#[inline]
pub(crate) fn stack_pointer_write(instruction: &ZiskInst) -> StackPointerWrite {
    if instruction.store != STORE_REG || instruction.store_offset != 2 {
        StackPointerWrite::Other
    } else if matches!(instruction.b_src, SRC_MEM | SRC_IND) {
        StackPointerWrite::Load
    } else if matches!(instruction.riscv_inst.as_deref(), Some("lui" | "auipc")) {
        StackPointerWrite::UpperImmediate
    } else {
        StackPointerWrite::Other
    }
}

/// Records the memory that the step of `instruction` at `pc` in `frame` accessed, and adds the
/// cost of the step to `costs`. `context` is as the step left it, and holds the operands that the
/// accesses used.
///
/// The emulator keeps its running cost private, so `costs` counts the step again with the same
/// rules. The address and width rules are copies of `source_a`, `source_b` and `store_c` of
/// ziskemu, and the cost rules are copies of `Stats::on_op`.
/// https://github.com/0xPolygonHermez/zisk/blob/v1.4.0-alpha/emulator/src/emu.rs#L184-L201
/// https://github.com/0xPolygonHermez/zisk/blob/v1.4.0-alpha/emulator/src/emu.rs#L506-L537
/// https://github.com/0xPolygonHermez/zisk/blob/v1.4.0-alpha/emulator/src/emu.rs#L1074-L1138
/// https://github.com/0xPolygonHermez/zisk/blob/v1.4.0-alpha/emulator/src/emu.rs#L2262-L2275
/// https://github.com/0xPolygonHermez/zisk/blob/v1.4.0-alpha/emulator/src/stats/stats.rs#L1185
/// https://github.com/0xPolygonHermez/zisk/blob/v1.4.0-alpha/emulator/src/stats/stats.rs#L1239-L1289
#[inline]
pub(crate) fn record_step(
    memory: &mut PeakMemory,
    frame: Frame,
    costs: &mut StatsCosts,
    instruction: &ZiskInst,
    context: &InstContext,
    pc: u64,
) {
    let mut accesses = Accesses {
        memory,
        frame,
        costs,
        variable_cost: 0,
    };
    if instruction.a_src == SRC_MEM {
        let mut address = instruction.a_offset_imm0;
        if instruction.a_use_sp_imm1 != 0 {
            address += context.sp;
        }
        accesses.read(address, 8);
    }
    match instruction.b_src {
        SRC_MEM => {
            let mut addr = instruction.b_offset_imm0;
            if instruction.b_use_sp_imm1 != 0 {
                addr += context.sp;
            }
            accesses.read(addr, 8);
        }
        SRC_IND => {
            let mut addr = (context.a as i64 + instruction.b_offset_imm0 as i64) as u64;
            if instruction.b_use_sp_imm1 != 0 {
                addr += context.sp;
            }
            accesses.read(addr, instruction.ind_width);
        }
        _ => {}
    }
    let value = if instruction.store_pc {
        (pc as i64 + instruction.jmp_offset2) as u64
    } else {
        context.c
    };
    match instruction.store {
        STORE_MEM => {
            let mut addr: i64 = instruction.store_offset;
            if instruction.store_use_sp {
                addr += context.sp as i64;
            }
            accesses.write(addr as u64, 8, value);
        }
        STORE_IND => {
            let mut addr = instruction.store_offset;
            if instruction.store_use_sp {
                addr += context.sp as i64;
            }
            addr += context.a as i64;
            accesses.write(addr as u64, instruction.ind_width, value);
        }
        _ => {}
    }
    // Records the parameter reads of `opc_fcall_param`, whose stats hook is `ops_none`, so they
    // cost nothing.
    // https://github.com/0xPolygonHermez/zisk/blob/v1.4.0-alpha/core/src/zisk_ops.rs#L2273-L2298
    if instruction.op == ZiskOp::FCALL_PARAM && context.a > 1 {
        accesses
            .memory
            .access(context.b, 8 * context.a, accesses.frame);
    }
    if instruction.input_size > 0 {
        record_precompile_accesses(&mut accesses, instruction, context);
    }

    let Accesses {
        costs,
        variable_cost,
        ..
    } = accesses;
    costs.steps += 1;
    if is_frops(instruction, context.a, context.b) {
        costs.add_fixed_frops_cost_op(instruction.op);
    } else if variable_cost == 0 {
        if let Some(variant) = cheap_variant(instruction.op, context.a, context.b, context.c) {
            costs.add_cost_op(instruction.op, CHEAP_VARIANTS[variant].2);
        } else {
            costs.add_fixed_cost_op(instruction.op);
        }
    } else {
        costs.add_variable_cost_op(instruction.op, variable_cost);
    }
}

/// Records the accesses and the variable cost that the stats hook of a precompile reports.
///
/// It stays out of line so that [`record_step`] inlines into the step.
#[inline(never)]
fn record_precompile_accesses(
    accesses: &mut Accesses<'_>,
    instruction: &ZiskInst,
    context: &InstContext,
) {
    let op = ZiskOp::try_from_code(instruction.op).expect("the ROM holds only ZisK opcodes");
    op.call_stats(context, accesses);
}

/// Copy of `Stats::is_frops` with the default tables, which are not the legacy ones.
/// https://github.com/0xPolygonHermez/zisk/blob/v1.4.0-alpha/emulator/src/stats/stats.rs#L1524-L1547
fn is_frops(instruction: &ZiskInst, a: u64, b: u64) -> bool {
    match instruction.op_type {
        ZiskOperationType::Arith => ArithFrops::is_frequent_op(instruction.op, a, b),
        ZiskOperationType::Binary => BinaryBasicFrops::is_frequent_op(instruction.op, a, b),
        ZiskOperationType::BinaryE => BinaryExtensionFrops::is_frequent_op(instruction.op, a, b),
        _ => false,
    }
}

/// Copy of `Stats::cheap_variant`.
/// https://github.com/0xPolygonHermez/zisk/blob/v1.4.0-alpha/emulator/src/stats/stats.rs#L3663-L3676
#[inline(always)]
fn cheap_variant(op: u8, a: u64, b: u64, c: u64) -> Option<usize> {
    if op == ZiskOp::ADD && a & HI32_MASK == 0 && c & HI32_MASK == 0 {
        if b & HI32_MASK == 0 {
            return Some(CHEAP_ADD_HI0);
        } else if b & HI32_MASK == HI32_MASK {
            return Some(CHEAP_ADD_HIF);
        }
    }
    None
}

/// Records the memory accesses of a step that `frame` ran, and their cost.
struct Accesses<'a> {
    memory: &'a mut PeakMemory,
    frame: Frame,
    costs: &'a mut StatsCosts,
    variable_cost: u64,
}

impl Accesses<'_> {
    fn read(&mut self, address: u64, width: u64) {
        self.memory.access(address, width, self.frame);
        self.costs.memory_read(address, width);
    }

    fn write(&mut self, address: u64, width: u64, value: u64) {
        self.memory.access(address, width, self.frame);
        self.costs.memory_write(address, width, value);
    }
}

/// The accesses follow `impl OpStats for Stats`.
/// https://github.com/0xPolygonHermez/zisk/blob/v1.4.0-alpha/emulator/src/stats/stats.rs#L3899-L3913
impl OpStats for Accesses<'_> {
    fn mem_align_read(&mut self, addr: u64, count: usize) {
        self.memory.access(addr, 8 * count as u64, self.frame);
        for index in 0..count {
            self.costs.memory_read(addr + 8 * index as u64, 8);
        }
    }

    fn mem_align_write(&mut self, addr: u64, count: usize) {
        self.memory.access(addr, 8 * count as u64, self.frame);
        for index in 0..count {
            self.costs.memory_write(addr + 8 * index as u64, 8, 0);
        }
    }

    fn set_variable_cost(&mut self, cost: u64) {
        self.variable_cost = cost;
    }
}

#[cfg(test)]
mod tests {
    use ere_prover_core::StackPointerWrite;
    use zisk_transpiler_common::ZiskTranspiler;

    use crate::{cost::stack_pointer_write, prover::tests::basic_elf};

    #[test]
    fn stack_pointer_write_finds_the_upper_immediate_of_the_entry_code() {
        // `la sp, _init_stack_top` of the ziskos entry code expands to `auipc sp` and `addi`.
        // https://github.com/0xPolygonHermez/zisk/blob/v1.4.0-alpha/ziskos/entrypoint/src/lib.rs#L374
        let rom = ZiskTranspiler::new(&basic_elf()).run().unwrap();
        assert!(rom.insts.values().any(
            |builder| stack_pointer_write(&builder.i) == StackPointerWrite::UpperImmediate
        ));
    }
}
