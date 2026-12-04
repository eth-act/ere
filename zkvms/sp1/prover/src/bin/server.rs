use ere_prover_core::ProverResource;
use ere_prover_sp1::SP1Prover;

fn main() -> anyhow::Result<()> {
    ere_server::run(SP1Prover::new, ProverResource::Cpu, env!("CARGO_BIN_NAME"))
}
