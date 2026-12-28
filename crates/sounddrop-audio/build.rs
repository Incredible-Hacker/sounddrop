fn main() {
    println!("cargo::rustc-check-cfg=cfg(has_opus)");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(feature = "opus-sys")]
    {
        let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
        if target_os == "linux" {
            match pkg_config::Config::new()
                .atleast_version("1.3")
                .probe("opus")
            {
                Ok(_) => {
                    println!("cargo:rustc-cfg=has_opus");
                }
                Err(err) => {
                    println!("cargo:warning=libopus not found ({err}); building with PCM16 only");
                }
            }
        }
    }
}
