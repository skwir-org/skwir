#!/usr/bin/env python3
"""Stage the shared program list, then let linuxdeploy resolve ELF dependencies.

Use relative RPATHs rather than LD_LIBRARY_PATH: the latter would affect
host programs Skwir launches. Libraries loaded without a DT_NEEDED edge
(PDFium, Vulkan, GStreamer plugins) are explicit inputs.
"""

import os
import fnmatch
import json
import re
import pathlib
import shutil
import subprocess

ROOT = pathlib.Path.cwd()
APP = pathlib.Path("/build/AppDir")
TOOLS = ROOT / "tools/package"
# The architecture built for (ADR-171): x86-64, as the root is, or arm64,
# cross-built there, whose libraries are Debian's multiarch ones beside
# the root's own. Nothing of arm64 runs here: no ldd, no linuxdeploy.
ARCH = os.environ.get("SKWIR_ARCH", "x86_64")
DEBIAN_ARCH, MULTIARCH = {"x86_64": ("amd64", "x86_64-linux-gnu"),
                          "aarch64": ("arm64", "aarch64-linux-gnu")}[ARCH]

# These interfaces must match the host's display/audio drivers and their
# modules. libc's own libraries are discovered from its package below.
# Fontconfig and FreeType are the host's too (ADR-052, amended 2026-12-14):
# the system's font configuration and caches are of its own fontconfig's
# version, which an older one cannot read (a first start would scan every
# font folder again), and every program there reads fonts through them.
HOST_ABI = ("libEGL.so.*", "libGL.so.*", "libGLX.so.*", "libGLdispatch.so.*",
            "libOpenGL.so.*", "libdrm*.so.*", "libgbm.so.*", "libnvidia-*",
            "libvulkan_*.so*", "libasound.so.*", "libstdc++.so.*", "libgcc_s.so.*",
            "libX11.so.*", "libX11-xcb.so.*", "libxcb.so.*", "libwayland-client.so.*",
            "libfontconfig.so.*", "libfreetype.so.*")


def elf(path):
    if not path.is_file() or path.is_symlink():
        return False
    with path.open("rb") as stream:
        return stream.read(4) == b"\x7fELF"


def libraries():
    """The full linked closure, except the host ABI boundary.

    linuxdeploy's generic desktop exclusions also omit optional libraries
    such as JACK and USB. Resolve from the ELFs, rather than adding an
    exception whenever a codec introduces another dependency.
    """
    libc = {pathlib.Path(p).resolve() for p in subprocess.check_output(
        ["dpkg-query", "-L", f"libc6:{DEBIAN_ARCH}"], text=True).splitlines() if ".so" in p}
    found = set()
    for path in APP.rglob("*"):
        if not elf(path):
            continue
        if ARCH != "x86_64":
            for library in linked_closure(path):
                if library not in libc and not any(fnmatch.fnmatch(library.name, p) for p in HOST_ABI):
                    found.add(library)
            continue
        linked = subprocess.check_output(["ldd", str(path)], text=True)
        assert "not found" not in linked, (path, linked)
        for line in linked.splitlines():
            name = line.split("=>")[-1].strip().rsplit(" (", 1)[0]
            if not name.startswith("/"):
                continue
            library = pathlib.Path(name).resolve()
            if library not in libc and not any(fnmatch.fnmatch(library.name, p) for p in HOST_ABI):
                found.add(library)
    return found


def dynamic(path):
    """What an ELF's dynamic section names: the libraries it needs, and
    where it says to look (RUNPATH, else RPATH), `$ORIGIN` its folder. Read
    by readelf, which reads any architecture's."""
    needed, paths = [], []
    for line in subprocess.check_output(["readelf", "-dW", str(path)], text=True,
                                        env=dict(os.environ, LC_ALL="C")).splitlines():
        kind = re.search(r"\((NEEDED|RUNPATH|RPATH)\)[^\[]*\[(.*)\]", line)
        if not kind:
            continue
        if kind.group(1) == "NEEDED":
            needed.append(kind.group(2))
        else:
            paths += [entry.replace("$ORIGIN", str(path.parent)) for entry in kind.group(2).split(":")]
    return needed, paths


def search_path():
    """Where the loader of the architecture built for looks after an ELF's
    own paths: what ld.so.conf names (the prefixes built here put theirs
    first), then the architecture's multiarch folders."""
    folders = []
    for conf in sorted(pathlib.Path("/etc/ld.so.conf.d").glob("*.conf")):
        folders += [line.strip() for line in conf.read_text().splitlines()
                    if line.strip() and not line.startswith(("#", "include"))]
    return folders + [f"/lib/{MULTIARCH}", f"/usr/lib/{MULTIARCH}", "/lib", "/usr/lib"]


def linked_closure(path):
    """Every library `path` links, as the loader of its architecture would
    find them, resolved: what `ldd` says of an ELF it cannot run."""
    machine = elf_machine(path)
    found, todo, system = {}, [path], search_path()
    while todo:
        needed, own = dynamic(todo.pop())
        for name in needed:
            if name in found:
                continue
            library = next((pathlib.Path(folder) / name for folder in own + system
                            if (pathlib.Path(folder) / name).exists()
                            and elf_machine(pathlib.Path(folder) / name) == machine), None)
            assert library is not None, (path, name, "not found")
            found[name] = library.resolve()
            todo.append(found[name])
    return set(found.values())


def elf_machine(path):
    """An ELF's machine (e_machine): x86-64's and arm64's libraries of one
    name sit side by side, and only its own architecture's is linked."""
    with path.open("rb") as stream:
        return stream.read(20)[18:20]


def copy(source, dest):
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(source, dest)


def main():
    if APP.exists():
        shutil.rmtree(APP)
    helpers = APP / "usr/lib/skwir"
    left_out = {line for line in (TOOLS / "appimage/left-out").read_text().splitlines()
                if line and not line.startswith("#")}
    programs = (TOOLS / "programs").read_text().splitlines()
    for program in (program for program in programs if program not in left_out):
        dest = APP / "usr/bin" if program == "skwir" else helpers
        copy(pathlib.Path(os.environ.get("SKWIR_DIST") or pathlib.Path(os.environ["CARGO_TARGET_DIR"]) / "dist")
             / program, dest / program)
    copy(ROOT / "target/pdfium/libpdfium.so", helpers / "libpdfium.so")
    # The desktop entry and the metainfo in every language translated
    # (ADR-139), in usr/share/applications and usr/share/metainfo.
    subprocess.run(["sh", str(TOOLS / "linux/l10n.sh"), "merge", str(APP / "usr/share")], check=True)
    copy(ROOT / "crates/ui/assets/org.skwir.skwir.svg", APP / "usr/share/icons/hicolor/scalable/apps/org.skwir.skwir.svg")
    # The portal's back end (ADR-141), for a package made of the tarball
    # (skwir-bin) to install: an AppImage installs nothing.
    copy(TOOLS / "linux/skwir.portal", APP / "usr/share/xdg-desktop-portal/portals/skwir.portal")
    service = "org.freedesktop.impl.portal.desktop.skwir.service"
    copy(TOOLS / "linux" / service, APP / "usr/share/dbus-1/services" / service)
    # Skwir's own fonts, read when they are drawn (ADR-118).
    shutil.copytree(ROOT / "target/fonts/fonts", APP / "usr/share/skwir/fonts")
    # How the copy came (ADR-142): the tarball of the same tree says its own
    # (build.sh).
    copy(TOOLS / "channel/appimage", APP / "usr/share/skwir/channel")
    # This marker identifies the private, read-only runtime to sandboxes.
    copy(TOOLS / "appimage/runtime", APP / "usr/share/skwir/appimage-runtime")
    licences = APP / "usr/share/licenses/skwir"
    copy(ROOT / "LICENSE", licences / "LICENSE")
    shutil.copytree(ROOT / "target/pdfium/licenses", licences, dirs_exist_ok=True)
    shutil.copytree(ROOT / "target/fonts/licenses", licences, dirs_exist_ok=True)
    # The notices of Debian's packages, which together cover every program
    # here; arch/ holds Arch's own. skwird's are its archive's, which the
    # tarball puts beside skwird (build.sh); the AppImage carries none.
    shutil.copytree(TOOLS / "notices", licences / "crates", ignore=shutil.ignore_patterns("arch"))
    shutil.copytree(TOOLS / "licenses", licences / "readers")
    for notice in pathlib.Path("/inputs").glob("runtime*"):
        if notice.name not in ("runtime-x86_64", "runtime-aarch64"):
            copy(notice, licences / "appimage" / notice.name)
    # Include the distribution's copyright texts for bundled native
    # libraries and their referenced common licences (including codecs).
    for copyright_file in pathlib.Path("/usr/share/doc").glob("*/copyright"):
        copy(copyright_file, licences / "ubuntu" / copyright_file.parent.name / "copyright")
    shutil.copytree("/usr/share/common-licenses", licences / "common-licenses")
    packages = subprocess.check_output([
        "dpkg-query", "-W", "-f=${binary:Package}\t${Version}\t${source:Package}\t${source:Version}\n",
    ], text=True)
    (licences / "ubuntu-packages.tsv").write_text(packages)

    multiarch = pathlib.Path("/usr/lib") / MULTIARCH
    # The plugins built here alone (gstreamer.py), never the distribution's:
    # one version throughout, and no old plugin beside one upstream renamed
    # (1.28's videoconvertscale replaced two of 1.20's).
    runtime = pathlib.Path("/opt/skwir-gstreamer")
    shutil.copytree(runtime / "lib/gstreamer-1.0", helpers / "gstreamer-1.0", symlinks=False, dirs_exist_ok=True)
    copy(runtime / "libexec/gstreamer-1.0/gst-plugin-scanner", helpers / "gst-plugin-scanner")
    inputs = json.loads((TOOLS / "appimage/downloads.json").read_text())
    for name in inputs:
        if name.startswith(("gstreamer-", "gst-plugins-", "gst-libav-", "orc-", "pulseaudio-", "libva-",
                            "libheif-", "libde265-")) \
                and name.endswith((".tar.xz", ".tar.bz2", ".tar.gz")):
            # Exact unmodified sources, including their copyright and
            # licence notices, travel with the native components built here
            # (gstreamer.py's, heif.py's).
            part = next((p for p in ("pulseaudio", "libva", "libheif", "libde265") if name.startswith(p + "-")),
                        "gstreamer")
            copy(pathlib.Path("/inputs") / name, licences / part / name)
    deploy = "/opt/linuxdeploy/squashfs-root/AppRun"
    # Vulkan's loader is opened, never linked (gpui's fontconfig is opened
    # too, but the host's: HOST_ABI).
    linked = libraries() | {(multiarch / "libvulkan.so.1").resolve()}
    # Explicit --library inputs still obey linuxdeploy's exclusion list.
    # Stage our resolved closure ourselves, including each ELF's SONAME.
    for library in sorted(linked):
        copy(library, APP / "usr/lib" / library.name)
        soname = subprocess.check_output(["patchelf", "--print-soname", str(library)], text=True).strip()
        if soname and soname != library.name:
            alias = APP / "usr/lib" / soname
            if alias.is_symlink():
                assert os.readlink(alias) == library.name, (alias, library)
            else:
                alias.symlink_to(library.name)
    desktop = APP / "usr/share/applications/org.skwir.skwir.desktop"
    icon = APP / "usr/share/icons/hicolor/scalable/apps/org.skwir.skwir.svg"
    if ARCH == "x86_64":
        subprocess.run([deploy, "--appdir", str(APP), "--desktop-file", str(desktop),
                        "--icon-file", str(icon)], check=True)
    else:
        # What linuxdeploy, which runs what it deploys, gives an AppDir
        # beside the closure staged above: the entry and the icon at its
        # top, and .DirIcon, the picture a file manager shows for it.
        # (Its AppRun is replaced by build.sh's.)
        copy(desktop, APP / desktop.name)
        copy(icon, APP / icon.name)
        (APP / ".DirIcon").symlink_to(icon.name)
    # linuxdeploy processes all ELFs already in the AppDir, including the
    # plugins and helpers. Give every ELF its own relative RUNPATH, rather
    # than an inherited RPATH that could force our older libraries on a
    # host graphics driver. The system retains its libc and drivers.
    lib = APP / "usr/lib"
    for path in APP.rglob("*"):
        if not elf(path):
            continue
        relative = os.path.relpath(lib, path.parent)
        subprocess.run(["patchelf", "--set-rpath", f"$ORIGIN:$ORIGIN/{relative}", str(path)], check=True)
    # The media helper finds the plugins and the scanner beside it, and
    # configures GStreamer for itself alone (its `carried_gstreamer`).


if __name__ == "__main__":
    main()
