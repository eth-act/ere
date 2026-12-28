//! `aot_prewarm <elf>`: builds the prove-time AOT library of `<elf>` as `ere-server` would, so an
//! image compiles Pico's runtime once, when it is built, into `ERE_PICO_AOT_DEPS`, and every later
//! guest's first prove compiles only its own crates. Built with the same features as `ere-server`.

fn main() {
    let Some(path) = std::env::args_os().nth(1) else {
        eprintln!("usage: aot_prewarm <elf>");
        std::process::exit(2);
    };
    let elf = std::fs::read(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    let library = ere_prover_pico::build_aot_library(&ere_compiler_core::Elf(elf))
        .unwrap_or_else(|err| panic!("{err}"));
    println!("{}", library.display());
}
