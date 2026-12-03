use ere_prover_core::ProverResource;
use ere_prover_openvm::OpenVMProver;

fn main() -> anyhow::Result<()> {
    ere_server::run(
        OpenVMProver::new,
        ProverResource::Cpu,
        env!("CARGO_BIN_NAME"),
    )
}
