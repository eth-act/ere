/* Forwards the profile hooks to the callback that the ere host registers. */

#include <stdatomic.h>

#include "ere_profile.h"

typedef void (*EreProfileFn)(struct MeteringState* metering, void* trace_heights,
                             uint32_t event, uint64_t pc, uint64_t value);

void register_ere_profile(EreProfileFn fn, const uint32_t* block_tags);

/* Every run registers the same callback, so one global serves all threads. */
static _Atomic(EreProfileFn) g_ere_profile_fn;

__attribute__((visibility("hidden"), tls_model("initial-exec")))
thread_local const uint32_t* ere_block_tags;
__attribute__((visibility("hidden"), tls_model("initial-exec")))
thread_local uint64_t ere_previous_block = ERE_NO_BLOCK;
__attribute__((visibility("hidden"), tls_model("initial-exec")))
thread_local bool ere_setup_entered;

/* Each run registers the block tags of its prover on the thread that runs it,
 * because two provers of one ELF can share one cached library. */
void register_ere_profile(EreProfileFn fn, const uint32_t* block_tags) {
  atomic_store_explicit(&g_ere_profile_fn, fn, memory_order_relaxed);
  ere_block_tags = block_tags;
  ere_previous_block = ERE_NO_BLOCK;
  ere_setup_entered = false;
}

/* An inlined hook would lose `preserve_most` in the calling block. */
__attribute__((preserve_most, noinline)) void ere_profile(
    struct MeteringState* metering, void* trace_heights, uint32_t event,
    uint64_t pc, uint64_t value) {
  atomic_load_explicit(&g_ere_profile_fn, memory_order_relaxed)(
      metering, trace_heights, event, pc, value);
}
