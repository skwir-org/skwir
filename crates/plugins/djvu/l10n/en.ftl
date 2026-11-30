# Made from the code by `just words` (tools/words/extract.py): never edit by hand.

# A setting's title: which program reads DjVu documents.
djvu_engine = DjVu engine

# A choice of the DjVu engine setting: the first engine installed.
djvu_engine_auto = Automatic

# Automatic is the setting's first choice; DjVuLibre and djvu-rs are the programs' names.
djvu_engine_description = Automatic prefers DjVuLibre, where it is installed, and falls back to djvu-rs, which Skwir carries.

# An error in place of a DjVu document when no engine is installed. first, second: what to install, the packages holding the helpers, or the helper programs' own names (skwir-djvulibre-worker, skwir-djvu-worker) where no package does.
djvu_install_either = Install { $first } or { $second } to read DjVu documents

# An error in place of a DjVu document when no engine is installed, in a Skwir built by Nix. first, second: the options of Skwir's Nix package that build their helpers (withDjvulibre, withDocuments), names kept as written.
djvu_install_either_nix = Turn on { $first } or { $second } in Skwir's Nix package to read DjVu documents

# An error in place of a DjVu document. helper: what to install, the package holding the engine's helper (skwir-documents), or the helper program's own name (skwir-djvulibre-worker) where no package does. engine: the engine chosen in the settings (DjVuLibre).
djvu_install_helper = Install { $helper } to read DjVu documents with { $engine }

# An error in place of a DjVu document, in a Skwir built by Nix. flag: the option of Skwir's Nix package that builds the engine's helper (withDjvulibre), a name kept as written. engine: the engine chosen in the settings (DjVuLibre).
djvu_install_helper_nix = Turn on { $flag } in Skwir's Nix package to read DjVu documents with { $engine }

# An error in place of a DjVu document when no engine is installed. package: the package of this system's that holds them (skwir-documents).
djvu_install_package = Install { $package } to read DjVu documents

djvu_plugin_description = Read DjVu documents, scanned books mostly: continuous scrolling, search, text selection, links and contents; and show their first pages as thumbnails

djvu_plugin_title = DjVu

# What stops working without djvu-rs's helper, in the settings' list of what a plugin needs.
djvu_requirement_djvu_rs = DjVu reading with djvu-rs

# What stops working without DjVuLibre's helper, in the settings' list of what a plugin needs.
djvu_requirement_djvulibre = DjVu reading with DjVuLibre
