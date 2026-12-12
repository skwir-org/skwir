//! What the binary wires, shared with its tests: the plugin list lives here
//! once, so a new plugin cannot be registered without also being covered by
//! `tests/plugins_toggle.rs`.

use std::sync::Arc;

use skwir_core::plugin::Plugin;

pub mod cli;
pub mod view;

/// Every plugin, in registration order. Each registers its commands,
/// bindings, menus and places, and can be toggled at runtime through
/// `plugins.<id>.enabled` in settings.
pub fn plugins() -> Vec<Arc<dyn Plugin>> {
    let mut plugins = built_in();
    // Then those from outside skwir its folders of plugins hold, each
    // off until the user turns it on (ADR-045).
    let taken: Vec<&str> = plugins.iter().map(|plugin| plugin.id()).collect();
    let outside = skwir_extend::discover(&skwir_extend::folders(), &taken);
    plugins.extend(outside.into_iter().map(|plugin| plugin as Arc<dyn Plugin>));
    plugins
}

/// Move what Skwir 0.9.3 kept on a Mac and Windows in Linux's folder
/// (model packs, plugins from outside, the map's places) into the
/// system's (`folders::move_installed`), saying what could not be moved:
/// before [`plugins`] looks for plugins and anything reads a pack. Once
/// moved, a start asks whether the old folder is there, no more. Nothing
/// on Linux. To be let go of at the next major release.
pub fn move_installed(app: &skwir_core::App) {
    #[cfg(not(target_os = "linux"))]
    for (from, to) in skwir_core::folders::move_installed() {
        app.notify(
            skwir_core::app::NotifyLevel::Warning,
            skwir_core::folders::not_moved(&from, &to),
        );
    }
    #[cfg(target_os = "linux")]
    let _ = app;
}

/// What a viewer's program registers (`skwir view`, ADR-151): the plugins
/// built in that say they serve it (`Plugin::for_viewer`), in registration
/// order. None from outside: they are not looked for.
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
        Arc::new(skwir_plugin_rename_bulk::RenameBulkPlugin),
        Arc::new(skwir_plugin_edit_as_buffer::EditAsBufferPlugin::default()),
        Arc::new(skwir_plugin_jump::JumpPlugin::default()),
        Arc::new(skwir_plugin_trash::TrashPlugin::default()),
        Arc::new(skwir_plugin_tags::TagsPlugin::default()),
        Arc::new(skwir_plugin_xmp::XmpPlugin),
        Arc::new(skwir_plugin_tagspaces::TagSpacesPlugin),
        Arc::new(skwir_plugin_name_tags::NameTagsPlugin),
        Arc::new(skwir_plugin_folder_icons::FolderIconsPlugin),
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
        Arc::new(skwir_plugin_map_tiles::MapTilesPlugin::default()),
        Arc::new(skwir_plugin_hex::PreviewPlugin),
        Arc::new(skwir_plugin_git::GitPlugin::default()),
        Arc::new(skwir_plugin_checksums::ChecksumsPlugin::default()),
        // Duplicates, empty folders, stale downloads: plans to review that
        // trash (ADR-095).
        Arc::new(skwir_plugin_cleaners::CleanersPlugin::default()),
        Arc::new(skwir_plugin_print::PrintPlugin::default()),
        Arc::new(skwir_plugin_shrink::ShrinkPlugin::default()),
        // Says when a new version is out, for a copy nothing else updates
        // (ADR-142).
        Arc::new(skwir_plugin_updates::UpdatesPlugin::default()),
        // A key scheme: off until the user turns it on.
        Arc::new(skwir_plugin_vim::VimPlugin::default()),
    ]
}
