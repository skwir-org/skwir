//! What the binary wires, shared with its tests: the plugin list lives here
//! once, so a new plugin cannot be registered without also being covered by
//! `tests/plugins_toggle.rs`.

use std::sync::Arc;

use skwir_core::plugin::Plugin;

pub mod cli;
pub mod view;

/// Every plugin, in registration order. Each registers its commands,
/// bindings, menus and places, and can be toggled at runtime through
/// `plugins.<id>.enabled` in settings. A start of the program takes them
/// through [`at_start`].
pub fn plugins() -> Vec<Arc<dyn Plugin>> {
    let mut plugins = built_in();
    // Then those from outside skwir its folders of plugins hold, each
    // off until the user turns it on (ADR-045).
    let taken: Vec<&str> = plugins.iter().map(|plugin| plugin.id()).collect();
    let outside = skwir_extend::discover(&skwir_extend::folders(), &taken);
    plugins.extend(outside.into_iter().map(|plugin| plugin as Arc<dyn Plugin>));
    plugins
}

/// The plugins a start of the program adds ([`plugins`]), once the cache's
/// keys are where they are to be kept ([`keep_keys`]). Every start takes
/// its plugins here, the window's, `skwir cmd`'s and `skwir index`'s
/// alike; [`plugins`] alone is the tests', whose keyring is not the
/// user's.
pub fn at_start(app: &skwir_core::App) -> Vec<Arc<dyn Plugin>> {
    keep_keys(app);
    plugins()
}

/// [`viewer_plugins`] for a viewer's start, the keys kept as [`at_start`]
/// keeps them.
pub fn viewer_at_start(app: &skwir_core::App) -> Vec<Arc<dyn Plugin>> {
    keep_keys(app);
    viewer_plugins()
}

/// Keep the keys of what the cache keeps of encrypted drives in the
/// desktop's keyring, where they are to be (ADR-172, 3). A drive nothing
/// can be written on has its key there only where the keyring holds its
/// passphrase already (ADR-088). A test's app has no keyring.
fn keep_keys(app: &skwir_core::App) {
    let weak = app.weak();
    let opens = move |id: &str| {
        // Its container's UUID: the kernel writes it without dashes.
        weak.upgrade().is_some_and(|app| {
            app.settings
                .get::<Vec<String>>(skwir_plugin_places::REMEMBERED)
                .unwrap_or_default()
                .iter()
                .any(|uuid| uuid.replace('-', "") == id)
        })
    };
    app.cache
        .keeper()
        .use_keyring(Arc::new(skwir_platform::secrets::CacheKeys::new(opens)));
}

/// What a viewer's program registers (`skwir view`, ADR-151): the plugins
/// built in that say they serve it (`Plugin::for_viewer`), in registration
/// order. None from outside: they are not looked for. A start takes them
/// through [`viewer_at_start`].
pub fn viewer_plugins() -> Vec<Arc<dyn Plugin>> {
    built_in()
        .into_iter()
        .filter(|plugin| plugin.for_viewer())
        .collect()
}

/// The plugins built into skwir, in registration order.
fn built_in() -> Vec<Arc<dyn Plugin>> {
    vec![
        Arc::new(skwir_plugin_ops_basic::OpsBasicPlugin::default()),
        Arc::new(skwir_plugin_open_with::OpenWithPlugin::default()),
        Arc::new(skwir_plugin_places::PlacesPlugin::default()),
        Arc::new(skwir_plugin_remote::RemotePlugin::default()),
        Arc::new(skwir_plugin_thumbnails::ThumbnailsPlugin::default()),
        // Phase 4 power features, each a plugin with a runtime toggle.
        Arc::new(skwir_plugin_query::QueryPlugin::default()),
        // skwird's index of names, which searches ask first (ADR-150).
        Arc::new(skwir_plugin_skwird::SkwirdPlugin::default()),
        // What files read as text and their hashes, for `content:` and the
        // harvest (ADR-091).
        Arc::new(skwir_plugin_index::IndexPlugin::default()),
        // The index of what files hold, which answers `content:` (ADR-090).
        Arc::new(skwir_plugin_fulltext::FulltextPlugin::default()),
        // The index of what files' names mean, which answers `about:`
        // (ADR-094): off until the user turns it on.
        Arc::new(skwir_plugin_semantic::SemanticPlugin::default()),
        Arc::new(skwir_plugin_shelf::ShelfPlugin::default()),
        Arc::new(skwir_plugin_applications::ApplicationsPlugin::default()),
        Arc::new(skwir_plugin_rename_bulk::RenameBulkPlugin),
        Arc::new(skwir_plugin_edit_as_buffer::EditAsBufferPlugin::default()),
        Arc::new(skwir_plugin_jump::JumpPlugin::default()),
        Arc::new(skwir_plugin_trash::TrashPlugin::default()),
        Arc::new(skwir_plugin_tags::TagsPlugin::default()),
        Arc::new(skwir_plugin_xmp::XmpPlugin),
        Arc::new(skwir_plugin_tagspaces::TagSpacesPlugin),
        Arc::new(skwir_plugin_name_tags::NameTagsPlugin),
        Arc::new(skwir_plugin_folder_icons::FolderIconsPlugin),
        Arc::new(skwir_plugin_notes_sync::NotesSyncPlugin::default()),
        Arc::new(skwir_plugin_reading_progress::ReadingProgressPlugin::default()),
        Arc::new(skwir_plugin_shell::ShellPlugin),
        Arc::new(skwir_plugin_custom_actions::CustomActionsPlugin::default()),
        Arc::new(skwir_plugin_terminal::TerminalPlugin::default()),
        Arc::new(skwir_plugin_usage::UsagePlugin::default()),
        Arc::new(skwir_plugin_timeline::TimelinePlugin::default()),
        Arc::new(skwir_plugin_media::PreviewPlugin::default()),
        Arc::new(skwir_plugin_documents::PreviewPlugin::default()),
        Arc::new(skwir_plugin_markdown::PreviewPlugin),
        Arc::new(skwir_plugin_archives::PreviewPlugin),
        Arc::new(skwir_plugin_books::PreviewPlugin),
        Arc::new(skwir_plugin_tables::PreviewPlugin),
        Arc::new(skwir_plugin_playlists::PreviewPlugin),
        // The free desktops' media keys (D-Bus): not on macOS or Windows,
        // whose own are plugins still to write (ADR-035, step I).
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        Arc::new(skwir_plugin_mpris::MprisPlugin::default()),
        Arc::new(skwir_plugin_control::Control::default()),
        Arc::new(skwir_plugin_structured_data::PreviewPlugin),
        Arc::new(skwir_plugin_fonts::PreviewPlugin),
        Arc::new(skwir_plugin_models::PreviewPlugin),
        Arc::new(skwir_plugin_circuits::PreviewPlugin),
        Arc::new(skwir_plugin_email::PreviewPlugin),
        Arc::new(skwir_plugin_comics::PreviewPlugin),
        Arc::new(skwir_plugin_djvu::PreviewPlugin),
        Arc::new(skwir_plugin_geo::GeoPlugin::default()),
        Arc::new(skwir_plugin_games::GamesPlugin::default()),
        Arc::new(skwir_plugin_map_tiles::MapTilesPlugin::default()),
        Arc::new(skwir_plugin_hex::PreviewPlugin),
        Arc::new(skwir_plugin_git::GitPlugin::default()),
        Arc::new(skwir_plugin_checksums::ChecksumsPlugin::default()),
        Arc::new(skwir_plugin_encryption::EncryptionPlugin::default()),
        // Duplicates, empty folders, stale downloads: plans to review that
        // trash (ADR-095).
        Arc::new(skwir_plugin_cleaners::CleanersPlugin::default()),
        Arc::new(skwir_plugin_print::PrintPlugin::default()),
        Arc::new(skwir_plugin_shrink::ShrinkPlugin::default()),
        // Copies in another format (ADR-179).
        Arc::new(skwir_plugin_convert::ConvertPlugin::default()),
        // Says when a new version is out, for a copy nothing else updates
        // (ADR-142).
        Arc::new(skwir_plugin_updates::UpdatesPlugin::default()),
        // A key scheme: off until the user turns it on.
        Arc::new(skwir_plugin_vim::VimPlugin::default()),
    ]
}
