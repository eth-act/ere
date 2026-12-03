use ere_compiler_pico::{PicoRustRv64ima, PicoRustRv64imaCustomized};

fn main() -> anyhow::Result<()> {
    ere_compiler::run(PicoRustRv64ima, PicoRustRv64imaCustomized)
}
