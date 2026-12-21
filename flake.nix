{
  description = "skwir — experimental GPU-accelerated file manager in Rust";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    flake-utils.url = "github:numtide/flake-utils";
    # Only for checking the Home Manager module (`checks.home-manager`).
    home-manager = {
      url = "github:nix-community/home-manager";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = {
    self,
    nixpkgs,
    rust-overlay,
    flake-utils,
    home-manager,
  }:
    {
      # `programs.skwir` for Home Manager (ADR-055): skwir installed, its
      # settings merged into the file skwir writes too.
      homeManagerModules.default = import ./tools/package/nix/home-manager.nix self;
      overlays.default = final: _: {
        skwir = self.packages.${final.stdenv.hostPlatform.system}.default;
      };
    }
    # Linux, and Apple's ARM Macs for macOS work (Phase 5b): nixpkgs has
    # dropped Intel Macs.
    // flake-utils.lib.eachSystem ["x86_64-linux" "aarch64-linux" "aarch64-darwin"] (system: let
      pkgs = import nixpkgs {
        inherit system;
        overlays = [rust-overlay.overlays.default];
      };
      inherit (pkgs) lib stdenv;

      # The toolchain rust-toolchain.toml pins, which rustup follows too,
      # with the components the editor and CI need. The Windows and macOS
      # targets let `just check-cross` compile and lint those builds from
      # Linux (Phase 5): Zig is their C compiler, so the C in ring,
      # mimalloc or psm needs neither Apple's nor Microsoft's SDK.
      # WebAssembly builds the plugins that run as modules (ADR-046).
      pinned = (builtins.fromTOML (builtins.readFile ./rust-toolchain.toml)).toolchain.channel;
      rustToolchain = pkgs.rust-bin.stable.${pinned}.default.override {
        extensions = ["rust-src" "rust-analyzer" "clippy" "rustfmt" "llvm-tools"];
        targets = ["x86_64-pc-windows-gnu" "aarch64-apple-darwin" "wasm32-unknown-unknown"];
      };

      # Native libraries needed to build and run wgpu / GPUI / Floem on Linux.
      # Most of these are dlopen'ed at runtime, hence LD_LIBRARY_PATH below.
      linuxRuntimeLibs = with pkgs; [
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

      linuxBuildInputs = with pkgs;
        linuxRuntimeLibs
        ++ [
          openssl
          zlib
          expat
          dbus # udisks2 / zbus
          sqlite
        ];

      darwinBuildInputs = with pkgs;
        lib.optionals stdenv.hostPlatform.isDarwin [
          libiconv
        ];

      # libarchive and the compressors it links, as nixpkgs patches them
      # (its security fixes included), for the static libarchive that
      # Windows' and macOS's packages build and carry
      # (tools/package/libarchive.sh, ADR-041): a folder of each, and
      # their versions. The flake's lock pins them.
      libarchiveSources = let
        libraries = with pkgs; [libarchive zlib bzip2 xz zstd lz4];
      in
        pkgs.linkFarm "skwir-libarchive-sources" (
          map (p: {
            name = p.pname;
            path = pkgs.srcOnly p;
          })
          libraries
          ++ [
            {
              name = "versions";
              path = pkgs.writeText "versions" (lib.concatMapStrings (p: "${p.pname} ${p.version}\n") libraries);
            }
          ]
        );

      # Optional native workers link these (libheif: the HEIC and AVIF
      # helper, ADR-148); skwir itself does not.
      mediaPlugins = with pkgs.gst_all_1; [
        gst-plugins-base
        gst-plugins-good
        gst-plugins-bad
        gst-plugins-ugly
        gst-libav
      ];
      buildInputs =
        [pkgs.libarchive pkgs.poppler_gi pkgs.djvulibre pkgs.libheif pkgs.cairo pkgs.glib pkgs.gst_all_1.gstreamer]
        ++ mediaPlugins
        ++ (lib.optionals stdenv.hostPlatform.isLinux linuxBuildInputs) ++ darwinBuildInputs;

      nativeBuildInputs = with pkgs;
        [
          rustToolchain
          pkg-config
          cmake
          clang
          llvmPackages.libclang # bindgen
        ]
        ++ lib.optionals stdenv.hostPlatform.isLinux [mold];

      devTools = with pkgs;
        [
          just
          gh # uploading verified local bundles to GitHub draft releases
          python3 # synthetic native-reader checks and comparisons
          cargo-nextest
          cargo-watch
          bacon
          cargo-flamegraph
          cargo-deny
          cargo-about
          cargo-edit
          cargo-outdated
          hyperfine
          fd
          ripgrep
          jq
          vulkan-tools # vulkaninfo for the toolkit spike
          pandoc # Office documents read as text, without LibreOffice
          djvulibre # the DjVu checks' fixtures (cjb2, c44, djvused, djvm)
          poppler-utils # pdftotext: the print checks read back the PDFs they make
          ffmpeg # the media and preview checks' clips (H.264, VP9, Opus, FLAC), pinned
          zig # the C compiler of the Windows and macOS checks
          cargo-zigbuild
          age # the encryption tests' files (ADR-172), as gnupg
          gnupg
          gettext # the desktop entry's and metainfo's translations (tools/package/linux/l10n.sh)
          # The type database the macOS and Windows packages carry,
          # compiled from vendor/shared-mime-info (ADR-037): the program
          # alone, so the shell's data folders keep the desktop's database.
          (writeShellScriptBin "update-mime-database" ''
            exec ${shared-mime-info}/bin/update-mime-database "$@"
          '')
        ]
        ++ lib.optionals stdenv.hostPlatform.isLinux [
          pacman # makepkg generates the AUR's .SRCINFO; builds stay in Arch
          git
          openssh # publishing the AUR checkout over SSH
          curl # downloading the release source for its AUR checksum
          bubblewrap # isolated Office document previews
          samply
          heaptrack
          wayland-utils
        ];

      # The package (`packages.default`): built from what the build reads of
      # the git tree (the workspace, its vendored crates, the build and
      # package tools, the licence), so a change to the docs or the other
      # tools builds nothing again; with the pinned Rust alone, no rust-src
      # in its sysroot, so no binary names the toolchain (the package
      # refuses one that does).
      rustMinimal = pkgs.rust-bin.stable.${pinned}.minimal;
      skwir = (pkgs.callPackage ./tools/package/nix/package.nix {
        rustPlatform = pkgs.makeRustPlatform {
          cargo = rustMinimal;
          rustc = rustMinimal;
        };
        src = lib.fileset.toSource {
          root = ./.;
          fileset = lib.fileset.unions [
            ./Cargo.toml
            ./Cargo.lock
            ./crates
            ./vendor
            ./tools/build
            ./tools/package
            ./LICENSE
          ];
        };
        # The workspace's, as every package says it.
        inherit ((builtins.fromTOML (builtins.readFile ./Cargo.toml)).workspace.package) version;
        cargoLock = {
          lockFile = ./Cargo.lock;
          # The git sources Zed pins (ADR-064), fetched at the commit the
          # lock file names: no hash to keep beside each.
          allowBuiltinFetchGit = true;
        };
      }).overrideAttrs (package: lib.optionalAttrs (stdenv.hostPlatform.isLinux && stdenv.hostPlatform.isx86_64) {
        # What a start runs, laid out together (ADR-128). Here rather than
        # in package.nix, written to stand in nixpkgs, whose Rust has no
        # lld. nixpkgs' build names the linker in the environment, which
        # only `--config` goes before.
        cargoBuildFlags = package.cargoBuildFlags ++ [
          "--config=target.x86_64-unknown-linux-gnu.linker=\"tools/build/link-ordered\""
        ];
        postPatch = (package.postPatch or "") + ''
          patchShebangs tools/build/link-ordered
        '';
      });
      # Every flag the package has, on or off, and what else differs.
      skwirWith = on: extra: skwir.override (lib.genAttrs skwir.passthru.features (_: on) // extra);
    in {
      devShells.default = pkgs.mkShell {
        inherit buildInputs;
        nativeBuildInputs = nativeBuildInputs ++ devTools;

        LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
        RUST_SRC_PATH = "${rustToolchain}/lib/rustlib/src/rust/library";
        RUST_BACKTRACE = "1";
        GST_PLUGIN_SYSTEM_PATH_1_0 = lib.makeSearchPath "lib/gstreamer-1.0" mediaPlugins;
        # Nixpkgs installs this beside pacman, but makepkg defaults to /etc.
        # Only metadata is generated on the host; package builds use Arch's root.
        MAKEPKG_CONF = lib.optionalString stdenv.hostPlatform.isLinux "${pkgs.pacman}/etc/makepkg.conf";

        # wgpu/winit dlopen these at runtime; make them findable from `cargo run`.
        LD_LIBRARY_PATH = lib.optionalString stdenv.hostPlatform.isLinux (lib.makeLibraryPath linuxRuntimeLibs);

        shellHook = ''
          # Fast linking on Linux via mold, without touching the repo's .cargo/config.
          ${lib.optionalString stdenv.hostPlatform.isLinux ''
            export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="clang"
            export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=-fuse-ld=mold"
          ''}
          # On stderr: what `nix develop --command` prints is a command's
          # answer, which a script may take (gstreamer.py prints a folder).
          echo "skwir dev shell: $(rustc --version) | $(cargo --version)" >&2
        '';
      };

      formatter = pkgs.nixpkgs-fmt;
      # Optional native reader runtime; the default shell keeps its dependency
      # footprint. PDFium is dynamically loaded only by skwir-pdf-worker.
      devShells.pdf = self.devShells.${system}.default.overrideAttrs (_: {
        SKWIR_PDFIUM_LIBRARY = "${pkgs.pdfium}/lib/libpdfium${stdenv.hostPlatform.extensions.sharedLibrary}";
      });
      # skwir and its helpers as nixpkgs would build them (ADR-124,
      # tools/package/nix/package.nix), in the tiers the Linux packages
      # have (ADR-041 amended): the default, every feature that shows with
      # nothing added; `base`, the program and its archives alone;
      # `full`, every flag on and GStreamer's every plugin set.
      packages.default = skwir;
      packages.base = skwirWith false { withArchive = true; };
      # `base` by its name up to 0.9.1, as the Linux package skwir-base was
      # skwir-minimal (issue #35): a configuration naming it still builds.
      packages.minimal = self.packages.${system}.base;
      packages.full = skwirWith true {
        gstPlugins = ps: with ps; [ gst-plugins-base gst-plugins-good gst-plugins-bad gst-plugins-ugly gst-libav ];
      };

      # For running the Windows build's tests under Wine (Phase 5), and
      # making its package on Linux (ADR-074): llvm-rc embeds skwir.exe's
      # icon and gpui's manifest, msitools' wixl makes the installer, and
      # icoutils' wrestool takes the icon back out for it. Wine
      # is not Windows: it answers for the logic (paths, identity, records)
      # and the package's programs and installer, never for the shell's
      # behaviour. Kept out of the default shell, whose closure it would
      # grow by about 1.5 GB.
      #
      # GStreamer's own build for Windows (tools/package/gstreamer.py,
      # ADR-076) comes as an installer of Inno Setup 6.7, a 32-bit program
      # innoextract cannot open: it is installed by a WoW64 Wine
      # (`SKWIR_WINE_WOW64`, named rather than on PATH, where the tests'
      # Wine is) on an Xvfb display of its own, and its libraries stripped
      # of their debug information by MinGW's binutils (llvm-strip refuses
      # its libstdc++).
      devShells.windows = self.devShells.${system}.default.overrideAttrs (old: {
        nativeBuildInputs =
          old.nativeBuildInputs
          ++ lib.optionals stdenv.hostPlatform.isLinux [
            pkgs.wine64Packages.stable
            pkgs.llvmPackages.llvm
            pkgs.msitools
            pkgs.icoutils
            pkgs.xvfb
            pkgs.pkgsCross.mingwW64.buildPackages.binutils-unwrapped
            # flock: the runs sharing the tests' prefix (test-windows.sh).
            pkgs.util-linux
          ];
        SKWIR_LIBARCHIVE_SOURCES = libarchiveSources;
        SKWIR_WINE_WOW64 = lib.optionalString stdenv.hostPlatform.isLinux "${pkgs.wineWow64Packages.stable}/bin";
      });

      # xmac (github.com/Jarred-Sumner/xmac, MIT or Apache-2.0) downloads
      # Apple's macOS SDK from Apple's software-update servers, for building
      # for macOS from Linux (`just macos-sdk`). Run by Bun from the source
      # of the commit pinned here: it talks to Apple's servers only and
      # starts xz, gzip and bzip2.
      packages.xmac = let
        src = pkgs.fetchFromGitHub {
          owner = "Jarred-Sumner";
          repo = "xmac";
          rev = "15a873d4b961b58ae812e6395e6b1636d02f88b5";
          hash = "sha256-KtfWC4x6t9TtQmzabYFjdH+SvSWjfn6u32zfsRFVVxo=";
        };
      in
        pkgs.writeShellApplication {
          name = "xmac";
          runtimeInputs = [pkgs.bun pkgs.xz pkgs.gzip pkgs.bzip2];
          text = ''exec bun ${src}/xmac.ts "$@"'';
        };

      # libdmg-hfsplus, Mozilla's (github.com/mozilla/libdmg-hfsplus,
      # GPL-3.0), which Firefox's macOS disk images are made with on Linux:
      # `hfsplus` fills an HFS+ volume (made by hfsprogs' mkfs.hfsplus) with
      # a folder, its modes and links kept, and `dmg build` compresses it
      # into a disk image (tools/package/macos.sh). Built from the commit
      # pinned here.
      packages.libdmg-hfsplus = stdenv.mkDerivation {
        pname = "libdmg-hfsplus";
        version = "0-unstable-2026-10-14";
        src = pkgs.fetchFromGitHub {
          owner = "mozilla";
          repo = "libdmg-hfsplus";
          rev = "e18579b391950589b9ed16ee630c54ce4319bb29";
          hash = "sha256-fQfGPNBNNRzAzhbfjDdk4rOa5tTA/cHsFo19YBKyzyU=";
        };
        nativeBuildInputs = [pkgs.cmake];
        buildInputs = [pkgs.zlib pkgs.bzip2 pkgs.openssl pkgs.lzfse];
        meta.license = lib.licenses.gpl3Only;
      };

      # For building for macOS from Linux: xmac, its downloads kept in the
      # cache rather than the folder it runs in (its default), and the
      # compiler and linker its wrappers call (`XMAC_CLANG`, `XMAC_LLD`):
      # clang itself, not Nix's wrapper, which adds Linux's flags, and
      # LLVM's Mach-O linker. Named, not on PATH, so Linux's builds keep
      # theirs. Kept out of the default shell, which needs no Bun.
      devShells.macos = self.devShells.${system}.default.overrideAttrs (old: {
        XMAC_CLANG = "${pkgs.llvmPackages.clang-unwrapped}/bin/clang";
        XMAC_LLD = "${pkgs.lld}/bin/ld64.lld";
        SKWIR_LIBARCHIVE_SOURCES = libarchiveSources;
        # What tools/package/macos.sh also needs: llvm-ar and llvm-otool,
        # rsvg-convert for the icon, rcodesign to sign the bundle ad hoc,
        # mkfs.hfsplus and libdmg-hfsplus for the disk image, and xar,
        # pbzx and cpio to open GStreamer's packages (ADR-076).
        nativeBuildInputs =
          old.nativeBuildInputs
          ++ [
            self.packages.${system}.xmac
            self.packages.${system}.libdmg-hfsplus
            pkgs.llvmPackages.llvm
            pkgs.librsvg
            pkgs.rcodesign
            pkgs.hfsprogs
            pkgs.xar
            pkgs.pbzx
            pkgs.cpio
          ];
        shellHook =
          old.shellHook
          + ''
            export XMAC_CACHE_DIR="''${XMAC_CACHE_DIR:-$HOME/.cache/xmac}"
          '';
      });

      # The Home Manager module (`programs.skwir`), without building skwir:
      # the merge of mutable settings run on a file as skwir writes it
      # (what is declared wins, the rest stays, a second activation changes
      # nothing, a new file is its owner's alone); read-only settings linked
      # as the merger writes them; the settings checked by the skwir
      # installed, here one that refuses "sepia", failing the build; and
      # skwir as other programs' file chooser and default for folders
      # (ADR-140, ADR-141), beside what the user declares there.
      checks = lib.optionalAttrs stdenv.hostPlatform.isLinux {
        home-manager = let
          homeWith = extra: skwir:
            (home-manager.lib.homeManagerConfiguration {
              inherit pkgs;
              modules = [
                self.homeManagerModules.default
                {
                  home = {
                    username = "someone";
                    homeDirectory = "/home/someone";
                    stateVersion = "25.11";
                  };
                  programs.skwir = {enable = true;} // skwir;
                }
                extra
              ];
            })
            .config;
          home = homeWith {};
          # A skwir standing in, holding what the packages install for the
          # portal (ADR-141).
          portalOnly = pkgs.runCommand "skwir-portal-files" {} ''
            install -Dm644 ${./tools/package/linux/skwir.portal} $out/share/xdg-desktop-portal/portals/skwir.portal
            install -Dm644 ${./tools/package/linux/org.freedesktop.impl.portal.desktop.skwir.service} $out/share/dbus-1/services/org.freedesktop.impl.portal.desktop.skwir.service
          '';
          # Skwir the file chooser for Hyprland beside another portal named
          # for the rest, and the default for folders before another.
          desktop =
            homeWith {
              xdg.portal = {
                enable = true;
                extraPortals = [pkgs.xdg-desktop-portal-gtk];
                config.hyprland.default = ["hyprland" "gtk"];
              };
              xdg.mimeApps = {
                enable = true;
                defaultApplications."inode/directory" = ["org.example.Files.desktop"];
              };
            } {
              package = portalOnly;
              fileChooser = {
                enable = true;
                desktops = ["hyprland"];
              };
              defaultFileManager = true;
            };
          portalsConf = desktop.xdg.configFile."xdg-desktop-portal/hyprland-portals.conf".text;
          mimeApps = desktop.xdg.configFile."mimeapps.list".source;
          declared = {
            core.startup = "last";
            ui.theme = "dark";
            plugins.control.enabled = true;
          };
          mutable = home {
            package = null;
            mutableSettings = true;
            settings = declared;
          };
          linked = home {
            package = null;
            settings = declared;
          };
          refusing = pkgs.writeShellApplication {
            name = "skwir";
            runtimeInputs = [pkgs.jaq pkgs.gnugrep];
            text = ''
              file="$(printf '%s' "$3" | jaq -r .file)"
              if grep -q sepia "$file"; then
                echo "ui.theme: choose one of auto, light, dark" >&2
                exit 1
              fi
            '';
          };
          checked = theme:
            (home {
              package = refusing;
              settings.ui.theme = theme;
            })
            .xdg
            .configFile
            ."skwir/settings.toml"
            .source;
          merge = pkgs.writeText "skwir-settings-merge" mutable.home.activation.skwirSettings.data;
          refused = pkgs.testers.testBuildFailure (checked "sepia");
        in
          pkgs.runCommand "skwir-home-manager-check" {nativeBuildInputs = [pkgs.jaq];} ''
            errorEcho() { echo "$@" >&2; }
            export -f errorEcho
            config=$TMPDIR/home/.config/skwir
            sed "s|/home/someone|$TMPDIR/home|g" ${merge} > merge.sh
            settled() { jaq --from toml -c "$1" "$config/settings.toml"; }

            # Made where there is none, for its owner alone.
            bash -eu merge.sh
            [ "$(stat -c %a "$config/settings.toml")" = 600 ]
            [ "$(settled .ui.theme)" = '"dark"' ]

            # As skwir writes it: declared values win, the rest stays.
            printf '%s\n' '[core]' 'last_location = "/example/folder"' \
              '[ui]' 'theme = "light"' 'date_format = "iso"' \
              > "$config/settings.toml"
            bash -eu merge.sh
            [ "$(settled .ui.theme)" = '"dark"' ]
            [ "$(settled .core.startup)" = '"last"' ]
            [ "$(settled .plugins.control.enabled)" = true ]
            [ "$(settled .ui.date_format)" = '"iso"' ]
            [ "$(settled .core.last_location)" = '"/example/folder"' ]

            # Again, nothing changes.
            cp "$config/settings.toml" once.toml
            bash -eu merge.sh
            cmp once.toml "$config/settings.toml"

            # Read-only: linked as the merger would write it, and a writable
            # file left as declared gives way to the link.
            [ "$(jaq --from toml -c .ui.theme ${linked.xdg.configFile."skwir/settings.toml".source})" = '"dark"' ]
            [ -n ${lib.escapeShellArg linked.home.activation.skwirSettingsCleanup.data} ]

            # Checked by the skwir installed: what it refuses fails the build.
            [ "$(jaq --from toml -c .ui.theme ${checked "light"})" = '"light"' ]
            grep -q "choose one of auto, light, dark" ${refused}/testBuildFailure.log

            # Other programs' dialogs and folders (ADR-140, ADR-141): skwir
            # named for the file chooser in the desktop's file, beside the
            # rest declared; its back end linked where the portal and the
            # bus look; skwir first for folders.
            grep -qx 'org.freedesktop.impl.portal.FileChooser=skwir' ${pkgs.writeText "portals.conf" portalsConf}
            grep -qx 'default=hyprland;gtk' ${pkgs.writeText "portals.conf" portalsConf}
            [ -s ${desktop.xdg.dataFile."xdg-desktop-portal/portals/skwir.portal".source} ]
            grep -q '^Exec=.*skwir --portal' ${desktop.xdg.dataFile."dbus-1/services/org.freedesktop.impl.portal.desktop.skwir.service".source}
            grep -qx 'inode/directory=org.skwir.skwir.desktop;org.example.Files.desktop' ${mimeApps}
            touch $out
          '';
      };
    });
}
