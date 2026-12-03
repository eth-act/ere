use ere_prover_core::ProverResource;
use ere_prover_pico::PicoProver;

fn main() -> anyhow::Result<()> {
    // A `cuda` build has no CPU prover.
    let default_resource = if cfg!(feature = "cuda") {
        ProverResource::Gpu
    } else {
        ProverResource::Cpu
    };
    ere_server::run(PicoProver::new, default_resource, env!("CARGO_BIN_NAME"))
}
