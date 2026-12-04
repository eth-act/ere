use ere_compiler_openvm::{OpenVMRustRv64ima, OpenVMRustRv64imaCustomized};

fn main() -> anyhow::Result<()> {
    ere_compiler::run(OpenVMRustRv64ima, OpenVMRustRv64imaCustomized)
}
