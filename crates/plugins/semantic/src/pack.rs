//! The model pack the plugin offers (`packs/`): what the user fetches to
//! search by meaning, found again where a package or the system put it.

use skwir_platform::packs::Manifest;

/// The id of the pack the plugin offers.
pub const OFFERED: &str = "static-similarity-mrl-multilingual-v1";

/// The pack the plugin offers, as fetched (each file with its address).
///
/// # Panics
/// Never: its manifest is checked by the crate's tests.
pub fn offered() -> Manifest {
    let manifest: Manifest = toml::from_str(include_str!(
        "../packs/static-similarity-mrl-multilingual-v1.toml"
    ))
    .expect("the offered pack's manifest is checked by the tests");
    debug_assert_eq!(manifest.id, OFFERED);
    manifest
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The offer holds together: its id, its files with their addresses,
    /// pinned to a revision, over a secure connection.
    #[test]
    fn the_offered_pack_holds_together() {
        let manifest = offered();
        manifest.check().unwrap();
        assert_eq!(manifest.id, OFFERED);
        assert_eq!(manifest.format, "static");
        assert!(manifest.static_model.is_some());
        for file in &manifest.files {
            let url = file.url.as_deref().unwrap();
            assert!(url.starts_with("https://"), "{url}");
            assert!(
                url.contains("/resolve/b68f4122911bcffcd6e1f695f2d99cd6788972d8/"),
                "{url}"
            );
        }
    }
}
