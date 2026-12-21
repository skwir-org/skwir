// Which build of skwir this program is (`SKWIR_BUILD`).
include!("../../tools/build/identity.rs");

fn main() {
    emit_build();
    // The libheif a package builds for itself (the AppImage's, newer than
    // its root's own): its folder, searched before the system's. Not
    // `LIBRARY_PATH`, which a cross compiler does not read: arm64's helper
    // linked Ubuntu's libheif of 2021 (ADR-171).
    println!("cargo:rerun-if-env-changed=SKWIR_HEIF_LIB");
    if let Some(folder) = std::env::var_os("SKWIR_HEIF_LIB") {
        println!("cargo:rustc-link-search=native={}", folder.display());
    }
}
