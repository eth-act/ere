use ere_prover_core::ProverResource;
use ere_prover_zisk::ZiskProver;

fn main() -> anyhow::Result<()> {
    ere_server::run(ZiskProver::new, ProverResource::Cpu, env!("CARGO_BIN_NAME"))
}
