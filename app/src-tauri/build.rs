fn main() {
    // Tauri does not watch the icons itself: without this a changed icon is left out of the app.
    println!("cargo:rerun-if-changed=icons");
    // Windows looks for the DLLs the app is linked to in its system folder only, not beside the app: that is often the
    // Downloads folder, where anything can lie.
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    tauri_build::build()
}
