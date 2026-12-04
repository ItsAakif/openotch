//! Embeds the Windows manifest, icon and version metadata into `openotch.exe`.
//!
//! The workspace targets Windows. Other targets build without resources so a
//! plain `cargo check` still works on a non-Windows host. MSVC builds need the
//! Windows SDK resource compiler (`rc.exe`), which the build environment
//! provides.

use std::env;

fn main() {
    println!("cargo:rerun-if-changed=openotch.manifest");
    println!("cargo:rerun-if-changed=openotch.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut resource = winresource::WindowsResource::new();
    resource
        .set_manifest_file("openotch.manifest")
        .set_icon("openotch.ico")
        .set("ProductName", "Openotch")
        .set("FileDescription", "Openotch")
        .set("FileVersion", env!("CARGO_PKG_VERSION"))
        .set("ProductVersion", env!("CARGO_PKG_VERSION"))
        .set("OriginalFilename", "openotch.exe")
        .set("CompanyName", "Openotch contributors")
        .set(
            "LegalCopyright",
            "Copyright (c) 2026 Openotch contributors. MIT licensed.",
        )
        .set_language(0x0409);

    if let Err(error) = resource.compile() {
        eprintln!("openotch: could not embed Windows resources: {error}");
        std::process::exit(1);
    }
}
