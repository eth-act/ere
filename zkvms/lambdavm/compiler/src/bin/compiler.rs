use ere_compiler_lambdavm::{LambdaVMRustRv64ima, LambdaVMRustRv64imaCustomized};

fn main() -> anyhow::Result<()> {
    ere_compiler::run(LambdaVMRustRv64ima, LambdaVMRustRv64imaCustomized)
}
