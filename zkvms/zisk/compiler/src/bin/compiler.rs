use ere_compiler_zisk::{ZiskRustRv64ima, ZiskRustRv64imaCustomized};

fn main() -> anyhow::Result<()> {
    ere_compiler::run(ZiskRustRv64ima, ZiskRustRv64imaCustomized)
}
