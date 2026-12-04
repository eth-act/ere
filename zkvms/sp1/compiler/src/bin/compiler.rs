use ere_compiler_sp1::{SP1RustRv64ima, SP1RustRv64imaCustomized};

fn main() -> anyhow::Result<()> {
    ere_compiler::run(SP1RustRv64ima, SP1RustRv64imaCustomized)
}
