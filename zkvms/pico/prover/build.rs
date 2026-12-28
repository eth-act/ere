fn main() {
    // Pico's Linux CUDA build uses tcmalloc. Link its thread-cache wrapper at the executable
    // entry points so it also covers threads spawned by the server.
    if std::env::var_os("CARGO_FEATURE_CUDA").is_some()
        && std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux")
    {
        if std::env::var_os("CARGO_FEATURE_SERVER").is_some() {
            println!("cargo:rustc-link-arg-bin=ere-server-pico=-Wl,--wrap=pthread_create");
        }
        println!("cargo:rustc-link-arg-examples=-Wl,--wrap=pthread_create");
    }
}
