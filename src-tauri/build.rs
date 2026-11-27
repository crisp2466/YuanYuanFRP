fn main() {
    // tauri-build embeds icons/icon.ico into the Windows resource object.
    // Without an explicit rerun trigger, cargo reuses the cached libresource.a
    // after replacing icons, so the built exe keeps the OLD icon forever.
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build()
}
