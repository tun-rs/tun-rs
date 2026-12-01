fn main() {
    println!("cargo:rerun-if-env-changed=DOCS_RS");
    let docs_builder = std::env::var("DOCS_RS").is_ok();
    if docs_builder {
        println!("cargo:rustc-cfg=docsrs");
        return;
    }
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();

    if target_os == "windows" {
        #[cfg(feature = "bindgen")]
        build_wrapper_wintun();
        if cfg!(feature = "wintun-embed")
            && (!matches!(
                std::env::var("CARGO_CFG_TARGET_ARCH").as_deref(),
                Ok("x86" | "x86_64" | "aarch64")
            ) || std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc"))
        {
            panic!("wintun-embed requires x86, x86_64 or aarch64 Windows MSVC");
        }
    }
}

#[cfg(feature = "bindgen")]
fn build_wrapper_wintun() {
    use std::env;
    use std::path::PathBuf;
    let header_path = "src/platform/windows/tun/wintun_functions.h";

    println!("cargo:rerun-if-changed={header_path}");

    let bindings = bindgen::Builder::default()
        .header(header_path)
        .allowlist_function("Wintun.*")
        .allowlist_type("WINTUN_.*")
        .dynamic_library_name("wintun")
        .dynamic_link_require_all(true)
        .layout_tests(false)
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
        .generate()
        .expect("Unable to generate bindings for wintun_functions.h");
    println!("OUT_DIR = {}", env::var("OUT_DIR").unwrap());
    let out_path = PathBuf::from(env::var("OUT_DIR").unwrap());
    bindings
        .write_to_file(out_path.join("bindings.rs"))
        .expect("Couldn't write bindings!");
}
