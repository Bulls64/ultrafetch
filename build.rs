//! Gives ultrafetch.exe its Windows file properties (name, version, copyright)
//! and its icon. Does nothing when building for another system, and never
//! fails the build: without a resource compiler, the program is built without
//! them and a warning says so.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/ultrafetch.ico");

    // The resource compiler runs on the machine doing the build, so this needs
    // a Windows host as well as a Windows target.
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/ultrafetch.ico")
            // Windows shows FileDescription as the program's name.
            .set("FileDescription", "Ultrafetch")
            .set("ProductName", "Ultrafetch")
            .set("OriginalFilename", "ultrafetch.exe")
            .set("LegalCopyright", "Copyright (c) 2026 Bulls64. MIT License.");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Windows file properties and icon not embedded: {e}");
        }
    }
}
