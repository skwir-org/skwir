//! The model pack the plugin offers (`packs/`): what the user fetches to
//! search by meaning, found again where a package or the system put it.
//! It is made smaller by Skwir from its authors' model (ADR-093 as
//! amended): fetched from Skwir's release of it, or from its authors' files
//! and made here, the same bytes either way (`skwir_platform::packs`).

use skwir_platform::packs::Manifest;

/// The id of the pack the plugin offers.
pub const OFFERED: &str = "static-similarity-mrl-multilingual-v1-256-int8";

/// Where Skwir's releases of its packs are: a release a pack, named by its
/// id.
pub const RELEASES: &str = "https://github.com/skwir-org/skwir-models/releases/download/";

/// The pack the plugin offers, as fetched (each file with its address, its
/// original's too).
///
/// # Panics
/// Never: its manifest is checked by the crate's tests.
pub fn offered() -> Manifest {
    let manifest: Manifest = toml::from_str(include_str!(
        "../packs/static-similarity-mrl-multilingual-v1-256-int8.toml"
    ))
    .expect("the offered pack's manifest is checked by the tests");
    debug_assert_eq!(manifest.id, OFFERED);
    manifest
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The offer holds together: its id, a pack made smaller of a static
    /// model, its files at Skwir's release named by its id, its original's
    /// at its authors' repository pinned to a revision, over secure
    /// connections.
    #[test]
    fn the_offered_pack_holds_together() {
        let manifest = offered();
        manifest.check().unwrap();
        assert_eq!(manifest.id, OFFERED);
        assert_eq!(manifest.format, "static");
        assert!(manifest.static_model.is_some());
        let release = format!("{RELEASES}{OFFERED}/");
        for file in &manifest.files {
            let url = file.url.as_deref().unwrap();
            assert_eq!(url, format!("{release}{}", file.path));
        }
        let made = manifest.made.as_ref().unwrap();
        assert_eq!(made.columns, manifest.dimension);
        for file in &made.from.files {
            let url = file.url.as_deref().unwrap();
            assert!(url.starts_with("https://"), "{url}");
            assert!(
                url.contains("/resolve/b68f4122911bcffcd6e1f695f2d99cd6788972d8/"),
                "{url}"
            );
        }
    }
}
