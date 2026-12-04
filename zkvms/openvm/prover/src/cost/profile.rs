use std::{
    any::Any,
    cell::Cell,
    collections::{HashMap, HashSet},
    iter,
    ops::Range,
    panic::{self, AssertUnwindSafe},
    ptr::NonNull,
    slice,
    sync::Arc,
};

use ere_prover_core::{CallTree, CostProfile, PeakMemory, RasAction, StackPointerWrite, SymbolMap};
use openvm_circuit::arch::{
    ExecutorInventory, ExecutorInventoryError, VmExecutionConfig,
    execution_mode::{MeteredCtx, Segment, metered::memory_ctx::PageTouch},
    instructions::{
        LocalOpcode,
        exe::{SparseMemoryImage, VmExe},
        instruction::{Instruction, InstructionOperand},
        metering::PAGE_MASK_LEAF_BITS,
        riscv::REGISTER_NUM_LIMBS,
    },
    interpreter::get_pc_index,
    rvr::metered::{MeteringState, metered_memory_buffer_flush},
};
use openvm_riscv_transpiler::{AuipcOpcode, JalLuiOpcode, JalrOpcode, LoadStoreOpcode};
use openvm_sdk::F;
use openvm_sdk_config::SdkVmConfig;
use openvm_transpiler::openvm_platform::memory::MEM_SIZE;
use rvr_openvm_ir::{
    CfgEffect, CfgTerm, ExtEmitCtx, ExtInstr, FixedTraceRows, InstrAt, LiftedInstr, Variable,
};
use rvr_openvm_lift::{
    ExtensionError, MAIN_MEMORY_PAGE_BYTES, RvrExtension, RvrExtensions, RvrRuntimeExtension,
};
use tracing::{Dispatch, dispatcher, subscriber::NoSubscriber};

use crate::cost::{add_cost, rows_cost, run_cost};

/// Events of the hooks in `ere_profile.h`.
const JUMP: u32 = 0;
const STACK_POINTER: u32 = 1;
const EXIT: u32 = 2;
const CHECK_START: u32 = 3;
const CHECK_END: u32 = 4;
/// Entry of a block from the block that ran before it.
const ENTER: u32 = 5;

/// Root frame of the rows that every segment starts with.
const SEGMENT_BASE_FRAME: &str = "[segment base]";

thread_local! {
    /// Profiler of the run on this thread.
    static PROFILER: Cell<Option<NonNull<Profiler>>> = const { Cell::new(None) };
}

/// Return-address stack action of the instruction at each PC index, and how the instruction
/// writes `x2`.
fn decode(app_exe: &VmExe) -> (Vec<Option<RasAction>>, Vec<StackPointerWrite>) {
    let (jal, jalr) = (
        JalLuiOpcode::JAL.global_opcode(),
        JalrOpcode::JALR.global_opcode(),
    );
    let loads = [
        LoadStoreOpcode::LOADD,
        LoadStoreOpcode::LOADWU,
        LoadStoreOpcode::LOADHU,
        LoadStoreOpcode::LOADBU,
        LoadStoreOpcode::LOADW,
        LoadStoreOpcode::LOADH,
        LoadStoreOpcode::LOADB,
    ]
    .map(|opcode| opcode.global_opcode());
    let upper_immediates = [
        JalLuiOpcode::LUI.global_opcode(),
        AuipcOpcode::AUIPC.global_opcode(),
    ];
    let program = &app_exe.program;
    let register =
        |operand: InstructionOperand| (operand.as_u32() / REGISTER_NUM_LIMBS as u32) as u8;
    iter::repeat_n(&None, get_pc_index(program.pc_base))
        .chain(&program.instructions_and_debug_infos)
        .map(|instruction| {
            let Some((instruction, _)) = instruction.as_ref() else {
                return (None, StackPointerWrite::Other);
            };
            let rd = register(instruction.a);
            let action = if instruction.opcode == jal {
                RasAction::from_jump(rd, rd)
            } else if instruction.opcode == jalr {
                RasAction::from_jump(rd, register(instruction.b))
            } else {
                None
            };
            let write = if rd != 2 {
                StackPointerWrite::Other
            } else if loads.contains(&instruction.opcode) {
                StackPointerWrite::Load
            } else if upper_immediates.contains(&instruction.opcode) {
                StackPointerWrite::UpperImmediate
            } else {
                StackPointerWrite::Other
            };
            (action, write)
        })
        .unzip()
}

/// `SdkVmConfig` whose `rvr` libraries report the profile hooks to the [`Profiler`] of the thread.
pub(crate) struct ProfileConfig(pub(crate) SdkVmConfig);

impl VmExecutionConfig<F> for ProfileConfig {
    type Executor = <SdkVmConfig as VmExecutionConfig<F>>::Executor;

    fn create_executors(
        &self,
    ) -> Result<ExecutorInventory<Self::Executor>, ExecutorInventoryError> {
        VmExecutionConfig::<F>::create_executors(&self.0)
    }

    fn create_rvr_extensions(&self, air_idx: Option<&[usize]>) -> RvrExtensions {
        // Only the deferral extension flushes the main memory page buffer outside a hook, and the
        // profiler reads the buffer only in a hook.
        assert!(
            self.0.deferral.is_none(),
            "the profile supports no deferral extension"
        );
        let stock = || VmExecutionConfig::<F>::create_rvr_extensions(&self.0, air_idx);
        let mut extensions = RvrExtensions::new();
        extensions.register_lifter(ProfileLifters(stock()));
        for hook in stock().into_runtime_hooks() {
            extensions.register_runtime_hook(RuntimeHook(hook));
        }
        extensions.register_runtime_hook(ProfileHooks);
        extensions
    }
}

/// The lifters of the stock extensions, which add a stack pointer hook after each instruction
/// that writes `x2`, and the profile header after the headers of the stock extensions.
struct ProfileLifters(RvrExtensions);

impl RvrExtension for ProfileLifters {
    fn try_lift(&self, instruction: &Instruction, pc: u64) -> Option<LiftedInstr> {
        let lifted = self
            .0
            .lifters()
            .try_lift(instruction, pc)
            .expect("one stock extension lifts each opcode")?;
        Some(match lifted {
            LiftedInstr::Body(InstrAt {
                pc,
                instr,
                source_loc,
            }) if writes_stack_pointer(instr.as_ref()) => LiftedInstr::Body(InstrAt {
                pc,
                instr: Box::new(StackPointerHook { pc, instr }),
                source_loc,
            }),
            lifted => lifted,
        })
    }

    fn c_headers(&self) -> Vec<(&'static str, &'static str)> {
        let mut headers = self.0.lifters().c_headers();
        headers.push(("ere_profile.h", include_str!("../../c/ere_profile.h")));
        headers
    }

    fn c_sources(&self) -> Vec<(&'static str, &'static str)> {
        let mut sources = self.0.lifters().c_sources();
        sources.push(("ere_profile.c", include_str!("../../c/ere_profile.c")));
        sources
    }

    fn staticlib_files(&self) -> Vec<(&'static str, &'static [u8])> {
        self.0.lifters().staticlib_files()
    }

    fn requires_cxx_linker(&self) -> bool {
        self.0.lifters().requires_cxx_linker()
    }

    fn uses_memory_wrappers(&self) -> bool {
        self.0.lifters().uses_memory_wrappers()
    }

    fn max_main_memory_pages_per_instruction(&self) -> usize {
        self.0.lifters().max_main_memory_pages_per_instruction()
    }

    fn uses_deferral_address_space(&self) -> bool {
        self.0.lifters().uses_deferral_address_space()
    }

    fn extra_cfg_targets(
        &self,
        init_memory: &SparseMemoryImage,
        valid_pcs: &HashSet<u64>,
    ) -> Vec<u64> {
        self.0.lifters().extra_cfg_targets(init_memory, valid_pcs)
    }

    fn vendored_c_sources(&self) -> Vec<(&'static str, &'static str)> {
        self.0.lifters().vendored_c_sources()
    }

    fn extra_c_include_files(&self) -> Vec<(&'static str, &'static str)> {
        self.0.lifters().extra_c_include_files()
    }

    /// The hooks of `ere_profile.h` apply only to the generated code, not to extension sources.
    fn extra_cflags(&self) -> Vec<String> {
        let mut flags = self.0.lifters().extra_cflags();
        flags.push("-DERE_PROFILE_EXTENSION_SOURCE".to_owned());
        flags
    }
}

/// Whether `instruction` writes `x2`.
fn writes_stack_pointer(instruction: &dyn ExtInstr) -> bool {
    match instruction.cfg_effect() {
        CfgEffect::WriteUnknown { dst }
        | CfgEffect::WriteConst { dst, .. }
        | CfgEffect::WriteOp { dst, .. } => dst == Variable::new(2),
        CfgEffect::None | CfgEffect::ClobberAll => false,
    }
}

/// An instruction that writes `x2`, followed by the stack pointer hook.
#[derive(Clone, Debug)]
struct StackPointerHook {
    pc: u64,
    instr: Box<dyn ExtInstr>,
}

impl ExtInstr for StackPointerHook {
    fn emit_c(&self, ctx: &mut dyn ExtEmitCtx) {
        self.instr.emit_c(ctx);
        let stack_pointer = ctx.peek_var(Variable::new(2));
        ctx.write_line(&format!(
            "RV_PROFILE_SP({:#x}ull, {stack_pointer});",
            self.pc
        ));
    }

    fn opname(&self) -> &str {
        self.instr.opname()
    }

    fn cfg_effect(&self) -> CfgEffect {
        self.instr.cfg_effect()
    }

    fn cfg_term(&self, pc: u64, fall_pc: u64) -> Option<CfgTerm> {
        self.instr.cfg_term(pc, fall_pc)
    }

    fn accesses_memory(&self) -> bool {
        self.instr.accesses_memory()
    }

    fn fixed_trace_rows(&self) -> Vec<FixedTraceRows> {
        self.instr.fixed_trace_rows()
    }

    fn supports_preflight(&self) -> bool {
        self.instr.supports_preflight()
    }

    fn clone_box(&self) -> Box<dyn ExtInstr> {
        Box::new(self.clone())
    }
}

/// A runtime hook of a stock extension.
struct RuntimeHook(Box<dyn RvrRuntimeExtension>);

impl RvrRuntimeExtension for RuntimeHook {
    unsafe fn register_host_callbacks(
        &self,
        lib: &libloading::Library,
    ) -> Result<(), ExtensionError> {
        unsafe { self.0.register_host_callbacks(lib) }
    }
}

/// Defines the profile hooks of the generated code, so that they call [`on_event`].
struct ProfileHooks;

impl RvrRuntimeExtension for ProfileHooks {
    unsafe fn register_host_callbacks(
        &self,
        lib: &libloading::Library,
    ) -> Result<(), ExtensionError> {
        type Register = unsafe extern "C" fn(
            unsafe extern "C" fn(*mut MeteringState, *mut u32, u32, u64, u64),
            *const u32,
        );
        let register = unsafe { lib.get::<Register>(b"register_ere_profile") }
            .map_err(|err| ExtensionError::HostCallbackRegistration(err.to_string()))?;
        // SAFETY: `Profiler::run` sets the profiler of the thread for the whole run.
        let tags = unsafe { PROFILER.get().unwrap().as_ref() }
            .blocks
            .tags
            .as_ptr();
        unsafe { register(on_event, tags) };
        Ok(())
    }
}

/// Receives the profile hooks of `ere_profile.h` for the [`Profiler`] of the thread.
unsafe extern "C" fn on_event(
    metering: *mut MeteringState,
    _trace_heights: *mut u32,
    event: u32,
    pc: u64,
    value: u64,
) {
    // SAFETY: `Profiler::run` sets the profiler of the thread for the whole run.
    let profiler = unsafe { PROFILER.get().unwrap().as_mut() };
    // A panic must not unwind into the generated code, so it resumes after the run.
    if profiler.panic.is_none() {
        let result = panic::catch_unwind(AssertUnwindSafe(|| unsafe {
            profiler.on_event(metering, event, pc, value)
        }));
        profiler.panic = result.err();
    }
}

/// Blocks of a profile library.
pub(crate) struct Blocks {
    /// Terminator PC of each block, by start PC, and whether the terminator is a `jal` or `jalr`.
    pub(crate) terminators: HashMap<u64, (u64, bool)>,
    /// Tag of each block by PC slot from the text start, as `ere_profile.h` reads it.
    pub(crate) tags: Vec<u32>,
}

/// Splits the rows of a metered `rvr` run over the guest call frames, and measures its memory use.
pub(crate) struct Profiler {
    /// Return-address stack action of the instruction at each PC index.
    ras_actions: Vec<Option<RasAction>>,
    /// How the instruction at each PC index writes `x2`.
    stack_pointer_writes: Vec<StackPointerWrite>,
    /// Width of each AIR per component, 0 for an AIR of another component.
    widths: [Vec<u32>; 3],
    /// Cost of the closed segments.
    closed_cost: [u64; 3],
    /// Number of the closed segments.
    closed_segments: usize,
    /// PC of the last write to `x2`.
    stack_pointer_pc: u64,
    /// Value of the last write to `x2`.
    stack_pointer: u64,
    call_tree: CallTree,
    memory: PeakMemory,
    /// Touched leaves of each main memory page.
    leaves: Vec<u64>,
    panic: Option<Box<dyn Any + Send>>,
    /// Dispatcher with no subscriber, which a hook makes the default while it applies the rows.
    no_subscriber: Dispatch,
    /// The blocks of the profile library.
    blocks: Arc<Blocks>,
    /// Start of each function and of each gap between functions, in address order.
    function_starts: Vec<u64>,
}

impl Profiler {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        blocks: Arc<Blocks>,
        symbol_map: Arc<SymbolMap>,
        loadable_segments: &[Range<u64>],
        app_exe: &VmExe,
        components: &[&str],
        widths: [Vec<u32>; 3],
        ctx: &MeteredCtx,
    ) -> Self {
        let (ras_actions, stack_pointer_writes) = decode(app_exe);
        let function_starts = symbol_map.starts().collect();
        let mut profiler = Self {
            blocks,
            function_starts,
            ras_actions,
            stack_pointer_writes,
            widths,
            closed_cost: [0; 3],
            closed_segments: 0,
            stack_pointer_pc: u64::MAX,
            stack_pointer: 0,
            call_tree: CallTree::new(symbol_map, u64::from(app_exe.pc_start), components),
            memory: PeakMemory::new(0..MEM_SIZE as u64, loadable_segments),
            leaves: vec![0; MEM_SIZE / MAIN_MEMORY_PAGE_BYTES],
            panic: None,
            no_subscriber: Dispatch::new(NoSubscriber::default()),
        };
        // The rows that the first segment starts with.
        let running = profiler.running_cost(ctx);
        profiler.call_tree.charge_root(SEGMENT_BASE_FRAME, &running);
        profiler
    }

    /// Calls `run`, which runs a profile library on this thread, with the hooks going to `self`.
    pub(crate) fn run<T>(&mut self, run: impl FnOnce() -> T) -> T {
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                PROFILER.set(None);
            }
        }
        PROFILER.set(Some(NonNull::from(&mut *self)));
        let result = {
            let _reset = Reset;
            run()
        };
        if let Some(payload) = self.panic.take() {
            panic::resume_unwind(payload);
        }
        result
    }

    /// The profile of a run that ended with `segments`.
    pub(crate) fn into_profile(mut self, segments: &[Segment]) -> CostProfile {
        self.call_tree.charge(&run_cost(&self.widths, segments));
        self.keep_stack_pointer();
        self.call_tree.into_profile("cells", &self.memory)
    }

    unsafe fn on_event(&mut self, metering: *mut MeteringState, event: u32, pc: u64, value: u64) {
        if event == ENTER {
            let (jump_pc, jump) = self.blocks.terminators[&pc];
            let function = |pc: u64| self.function_starts.partition_point(|start| *start <= pc);
            // As the code generator of the hooks did, only a `jal`, a `jalr` or an edge into
            // another function reports.
            if !jump && function(jump_pc) == function(value) {
                return;
            }
            return unsafe { self.on_event(metering, JUMP, jump_pc, value) };
        }
        // The stack pointer hook runs before the block flushes its page locals, so it must not
        // touch the metering state.
        if event == STACK_POINTER {
            // An instruction between the last write and this one keeps the last value.
            if self.stack_pointer_pc.wrapping_add(4) != pc {
                self.keep_stack_pointer();
            }
            let write = self.stack_pointer_writes[get_pc_index(pc as u32)];
            self.memory.stack_pointer(value, write);
            (self.stack_pointer_pc, self.stack_pointer) = (pc, value);
            return;
        }
        let action = self.ras_actions[get_pc_index(pc as u32)];
        // Inside the function that runs, only a call or a return can change the frame.
        if event == JUMP
            && action.is_none()
            && self.call_tree.contains(pc)
            && self.call_tree.contains(value)
        {
            return;
        }
        // SAFETY: a hook runs between instructions, where nothing borrows the metering state.
        let (buffered, segmentation) = unsafe {
            let touches = slice::from_raw_parts(
                (*metering).mem_page_buf,
                (*metering).mem_page_buf_len as usize,
            );
            // The buffer of a check is empty.
            if event != CHECK_END {
                self.read_touches(touches);
            }
            metered_memory_buffer_flush(metering);
            (!touches.is_empty(), &mut *(*metering).seg_state)
        };
        // As a check does, the memory rows of the main memory accesses so far enter the heights.
        // With empty buffers, `on_termination` only applies the pending memory rows and closes a
        // final segment, which the hook removes again. Rows are pending only after a flush of
        // touches.
        // https://github.com/openvm-org/openvm/blob/v2.x.0-preview.2/crates/vm/src/arch/rvr/metered.rs#L450-L468
        if buffered {
            let segmentation_ctx = &segmentation.ctx.segmentation_ctx;
            let (segments, instret, instrets_until_check) = (
                segmentation_ctx.segments.len(),
                segmentation_ctx.instret,
                segmentation_ctx.instrets_until_check,
            );
            let replay_values = unsafe { (*metering).num_preflight_replay_values };
            // The final segment logs one line, which the hook keeps from the subscriber.
            dispatcher::with_default(&self.no_subscriber, || {
                segmentation.on_termination(0, 0, 0, 0, replay_values);
            });
            let segmentation_ctx = &mut segmentation.ctx.segmentation_ctx;
            segmentation_ctx.segments.pop();
            assert_eq!(segmentation_ctx.segments.len(), segments);
            segmentation_ctx.instret = instret;
            segmentation_ctx.instrets_until_check = instrets_until_check;
        }
        let ctx = &mut segmentation.ctx;
        let cut = ctx.segmentation_ctx.segments.len() > self.closed_segments;
        let running = self.running_cost(ctx);
        match event {
            JUMP => {
                self.call_tree.charge(&running);
                // The return address of a `jal` or `jalr` is the address after it.
                self.call_tree
                    .transfer(action, value, pc + 4, self.stack_pointer);
            }
            CHECK_END => {
                if cut {
                    self.call_tree.charge_root(SEGMENT_BASE_FRAME, &running);
                }
            }
            EXIT | CHECK_START => self.call_tree.charge(&running),
            _ => unreachable!("`ere_profile.h` sends no event {event}"),
        }
    }

    /// Cost per component of the rows so far.
    fn running_cost(&mut self, ctx: &MeteredCtx) -> [u64; 3] {
        let segments = &ctx.segmentation_ctx.segments;
        let closed = run_cost(&self.widths, &segments[self.closed_segments..]);
        self.closed_cost = add_cost(self.closed_cost, closed);
        self.closed_segments = segments.len();
        add_cost(
            self.closed_cost,
            rows_cost(&self.widths, &ctx.trace_heights),
        )
    }

    /// Records the new leaves of the main memory `touches` that the generated code buffered since
    /// the last hook, which the frame that runs touched.
    fn read_touches(&mut self, touches: &[PageTouch]) {
        let leaf_bytes = (MAIN_MEMORY_PAGE_BYTES >> PAGE_MASK_LEAF_BITS) as u64;
        let frame = self.call_tree.frame();
        for touch in touches {
            let page_leaves = &mut self.leaves[touch.page_id as usize];
            let mut mask = touch.leaf_mask & !*page_leaves;
            *page_leaves |= touch.leaf_mask;
            // One access per run of new leaves.
            while mask != 0 {
                let start = mask.trailing_zeros();
                let leaves = (mask >> start).trailing_ones();
                let address = u64::from(touch.page_id) * MAIN_MEMORY_PAGE_BYTES as u64
                    + u64::from(start) * leaf_bytes;
                self.memory
                    .access(address, u64::from(leaves) * leaf_bytes, frame);
                mask &= mask.wrapping_add(1 << start);
            }
        }
    }

    /// Records that a step kept the last value of `x2`.
    fn keep_stack_pointer(&mut self) {
        self.memory
            .stack_pointer(self.stack_pointer, StackPointerWrite::Other);
    }
}

#[cfg(test)]
mod tests {
    use ere_prover_core::StackPointerWrite;

    use crate::{
        cost::profile::decode,
        prover::{tests::basic_elf, transpile},
    };

    #[test]
    fn stack_pointer_write_finds_the_upper_immediate_of_the_entry_code() {
        // `li sp, STACK_TOP` of the openvm entry code expands to `lui sp` and `addi`.
        // https://github.com/openvm-org/openvm/blob/v2.x.0-preview.2/crates/toolchain/openvm/src/lib.rs#L128
        let (_, stack_pointer_writes) = decode(&transpile(&basic_elf()).unwrap());
        assert!(stack_pointer_writes.contains(&StackPointerWrite::UpperImmediate));
    }
}
