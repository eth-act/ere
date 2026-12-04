/* Profile hooks of the generated code that call the ere host. The header
 * redefines names of the stock generated code, so that the hooks need no change
 * of the code generator. */

#ifndef ERE_PROFILE_H
#define ERE_PROFILE_H

#include <stdint.h>

struct MeteringState;

extern __attribute__((preserve_most)) void ere_profile(
    struct MeteringState* metering, void* trace_heights, uint32_t event,
    uint64_t pc, uint64_t value);

/* Value of `ere_previous_block` when the next entry reports no edge. */
#define ERE_NO_BLOCK UINT64_MAX

/* Tag of each block by PC slot from the text start. Bit 0 tells that the edge
 * out of the block always reports, and the other bits hold the index of the
 * function of the block. */
extern __attribute__((visibility("hidden"), tls_model("initial-exec")))
thread_local const uint32_t* ere_block_tags;
/* Start PC of the block that runs. */
extern __attribute__((visibility("hidden"), tls_model("initial-exec")))
thread_local uint64_t ere_previous_block;
/* Whether the block that runs entered at its page cache setup. */
extern __attribute__((visibility("hidden"), tls_model("initial-exec")))
thread_local bool ere_setup_entered;

#ifndef ERE_PROFILE_EXTENSION_SOURCE

/* The hooks below expand in every function of a generated file. The
 * functions other than the blocks have no trace heights, so they see these
 * null heights in a branch that does not run. */
#pragma clang diagnostic ignored "-Wshadow-all"
#pragma clang diagnostic ignored "-Wdisabled-macro-expansion"
[[maybe_unused]] static TraceHeights* const trace_heights = nullptr;

/* The PC of a block function, from its name `block_0x%08x`. */
static __attribute__((always_inline)) inline uint64_t ere_block_pc(
    const char* name) {
  uint64_t pc = 0;
  for (int index = 8; index < 16; index++) {
    char digit = name[index];
    pc = pc << 4 | (uint64_t)(digit <= '9' ? digit - '0' : digit - 'a' + 10);
  }
  return pc;
}

/* Reports the edge into the block at `pc` when it leaves a jump or a function.
 * A block that traces memory pages enters at its page cache setup and again
 * at its counter check. */
static __attribute__((always_inline)) inline void ere_enter(
    MeteringState* metering, TraceHeights* heights, uint64_t pc, bool setup) {
  if (!setup && ere_setup_entered) {
    ere_setup_entered = false;
    return;
  }
  ere_setup_entered = setup;
  uint64_t previous = ere_previous_block;
  ere_previous_block = pc;
  if (previous == ERE_NO_BLOCK) {
    return;
  }
  uint32_t previous_tag = ere_block_tags[(previous - RV_TEXT_START) >> 2];
  uint32_t tag = ere_block_tags[(pc - RV_TEXT_START) >> 2];
  if ((previous_tag & 1u) != 0 || previous_tag >> 1 != tag >> 1) {
    ere_profile(metering, heights, 5, previous, pc);
  }
}

#define RV_PROFILE_SP(pc, value) \
  ere_profile(&state->mode_state, nullptr, 1, pc, value)

/* The host drains the page buffer, so a block that traces memory pages enters
 * before it loads its page cache. */
static __attribute__((always_inline)) inline TraceMemory
ere_trace_memory_setup(MeteringState* restrict metering) {
  return trace_memory_setup(metering);
}
#define trace_memory_setup(metering)                                       \
  (ere_enter((metering), trace_heights, ere_block_pc(__func__), true),     \
   ere_trace_memory_setup(metering))

/* The counter check is the first condition of every block. */
#define unlikely(condition)                                                  \
  ((__builtin_strncmp(#condition, "check_counter <", 15) == 0                \
        ? ere_enter(&state->mode_state, trace_heights,                       \
                    ere_block_pc(__func__), false)                           \
        : (void)0),                                                          \
   __builtin_expect(!!(condition), 0) != 0)

/* The check of `metered_checkpoint` in `openvm_block.h`. The block enters
 * again after it. */
#define on_check(metering)                                           \
  on_check((ere_profile((metering), nullptr, 3, 0, 0), (metering))); \
  ere_profile((metering), nullptr, 4, 0, 0);                         \
  ere_previous_block = ERE_NO_BLOCK

#define rv_set_status_at(state_pointer, pc, status, exit_code)       \
  ((status) == OPENVM_EXEC_TERMINATED                                \
       ? ere_profile(&(state_pointer)->mode_state, nullptr, 2, 0, 0) \
       : (void)0,                                                    \
   ere_previous_block = ERE_NO_BLOCK,                                \
   rv_set_status_at(state_pointer, pc, status, exit_code))

#endif /* ERE_PROFILE_EXTENSION_SOURCE */

#endif /* ERE_PROFILE_H */
