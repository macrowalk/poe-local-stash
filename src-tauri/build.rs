fn main() {
    // Tauri does not watch the icons itself: without this a changed icon is left out of the app.
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build()
}
