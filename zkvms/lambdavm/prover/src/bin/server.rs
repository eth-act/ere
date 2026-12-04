use ere_prover_core::ProverResource;
use ere_prover_lambdavm::LambdaVMProver;

fn main() -> anyhow::Result<()> {
    ere_server::run(
        LambdaVMProver::new,
        ProverResource::Cpu,
        env!("CARGO_BIN_NAME"),
    )
}
