use ere_prover_core::ProverResource;
use ere_prover_pico::PicoProver;

fn main() -> anyhow::Result<()> {
    // A `cuda` build has no CPU prover.
    let default_resource = if cfg!(feature = "cuda") {
        ProverResource::Gpu
    } else {
        ProverResource::Cpu
    };
    let new_prover = |elf, resource| {
        // SAFETY: this executable is built with the Pico workspace lockfile.
        unsafe { PicoProver::new_with_workspace_aot(elf, resource) }
    };
    ere_server::run(new_prover, default_resource, env!("CARGO_BIN_NAME"))
}
