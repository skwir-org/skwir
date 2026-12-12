"""The Linux packages are the ones tools/package/packages lists (ADR-041,
amended 2026-11-28), in each format that makes them: Debian's and Fedora's
(crates/skwir/Cargo.toml's metadata, the `skwir` tier its base) and the
AUR's release PKGBUILD (skwir-git's and skwir-bin's follow it,
test_pkgbuilds.py). Each package installs the programs the table gives it,
and depends on the packages of skwir's the table says, no more; the tiers
on their tier's packages."""

from pathlib import Path
import re
import subprocess
import sys
import tomllib
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/package"))
import packages  # noqa: E402

PKGBUILD = ROOT / "tools/package/aur/PKGBUILD"


def listed(name):
    text = (ROOT / "tools/package" / name).read_text()
    return {line.strip() for line in text.splitlines() if line.strip() and not line.startswith("#")}


def ours(names):
    """Of the packages named, skwir's."""
    return {name for name in names if name in packages.names()}


def relation(text):
    """The package names a Debian relation field gives (`a, b (>= 1)`, or
    a list of them), each once."""
    return list(dict.fromkeys(item.split()[0] for item in relation_items(text) if item != "$auto"))


def relation_items(text):
    """A Debian relation field's items, as written (`b (>= 1)`): a string
    of them, or a list (cargo-deb takes both)."""
    text = ", ".join(text) if isinstance(text, list) else text
    return [item.strip() for item in text.split(",") if item.strip()]


def workspace_version():
    return tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]


def metadata(key):
    """{package: its config} of a format in Cargo.toml's metadata: the
    base by its name (the crate's), each variant by its key."""
    package = tomllib.loads((ROOT / "crates/skwir/Cargo.toml").read_text())["package"]
    config = package["metadata"][key]
    out = {config.get("name", package["name"]): config}
    for key_, variant in config.get("variants", {}).items():
        out[key_] = variant
    return out


def programs_of(assets):
    """The programs among assets, by the build's file they come from."""
    found = []
    for asset in assets:
        source = asset[0] if isinstance(asset, list) else asset.get("source", "")
        if match := re.fullmatch(r"target/release/(skwir(?:-[a-z]+)*)", source):
            found.append(match[1])
    return found


def bash(script):
    return subprocess.run(["bash", "-c", f'. "$1" && {script}', "_", str(PKGBUILD)],
                          check=True, capture_output=True, text=True).stdout


class Table(unittest.TestCase):
    def test_every_program_is_in_one_package(self):
        self.assertEqual(set(packages.programs()), listed("programs"))

    def test_a_package_needs_only_packages_of_the_table(self):
        for name in packages.names():
            with self.subTest(name):
                self.assertLessEqual(set(packages.needs(name)), set(packages.names()))

    def test_the_tiers_grow(self):
        base = set(packages.holds(packages.CORE))
        default = set(packages.holds("skwir"))
        full = set(packages.holds("skwir-full"))
        self.assertLess(base, default)
        self.assertLess(default, full)
        self.assertEqual(full, set(packages.programs()), "the full tier holds every program")


class Formats(unittest.TestCase):
    def check(self, format, made, programs, depends):
        """`made`: the package names of `format` (deb, rpm, arch);
        `programs(name)` and `depends(name)` its programs and relations for
        one. A merged package made again holds nothing and needs the one
        that holds its files now."""
        self.assertEqual(sorted(made), sorted(packages.made(format)))
        held = packages.packages()
        for name in packages.made(format):
            with self.subTest(package=name):
                self.assertEqual(sorted(programs(name)), sorted(held.get(name, [])), "programs")
                self.assertEqual(ours(depends(name)), set(packages.needs(name)), "skwir's packages it needs")

    def test_debian(self):
        made = metadata("deb")
        for key, config in made.items():
            self.assertEqual(config.get("name", key), key, "a variant is named by its key")
        self.check("deb", made, lambda n: programs_of(made[n]["assets"]), lambda n: relation(made[n]["depends"]))

    def test_rpm(self):
        made = metadata("generate-rpm")
        for key, config in made.items():
            self.assertEqual(config.get("name", key), key, "a variant is named by its key")
        base = made["skwir"]
        self.check("rpm", made, lambda n: programs_of(made[n]["assets"]),
                   lambda n: made[n].get("requires", base["requires"]))

    def test_arch(self):
        names = bash('printf "%s\\n" "${pkgname[@]}"').split()
        self.assertEqual(names, packages.made("arch"), "in the table's order")

        def programs(name):
            body = bash(f"declare -f package_{name}")
            found = re.findall(r"target/dist/(skwir(?:-[a-z]+)*)\b", body)
            for loop in re.findall(r"for program in ([^;\n]*);", body):
                found += loop.split()
            return found

        self.check("arch", names, programs, self.arch_depends)

    def arch_depends(self, name):
        """A package's depends, as its function sets them, read from its
        text (running it would install files): their names."""
        return [re.split(r"[<>=]", word)[0] for word in self.arch_array(name, "depends")]

    def test_skwir_s_packages_ask_each_other_at_this_version(self):
        # A package of skwir's asks the others it needs at its own version
        # (ADR-041, amended 2026-12-01), so a partial update never mixes
        # two builds: Debian's the version and the revision deb.sh gives
        # (Ubuntu's adding to it), Fedora's the version and the release,
        # Arch's `$pkgver`. Debian's and Fedora's are written at the
        # version bump, the workspace's. A merged package made again asks
        # its holder from below alone (ADR-041, amended 2026-12-07): it
        # holds nothing to mix, and the one a system keeps once it is no
        # longer made must let every later holder in.
        version = workspace_version()
        # `packages.py pin` writes it, and changes nothing more.
        text = packages.METADATA.read_text()
        self.assertEqual(packages.pinned(text, version), text, "run tools/package/packages.py pin")
        self.assertEqual(packages.pinned(packages.pinned(text, "9.9.9"), version), text)
        revision = re.search(r"^revision=(\d+)$", (ROOT / "tools/package/deb.sh").read_text(), re.M)[1]
        ours = set(packages.names()) | set(packages.merged())
        for name, config in metadata("deb").items():
            with self.subTest(format="deb", package=name):
                for needed in ours & set(relation(config["depends"])):
                    asked = [item for item in relation_items(config["depends"])
                             if item.split()[0] == needed]
                    below = [f"{needed} (>= {version}-{revision})"]
                    self.assertEqual(asked, below if name in packages.merged()
                                     else [*below, f"{needed} (<< {version}-{revision}.~)"])
        rpm = metadata("generate-rpm")
        for name, config in rpm.items():
            requires = config.get("requires", rpm["skwir"]["requires"])
            release = config.get("release", rpm["skwir"].get("release", "1"))
            with self.subTest(format="rpm", package=name):
                for needed in ours & set(requires):
                    self.assertEqual(requires[needed], f"= {version}-{release}", needed)
        for name in packages.made("arch"):
            with self.subTest(format="arch", package=name):
                for word in self.arch_array(name, "depends"):
                    if re.split(r"[<>=]", word)[0] in ours:
                        self.assertRegex(word, r"^[a-z-]+>=\$pkgver$" if name in packages.merged()
                                         else r"^[a-z-]+=\$pkgver$")

    def arch_array(self, name, key):
        """A package's array `key`, as its function sets it."""
        body = bash(f"declare -f package_{name}")
        match = re.search(rf"\b{key}=\(([^)]*)\)", body)
        return [word.strip("'\"") for word in match[1].split()] if match else []

    def test_a_merged_package_is_updated_away(self):
        # A package merged into another, or renamed (the table's `merged`):
        # the other breaks and replaces (Debian), obsoletes and provides
        # (Fedora) or conflicts with and replaces (Arch) its versions before
        # the merge, in each format that had it; Debian's and Arch's make it
        # again, empty, in the section Debian's has for what is left from
        # an update (oldlibs, from which apt moves the mark of installed by
        # hand to what it brings, so removing it leaves skwir).
        deb, rpm = metadata("deb"), metadata("generate-rpm")
        version = workspace_version()
        self.assertTrue(packages.merged())
        for name, (into, since, formats) in packages.merged().items():
            with self.subTest(package=name):
                if "deb" in formats:
                    for field in ("breaks", "replaces"):
                        self.assertIn(f"{name} (<< {since}~)", relation_items(deb[into][field]), field)
                    self.assertEqual(deb[name].get("section"), "oldlibs")
                    self.assertEqual(deb[name]["assets"], [])
                    if into == packages.CORE:
                        # Installed by its name since, its holder is
                        # automatic: the description says to keep it.
                        self.assertIn(f"sudo apt-mark manual {into}", deb[name]["extended-description"])
                if "rpm" in formats:
                    self.assertEqual(rpm[into].get("obsoletes", {}).get(name), f"< {since}")
                    # Its name still installs the other, at this version.
                    release = rpm[into].get("release", rpm["skwir"].get("release", "1"))
                    self.assertEqual(rpm[into].get("provides", {}).get(name), f"= {version}-{release}")
                self.assertNotIn(name, rpm, "Fedora's obsoletes it, which dnf's upgrade applies")
                if "arch" in formats:
                    # Replaced below that version alone, as conflicted: a
                    # repository built from the base holds the empty one.
                    for field in ("conflicts", "replaces"):
                        self.assertIn(f"{name}<{since}", self.arch_array(into, field), field)
                    # Only its licence, which the check below asks of each.
                    body = bash(f"declare -f package_{name}")
                    self.assertNotIn("install ", body, "holds nothing but its licence")
                else:
                    self.assertNotIn(name, packages.made("arch"))
        # What a merged package's other names: none but those the table
        # merges into it.
        for into in {into for into, _, _ in packages.merged().values()}:
            with self.subTest(package=into):
                def merged(format, into=into):
                    return {name for name, (other, _, _) in packages.merged(format).items() if other == into}

                def below(format, into=into):
                    return {f"{name}<{since}" for name, (other, since, _) in packages.merged(format).items()
                            if other == into}
                named = {item.split()[0] for field in ("breaks", "replaces")
                         for item in relation_items(deb[into].get(field, ""))} - {"skwir"}
                self.assertEqual(named, merged("deb"))
                self.assertEqual(set(rpm[into].get("obsoletes", {})), merged("rpm"))
                self.assertEqual(set(rpm[into].get("provides", {})), merged("rpm"))
                self.assertEqual(set(self.arch_array(into, "conflicts")), below("arch"))
                self.assertEqual(set(self.arch_array(into, "replaces")), below("arch"))

    def test_a_merged_package_s_note_is_said_below_its_version_alone(self):
        # An AUR package's install script that speaks as a merged package
        # is updated (skwir-minimal's, to keep skwir-base) speaks on the
        # update from a version that had its files, and on none after:
        # the version it asks below is the table's (try.sh's update checks
        # both sides of it).
        aur = ROOT / "tools/package/aur"
        scripts = {"arch": ["{}.install", "skwir-git/{}-git.install"], "bin": ["skwir-bin/{}-bin.install"]}
        found = 0
        for name, (_, since, formats) in packages.merged().items():
            for format in set(formats) & set(scripts):
                for place in scripts[format]:
                    script = aur / place.format(name)
                    if not script.exists():
                        continue
                    found += 1
                    with self.subTest(script=place.format(name)):
                        asked = re.findall(r'vercmp "\$2" (\S+)\)', script.read_text())
                        self.assertEqual(asked, [since], "post_upgrade speaks below the table's version alone")
        self.assertTrue(found, "skwir-minimal's install scripts")

    def test_every_install_script_is_a_merged_package_s(self):
        # try.sh asks the table since which version a package whose
        # install script speaks was merged (`packages.py since`), and the
        # test above holds each merged package's script to that version:
        # a script of a package the table merges not would stop try.sh's
        # update at the table's usage, and be held to nothing here.
        aur = ROOT / "tools/package/aur"
        places = {"": "{}.install", "skwir-git": "{}-git.install", "skwir-bin": "{}-bin.install"}
        names = {(folder, place.format(name)) for name in packages.merged() for folder, place in places.items()}
        scripts = sorted(aur.rglob("*.install"))
        self.assertTrue(scripts, "skwir-minimal's install scripts")
        for script in scripts:
            folder = script.parent.relative_to(aur).as_posix()
            with self.subTest(script=script.relative_to(aur).as_posix()):
                self.assertIn((folder if folder != "." else "", script.name), names,
                              "an install script of a package the table merges, where its PKGBUILD is")

    def test_since_says_a_package_merged_not_apart_from_its_own_failures(self):
        # try.sh tells a package the table merges not (status 3) from
        # packages.py failing on its own (1: a table it cannot read), and
        # shows what it said either way.
        def since(name):
            return subprocess.run([sys.executable, str(ROOT / "tools/package/packages.py"), "since", name],
                                  capture_output=True, text=True, check=False)
        merged = since("skwir-minimal")
        self.assertEqual((merged.returncode, merged.stdout.strip()), (0, packages.merged()["skwir-minimal"][1]))
        core = since(packages.CORE)
        self.assertEqual(core.returncode, packages.NOT_MERGED)
        self.assertNotEqual(packages.NOT_MERGED, 1, "apart from sys.exit with words, and a traceback")
        self.assertIn(f"no package {packages.CORE} merged", core.stderr)
        self.assertEqual(core.stdout, "")

    def test_the_packages_that_took_skwir_s_files_update_it(self):
        # Those holding a file skwir's own held before the split break that
        # skwir in Debian's and conflict with it in Fedora's, up to the same
        # version: installing one beside it updates skwir in the same
        # transaction, rather than failing on the file both hold.
        deb = metadata("deb")
        broken = {}
        for name, config in deb.items():
            for item in config.get("breaks", "").split(","):
                if match := re.fullmatch(r"\s*skwir \(<< (\S+)~\)\s*", item):
                    broken[name] = match[1]
        conflicting = {name: config["conflicts"]["skwir"]
                       for name, config in metadata("generate-rpm").items()
                       if "skwir" in config.get("conflicts", {})}
        self.assertIn(packages.CORE, broken, "the program moved")
        self.assertEqual(conflicting, {name: f"< {version}" for name, version in broken.items()})
        for name, version in broken.items():
            with self.subTest(name):
                self.assertIn(f"skwir (<< {version}~)", relation_items(deb[name]["replaces"]))

    def test_each_arch_package_keeps_its_licences_by_its_name(self):
        for name in packages.made("arch"):
            with self.subTest(name):
                self.assertIn(f"_licences {name}\n", bash(f"declare -f package_{name}"))

    def test_each_build_says_its_helpers_are_packaged(self):
        for script in ("tools/package/deb.sh", "tools/package/rpm.sh"):
            with self.subTest(script):
                text = (ROOT / script).read_text()
                self.assertLess(text.index("export SKWIR_PACKAGES=linux"), text.index("cargo build"))
        self.assertIn("export SKWIR_PACKAGES=linux;", bash("declare -f build"))
        # skwir-git's packages take its suffix, which the words name.
        git = ROOT / "tools/package/aur/skwir-git/PKGBUILD"
        built = subprocess.run(["bash", "-c", '. "$1" && declare -f build', "_", str(git)],
                               check=True, capture_output=True, text=True).stdout
        self.assertIn("export SKWIR_PACKAGES=linux-git;", built)
        self.assertIn('env.SKWIR_PACKAGES = "nix";', (ROOT / "tools/package/nix/package.nix").read_text())

    def test_pdfium_is_where_the_pdf_helper_is(self):
        holder = packages.programs()["skwir-pdf-worker"][0]
        for key in ("deb", "generate-rpm"):
            for name, config in metadata(key).items():
                with self.subTest(format=key, package=name):
                    carries = any("libpdfium" in str(asset) for asset in config["assets"])
                    self.assertEqual(carries, name == holder)
        for name in packages.names():
            with self.subTest(format="arch", package=name):
                self.assertEqual("libpdfium.so" in bash(f"declare -f package_{name}"), name == holder)


if __name__ == "__main__":
    unittest.main()
