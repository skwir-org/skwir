# skwir and its helpers, built as nixpkgs builds a package (ADR-124): one
# function, a flag for each package of the Linux packages' and for each
# engine (tools/package/packages names each helper's), and every flag's
# default the `skwir` tier's (ADR-041 amended 2026-11-28):
# every feature that shows with nothing added, the reader `auto` takes for
# each kind of file among them (PDFium for PDFs, DjVuLibre for DjVu);
# Poppler and MuPDF, only when chosen in the settings, and the helper that
# runs plugins from outside as WebAssembly, off. The flake makes three of
# it, the tiers the Linux packages have: `default`; `base`, the program
# and its archives alone (`minimal` its name up to 0.9.1, kept); and
# `full`, every flag on and GStreamer's bad and ugly plugin sets;
# `.override { withMedia = false; }` makes any other.
#
# Three arguments are the flake's own: `src` (its git tree), `version` (the
# workspace's) and `cargoLock` (its Cargo.lock, with the git sources Zed
# pins fetched as the lock names them, ADR-064). A copy in nixpkgs gives
# `fetchFromGitHub`, a literal version and `cargoHash` in their place; the
# rest is written to stand there as it is.
{
  lib,
  stdenv,
  rustPlatform,
  fetchurl,
  makeWrapper,
  pkg-config,
  cmake,
  python3,
  gettext,

  # What skwir draws and runs with; wgpu opens the GPU's, Wayland's and
  # X's libraries itself, through the program's own search path.
  wayland,
  libxkbcommon,
  vulkan-loader,
  libGL,
  fontconfig,
  freetype,
  libx11,
  libxcursor,
  libxi,
  libxrandr,
  libxcb,
  openssl,
  zlib,
  expat,
  dbus,
  sqlite,
  zstd,
  libiconv,

  # What the helpers link, each behind its flag.
  pdfium,
  poppler_gi,
  cairo,
  glib,
  djvulibre,
  libheif,
  libarchive,
  gst_all_1,

  # The flake's (see above).
  src,
  version,
  cargoLock,

  # A flag a package (tools/package/packages, ADR-124 amended): what the
  # Linux package of that name holds, built.
  # Archives opened and extracted (libarchive): skwir-base's.
  withArchive ? true,
  # Documents and reading: djvu-rs's DjVu reader, and the engines' flags'
  # default.
  withDocuments ? true,
  # PDFs read by PDFium, nixpkgs' (the reader `auto` takes first).
  withPdfium ? withDocuments,
  # DjVuLibre's DjVu reader (`auto`'s first, ADR-061).
  withDjvulibre ? withDocuments,
  # Mermaid diagrams drawn (pure Rust, but large).
  withMermaid ? withDocuments,
  # Formulas typeset (pure Rust, RaTeX and KaTeX's fonts, but large).
  withMath ? withDocuments,
  # The audio and video player (GStreamer).
  withMedia ? true,
  # 3D models, drawings and G-code drawn (pure Rust).
  withMapsModels ? true,
  # The phones KDE's kmtpd holds, as a FUSE folder (ADR-097): Linux's
  # alone, as the remote folders' other tools are the system's.
  withRemote ? true,
  # Git's state and histories beside the files (ADR-133, ADR-134).
  withTools ? true,
  # Printing, booklets and Smaller copies.
  withPrint ? true,
  # HEIC and AVIF pictures read by libheif (ADR-148).
  withHeif ? true,
  # Code colored by the tree-sitter grammars editors installed (ADR-110).
  withTreeSitter ? true,
  # Plugins from outside that run as WebAssembly modules (ADR-046).
  withWasm ? false,
  # Poppler's PDF reader, chosen in the settings.
  withPoppler ? false,
  # MuPDF's reader, chosen in the settings (AGPL, ADR-014); built from the
  # source its crate bundles, it links no library of the system's.
  withMupdf ? false,
  # The player's formats, from this package's own GStreamer; its base
  # plugins are always there: the helper links them, and plays through
  # their `playbin`. GStreamer's bad and ugly sets, for the formats fewer
  # files are in (MPEG-TS, ASF, AV1 through dav1d), are `full`'s: 258 MiB
  # of closure, most of it libraries no playback uses; the player says
  # when a file needs one (ADR-041 amended).
  gstPlugins ? (
    ps: with ps; [
      gst-plugins-base
      gst-plugins-good
      gst-libav
    ]
  ),
}:

let
  # Each flag, what it builds, what that links and the Linux package that
  # holds it (tools/package/packages), whose notices name what it links:
  # the one list the variants are made from (`passthru.features`).
  features = {
    withArchive = {
      on = withArchive;
      programs = [ "skwir-archive-worker" ];
      libraries = [
        libarchive
      ];
      package = "skwir-base";
    };
    withPdfium = {
      on = withPdfium;
      programs = [ "skwir-pdf-worker" ];
      libraries = [ ];
      package = "skwir-documents";
    };
    withDocuments = {
      on = withDocuments;
      programs = [ "skwir-djvu-worker" ];
      libraries = [ ];
      package = "skwir-documents";
    };
    withDjvulibre = {
      on = withDjvulibre;
      programs = [ "skwir-djvulibre-worker" ];
      libraries = [
        djvulibre
      ];
      package = "skwir-documents";
    };
    withMermaid = {
      on = withMermaid;
      programs = [ "skwir-mermaid-worker" ];
      libraries = [ ];
      package = "skwir-documents";
    };
    withMath = {
      on = withMath;
      programs = [ "skwir-math-worker" ];
      libraries = [ ];
      package = "skwir-documents";
    };
    withMedia = {
      on = withMedia;
      programs = [ "skwir-media-worker" ];
      libraries = [
        gst_all_1.gstreamer
        gst_all_1.gst-plugins-base
      ];
      package = "skwir-media";
    };
    withMapsModels = {
      on = withMapsModels;
      programs = [ "skwir-model-worker" ];
      libraries = [ ];
      package = "skwir-maps-models";
    };
    withRemote = {
      on = withRemote && stdenv.hostPlatform.isLinux;
      programs = [ "skwir-kmtp-worker" ];
      libraries = [ ];
      package = "skwir-remote";
    };
    withTools = {
      on = withTools;
      programs = [ "skwir-git-worker" ];
      libraries = [ ];
      package = "skwir-tools";
    };
    withPrint = {
      on = withPrint;
      programs = [ "skwir-print-worker" ];
      libraries = [ ];
      package = "skwir-print";
    };
    withHeif = {
      on = withHeif;
      programs = [ "skwir-heif-worker" ];
      libraries = [
        libheif
      ];
      package = "skwir-heif";
    };
    withTreeSitter = {
      on = withTreeSitter;
      programs = [ "skwir-tree-sitter-worker" ];
      libraries = [ ];
      package = "skwir-tree-sitter";
    };
    withWasm = {
      on = withWasm;
      programs = [ "skwir-module-worker" ];
      libraries = [ ];
      package = "skwir-wasm";
    };
    withPoppler = {
      on = withPoppler;
      programs = [ "skwir-poppler-worker" ];
      libraries = [
        poppler_gi
        cairo
        glib
      ];
      package = "skwir-poppler";
    };
    withMupdf = {
      on = withMupdf;
      programs = [ "skwir-mupdf-worker" ];
      libraries = [ ];
      package = "skwir-mupdf";
    };
  };
  enabled = lib.filter (feature: feature.on) (lib.attrValues features);

  # The helpers this build carries, each under its flag.
  helpers = lib.concatMap (feature: feature.programs) enabled;

  plugins = lib.unique ([ gst_all_1.gst-plugins-base ] ++ gstPlugins gst_all_1);

  # What wgpu, winit and xkbcommon open at run time.
  drawing = [
    wayland
    libxkbcommon
    vulkan-loader
    libGL
    fontconfig
    freetype
    libx11
    libxcursor
    libxi
    libxrandr
    libxcb
  ];

  # Skwir's own fonts (ADR-118): the archives tools/package/fonts.lock pins,
  # from which fonts.py takes the static files.
  fontArchives = {
    "Inter-4.1.zip" = fetchurl {
      url = "https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip";
      sha256 = "9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e";
    };
    "JetBrainsMono-2.304.zip" = fetchurl {
      url = "https://github.com/JetBrains/JetBrainsMono/releases/download/v2.304/JetBrainsMono-2.304.zip";
      sha256 = "6f6376c6ed2960ea8a963cd7387ec9d76e3f629125bc33d1fdcd7eb7012f7bbf";
    };
  };
in
rustPlatform.buildRustPackage {
  pname = "skwir";
  inherit version src cargoLock;

  # What is shipped (`just dist`): release without the symbols kept for
  # flamegraphs.
  buildType = "dist";
  cargoBuildFlags = map (program: "--package=${program}") ([ "skwir" ] ++ helpers);
  # The tests need a session and fixtures of their own (`just test-all`).
  doCheck = false;
  # A missing helper is named by the flag that builds it
  # (skwir_platform::packaged, ADR-041 amended).
  env.SKWIR_PACKAGES = "nix";

  nativeBuildInputs = [
    pkg-config
    cmake
    makeWrapper
  ]
  # The desktop entry's and the metainfo's translations, merged (msgfmt).
  ++ lib.optional stdenv.hostPlatform.isLinux gettext
  # MuPDF's crate makes its bindings with bindgen.
  ++ lib.optional withMupdf rustPlatform.bindgenHook;

  buildInputs =
    lib.optionals stdenv.hostPlatform.isLinux (
      drawing
      ++ [
        openssl
        zlib
        expat
        dbus
        sqlite
        # Linked where the system has it, as nixpkgs' cargoSetupHook asks
        # zstd-sys to (ZSTD_SYS_USE_PKG_CONFIG, from 2026-11), as it does
        # sqlite's: the tree-sitter and module helpers (wasmtime's cache)
        # then load libzstd.so.1 at run time rather than carry zstd-sys's
        # copy, which the notices still name, as the other packages
        # bundle it.
        zstd
      ]
    )
    ++ lib.optional stdenv.hostPlatform.isDarwin libiconv
    ++ lib.concatMap (feature: feature.libraries) enabled;

  # macOS has no zstd of its own: zstd-sys builds the copy it bundles, as
  # the macOS package's does, whatever the hook asked (above; a nixpkgs
  # before it asked nothing). sqlite and zlib are the system's there.
  preBuild = lib.optionalString stdenv.hostPlatform.isDarwin ''
    unset ZSTD_SYS_USE_PKG_CONFIG
  '';

  postInstall = ''
    # The helpers where skwir looks for them, off the PATH
    # (process::helper_folders: <prefix>/libexec/skwir).
    mkdir -p $out/libexec/skwir
    ${lib.concatMapStrings (helper: "mv $out/bin/${helper} $out/libexec/skwir/\n") helpers}
    # Started under this name, skwir is `skwir view` (ADR-151): a link to
    # skwir, the wrapper once postFixup makes one, which starts the
    # program under the name it was started by (`exec -a "$0"`).
    ln -s skwir $out/bin/skw

    mkdir -p fonts/.downloads
    ${lib.concatStrings (
      lib.mapAttrsToList (name: archive: "cp ${archive} fonts/.downloads/${name}\n") fontArchives
    )}
    ${python3.interpreter} tools/package/fonts.py fonts
    install -Dm644 fonts/fonts/* -t $out/share/skwir/fonts
    install -Dm644 LICENSE -t $out/share/licenses/skwir
    cp -R fonts/licenses/fonts $out/share/licenses/skwir/

    # The notices of what this build's programs link (ADR-063): those of
    # skwir-base, which holds the program, then of each Linux package
    # holding a helper this build carries (naming, where it carries some of
    # a package's helpers, what the others link too).
    cat ${
      lib.concatMapStringsSep " " (package: "tools/package/notices/${package}/THIRD-PARTY-NOTICES") (
        lib.unique ([ "skwir-base" ] ++ map (feature: feature.package) enabled)
      )
    } > $out/share/licenses/skwir/THIRD-PARTY-NOTICES
  ''
  + lib.optionalString stdenv.hostPlatform.isLinux ''
    # The desktop entry and the metainfo in every language translated
    # (tools/package/linux/l10n.sh, ADR-139).
    sh tools/package/linux/l10n.sh merge $out/share
    install -Dm644 crates/ui/assets/org.skwir.skwir.svg -t $out/share/icons/hicolor/scalable/apps
    # Other programs' Open and Save dialogs (ADR-141): the portal's back
    # end, the bus starting this skwir.
    install -Dm644 tools/package/linux/skwir.portal -t $out/share/xdg-desktop-portal/portals
    install -Dm644 tools/package/linux/org.freedesktop.impl.portal.desktop.skwir.service -t $out/share/dbus-1/services
    substituteInPlace $out/share/dbus-1/services/org.freedesktop.impl.portal.desktop.skwir.service \
      --replace-fail /usr/bin/skwir $out/bin/skwir
  '';

  # What the window opens at run time, found through the program's own
  # search path rather than LD_LIBRARY_PATH, which every program skwir
  # starts would inherit; added after fixup has shrunk it to what is
  # linked. skwir's wrapper only names where PDFium is: a setting naming
  # another still wins. The player's plugins are told to its helper alone:
  # set on skwir, a video player started from it would take them for its
  # own, built against another GStreamer and glibc.
  postFixup =
    lib.optionalString stdenv.hostPlatform.isLinux ''
      patchelf --add-rpath ${lib.makeLibraryPath drawing} $out/bin/skwir
    ''
    + lib.optionalString withPdfium ''
      wrapProgram $out/bin/skwir --set-default SKWIR_PDFIUM_LIBRARY ${lib.getLib pdfium}/lib/libpdfium${stdenv.hostPlatform.extensions.sharedLibrary}
    ''
    + lib.optionalString withMedia ''
      wrapProgram $out/libexec/skwir/skwir-media-worker --set-default GST_PLUGIN_SYSTEM_PATH_1_0 ${lib.makeSearchPath "lib/gstreamer-1.0" plugins}
    '';

  # The toolchain stays out of what is installed: rustc writes the paths
  # of std's sources into panic messages when they are in its sysroot.
  disallowedReferences = [
    rustPlatform.rust.rustc
    rustPlatform.rust.cargo
  ];

  passthru.features = lib.attrNames features;

  meta = {
    description = "An augmented file manager, for humans and agents";
    homepage = "https://skwir.org";
    changelog = "https://github.com/skwir-org/skwir/blob/main/CHANGELOG.md";
    # skwir's own, with the model helper's STEP reader (ogeom) under the
    # LGPL (and libheif, the HEIF helper's, ADR-148); Poppler's and
    # DjVuLibre's readers link libraries under the GPL, MuPDF's under the
    # AGPL (ADR-042, ADR-061).
    license =
      with lib.licenses;
      [ asl20 ]
      ++ lib.optional withMapsModels lgpl21Only
      ++ lib.optional withHeif lgpl3Plus
      ++ lib.optional (withPoppler || withDjvulibre) gpl3Only
      ++ lib.optional withMupdf agpl3Plus;
    mainProgram = "skwir";
  };
}
