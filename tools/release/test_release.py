"""Run the public release CLI against real Git repositories and fake just/gh."""

import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("release.py")
AUR_SCRIPT = SCRIPT.with_name("aur.py")
TRY_SCRIPT = SCRIPT.parent.parent / "package/try.sh"
REPOSITORY_SCRIPT = SCRIPT.parent.parent / "package/repository.py"
PACKAGES_SCRIPT = SCRIPT.parent.parent / "package/packages.py"
AUR_BASES = ("skwir", "skwir-bin", "skwir-git")
# The gate, in the order release-check runs it (ADR-053, amended
# 2026-12-07): the first group, needing no build; the likeliest to fail;
# the long and steady.
FIRST = ["lint-text", "deny", "notices-check", "release-tools-check"]
# What release-build runs again where a stamp spares it the gate.
AGAIN = [["deny"]]
GATE = FIRST + ["build-release", "smoke", "a11y-check", "frames-check",
                "clippy-all", "check-cross", "test-all", "test-windows", "poppler-check",
                "mupdf-check", "djvu-check", "bench-check"]
# Then the patches from earlier releases and update.json (ADR-169), the
# fake recording it without its paths.
PACKAGES = [["package-appimage"], ["package-appimage", "aarch64"], ["package-try", "debian"],
            ["package-try", "ubuntu"], ["package-try", "fedora"], ["package-try", "arch"], ["package-windows"],
            ["package-macos"], ["update-patches"], ["update-patches"]]
# What a build ran, as its manifest times it: its checks, then each package,
# then each architecture's patches (ADR-171).
PACKAGED = [" ".join(c) for c in PACKAGES[:-2]] + ["update-patches", "update-patches aarch64"]
# What a build ran before the gate's record (manifest schema 1).
GATE_BEFORE = ["lint-all", "deny", "notices-check", "test-all", "test-windows", "smoke", "a11y-check",
               "frames-check", "poppler-check", "mupdf-check", "djvu-check", "bench-check",
               "release-tools-check"]

# Fakes execute in subprocesses, so tests cover arguments, environment and files.
FAKE_JUST = r'''#!/usr/bin/env python3
import gzip, hashlib, io, json, os, pathlib, sys, tarfile
args = sys.argv[1:]
PROGRAM = b'synthetic skwir 1.2.3'
def tar_of(files):
    """A tar of `files` (name, bytes), in order, the same bytes each time."""
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode='w') as tar:
        for name, bytes_ in files:
            info = tarfile.TarInfo(name)
            info.size = len(bytes_)
            tar.addfile(info, io.BytesIO(bytes_))
    return data.getvalue()
# The tarball, the same bytes as the fake curl serves for it.
TARBALL = gzip.compress(tar_of([('skwir-1.2.3-linux-x86_64/usr/bin/skwir', PROGRAM)]), mtime=0)
TARBALL_ARM = gzip.compress(tar_of([('skwir-1.2.3-linux-aarch64/usr/bin/skwir', PROGRAM)]), mtime=0)
# The release keys' passphrase never reaches what a release starts.
if 'SKWIR_RELEASE_KEYS_PASSPHRASE' in os.environ:
    sys.exit('the release keys\' passphrase reached a build')
with open('target/just-calls', 'a') as stream:
    stream.write(json.dumps(args[:1] if args[:1] == ['update-patches'] else args) + '\n')
# The patches from 1.2.2 and update.json, of the tarballs given, as
# release.py checks them; BAD_UPDATE: an update.json that disagrees with a
# file's size (1), with the tarball's program (binary), or a set whose
# set.json names another release (from).
if args[:1] == ['update-patches'] and 'aarch64' in args[1]:
    # arm64's first release: no earlier tarball of it, no set (ADR-171).
    gz, zst, out = (pathlib.Path(a) for a in args[1:])
    assert (gz.name, zst.name) == ('skwir-1.2.3-linux-aarch64.tar.gz', 'skwir-1.2.3-linux-aarch64.tar.zst')
    out.mkdir(parents=True)
    def ref(path):
        return {'file': path.name, 'sha256': hashlib.sha256(path.read_bytes()).hexdigest(),
                'size': path.stat().st_size}
    manifest = {'schema': 1, 'name': 'skwir', 'version': '1.2.3', 'targets': {'linux-aarch64': {
        'archive': ref(gz), 'archives': sorted([ref(zst), ref(gz)], key=lambda a: a['size']),
        'binary': {'path': 'usr/bin/skwir', 'sha256': hashlib.sha256(PROGRAM).hexdigest(),
                   'size': len(PROGRAM)}, 'patches': []}}}
    (out / 'update.json').write_text(json.dumps(manifest))
    sys.exit(0)
if args[:1] == ['update-patches']:
    gz, zst, out = (pathlib.Path(a) for a in args[1:])
    assert (gz.name, zst.name) == ('skwir-1.2.3-linux-x86_64.tar.gz', 'skwir-1.2.3-linux-x86_64.tar.zst')
    out.mkdir(parents=True)
    set_name = 'skwir-1.2.2-to-1.2.3-linux-x86_64.patch.tar'
    said = {'schema': 1, 'name': 'skwir', 'target': 'linux-x86_64',
            'from': '1.2.1' if os.getenv('BAD_UPDATE') == 'from' else '1.2.2', 'to': '1.2.3', 'entries': []}
    (out / set_name).write_bytes(tar_of([('set.json', json.dumps(said).encode())]))
    def ref(path):
        return {'file': path.name, 'sha256': hashlib.sha256(path.read_bytes()).hexdigest(),
                'size': path.stat().st_size}
    archives = sorted([ref(zst), ref(gz)], key=lambda a: a['size'])
    patch = {**ref(out / set_name), 'from': '1.2.2', 'from_sha256': '1' * 64, 'kind': 'tree'}
    if os.getenv('BAD_UPDATE') == '1':
        patch['size'] += 1
    program = PROGRAM + (b'!' if os.getenv('BAD_UPDATE') == 'binary' else b'')
    manifest = {'schema': 1, 'name': 'skwir', 'version': '1.2.3', 'targets': {'linux-x86_64': {
        'archive': ref(gz), 'archives': archives,
        'binary': {'path': 'usr/bin/skwir', 'sha256': hashlib.sha256(program).hexdigest(),
                   'size': len(program)}, 'patches': [patch]}}}
    (out / 'update.json').write_text(json.dumps(manifest))
    sys.exit(0)
# Wine's gate narrowed to a few crates is no gate.
if args == ['test-windows'] and 'SKWIR_WINE_CRATES' in os.environ:
    sys.exit('test-windows: only ' + os.environ['SKWIR_WINE_CRATES'])
if len(args) == 1 and args[0] in @GATE@:
    sys.exit(1 if os.getenv('FAIL_RECIPE') == args[0] else 0)
out = pathlib.Path(os.environ['SKWIR_PACKAGE_OUT'])
if args == ['package-appimage']:
    for name in ['skwir-1.2.3-x86_64.AppImage', 'skwir-1.2.3-linux-x86_64.tar.gz',
                 'skwir-1.2.3-linux-x86_64.tar.zst']:
        (out / name).write_bytes(
            TARBALL if name.endswith('.tar.gz') else b'synthetic ' + name.encode())
        sha = hashlib.sha256((out / name).read_bytes()).hexdigest()
        (out / (name + '.sha256')).write_text(f'{sha}  {name}\n')
    (out / 'skwir-x86_64.AppImage.zsync').write_bytes(b'synthetic zsync')
elif args == ['package-appimage', 'aarch64']:
    for name in ['skwir-1.2.3-aarch64.AppImage', 'skwir-1.2.3-linux-aarch64.tar.gz',
                 'skwir-1.2.3-linux-aarch64.tar.zst']:
        (out / name).write_bytes(
            TARBALL_ARM if name.endswith('.tar.gz') else b'synthetic ' + name.encode())
        sha = hashlib.sha256((out / name).read_bytes()).hexdigest()
        (out / (name + '.sha256')).write_text(f'{sha}  {name}\n')
    (out / 'skwir-aarch64.AppImage.zsync').write_bytes(b'synthetic arm64 zsync')
elif args == ['package-try', 'debian']:
    for name in ['skwir', 'skwir-media']:
        (out / f'{name}_1.2.3-1_amd64.deb').write_bytes(b'synthetic deb')
elif args == ['package-try', 'ubuntu']:
    for name in ['skwir', 'skwir-media']:
        (out / f'{name}_1.2.3-1ubuntu24.04_amd64.deb').write_bytes(b'synthetic ubuntu deb')
elif args == ['package-try', 'fedora']:
    # Signed by the repositories' key, which the release hands it (ADR-142).
    if not os.getenv('SKWIR_RPM_KEY', '').endswith('tools/package/repository/skwir.asc'):
        sys.exit('fedora: not told which key signs')
    for name in ['skwir', 'skwir-media']:
        (out / f'{name}-1.2.3-1.x86_64.rpm').write_bytes(b'synthetic rpm')
elif args == ['package-try', 'arch']:
    for name in ['skwir', 'skwir-mermaid']:
        (out / f'{name}-1.2.3-1-x86_64.pkg.tar.zst').write_bytes(b'synthetic arch')
elif args in (['package-windows'], ['package-macos']):
    names = (['skwir-1.2.3-windows-x86_64.msi', 'skwir-1.2.3-windows-x86_64.zip']
             if args == ['package-windows'] else
             ['skwir-1.2.3-macos-arm64.dmg', 'skwir-1.2.3-macos-arm64.zip'])
    for name in names:
        (out / name).write_bytes(b'synthetic ' + name.encode())
        sha = hashlib.sha256((out / name).read_bytes()).hexdigest()
        (out / (name + '.sha256')).write_text(f'{sha}  {name}\n')
else:
    sys.exit('unexpected just command')
if os.getenv('EXTRA_ASSET'):
    (out / 'skwir-0.9.0-old.rpm').write_bytes(b'stale')
if os.getenv('MISSING_ASSET'):
    next(out.iterdir()).unlink()
if os.getenv('CHANGE_SOURCE'):
    pathlib.Path('CHANGELOG.md').write_text('changed during build')
if os.getenv('WRONG_COMPANION') and args == ['package-appimage']:
    (out / 'skwir-1.2.3-linux-x86_64.tar.gz.sha256').write_text(
        f"{'0' * 64}  skwir-1.2.3-linux-x86_64.tar.gz\n")
'''

# The repositories' key, as gpg lists the file that holds it (expiring
# within 180 days with EXPIRES_SOON), its secret part in the keyring unless
# NO_SECRET_KEY, signing unless CANNOT_SIGN (a part kept elsewhere, a
# passphrase not given): never this machine's keyring.
FAKE_GPG = r'''#!/usr/bin/env python3
import os, pathlib, sys, time
args = sys.argv[1:]
FINGERPRINT = 'F6EB0DC17B1A3E878C482DB30CF3A0EA48004329'
if '--show-keys' in args and args[-1].endswith('tools/package/repository/skwir.asc'):
    expires = int(time.time()) + 30 * 86400 if os.getenv('EXPIRES_SOON') else 1952806213
    print(f'pub:-:255:22:{FINGERPRINT[-16:]}:1795126213:{expires}::-:::scSC:::::ed25519:::0:')
    print(f'fpr:::::::::{FINGERPRINT}:')
elif '--list-secret-keys' in args and args[-1] == FINGERPRINT:
    sys.exit(2 if os.getenv('NO_SECRET_KEY') else 0)
elif '--detach-sign' in args and args[args.index('--local-user') + 1] == FINGERPRINT:
    if os.getenv('CANNOT_SIGN'):
        sys.exit('gpg: signing failed: No secret key')
    pathlib.Path(args[args.index('--output') + 1]).write_text('signed by ' + FINGERPRINT)
elif args == ['--batch', '--dearmor']:
    sys.stdout.write(sys.stdin.read())
else:
    sys.exit('unexpected gpg command')
'''

# What reads a signature with the key's file alone: it reads the fake's
# signature, unless OTHER_KEY (a part that signs and that the file lacks).
FAKE_GPGV = r'''#!/usr/bin/env python3
import os, pathlib, sys
args = sys.argv[1:]
assert args[0] == '--keyring' and len(args) == 4
if os.getenv('OTHER_KEY') or not pathlib.Path(args[2]).read_text().startswith('signed by '):
    sys.exit('gpgv: Can\'t check signature: No public key')
'''

FAKE_GH = r'''#!/usr/bin/env python3
import hashlib, json, os, pathlib, subprocess, sys
assert os.environ.get('GH_HOST') == 'github.com'
args = sys.argv[1:]
with open('target/gh-calls', 'a') as stream:
    stream.write(json.dumps(args) + '\n')
calls = [json.loads(line) for line in pathlib.Path('target/gh-calls').read_text().splitlines()]
created = any(c[:2] == ['release', 'create'] for c in calls)
uploads = [c for c in calls if c[:2] == ['release', 'upload']]
if args[:2] == ['auth', 'status']:
    sys.exit(0)
if args[0] == 'api':
    endpoint = args[-1]
    # GitHub's tag is the one pushed: the release's, wherever HEAD went since.
    commit = subprocess.check_output(['git', 'rev-parse', 'refs/tags/v1.2.3^{commit}'], text=True).strip()
    if os.getenv('WRONG_REMOTE'):
        commit = '0' * 40
    if '/git/ref/' in endpoint:
        obj = {'type': 'tag', 'sha': 'a' * 40} if os.getenv('ANNOTATED') else {'type': 'commit', 'sha': commit}
        result = {'object': obj}
    elif '/git/tags/' in endpoint:
        result = {'object': {'type': 'commit', 'sha': commit}}
    elif '/assets?' in endpoint:
        if uploads:
            result = [[{'name': pathlib.Path(p).name, 'size': pathlib.Path(p).stat().st_size,
                        'state': 'uploaded',
                        'digest': 'sha256:' + hashlib.sha256(pathlib.Path(p).read_bytes()).hexdigest()}
                       for p in uploads[-1][6:]]]
            if os.getenv('WRONG_DIGEST'):
                result[0][0]['digest'] = 'sha256:' + '0' * 64
        else:
            result = [[{'name': 'unknown.zip'}]] if os.getenv('REMOTE_EXTRA') else [[]]
    elif '/releases?' in endpoint:
        result = [[{'id': 7, 'tag_name': 'v1.2.3', 'draft': not bool(os.getenv('PUBLISHED')),
                    'immutable': bool(os.getenv('IMMUTABLE'))}]] if os.getenv('EXISTING') or created else [[]]
    else:
        sys.exit('unexpected API request: ' + endpoint)
    print(json.dumps(result))
elif args[:2] in (['release', 'create'], ['release', 'upload'], ['release', 'edit']):
    if os.getenv('FAIL_UPLOAD') and args[1] == 'upload':
        sys.exit(1)
    sys.exit(0)
# A rehearsal's dispatch: gh says the run's address where GitHub answers
# with it (NO_RUN_URL: not), which its list of runs says too.
elif args[:2] == ['workflow', 'run']:
    if os.getenv('FAIL_DISPATCH'):
        sys.exit('could not create workflow dispatch event')
    if not os.getenv('NO_RUN_URL'):
        print('https://github.com/example/skwir/actions/runs/4242')
elif args[:2] == ['run', 'list']:
    print(json.dumps([{'url': 'https://github.com/example/skwir/actions/runs/4243'}]))
else:
    sys.exit('unexpected gh command')
'''

# git itself, but for a push, which a rehearsal makes to GitHub: recorded
# with what it was given to reach it, never sent anywhere.
FAKE_GIT = r'''#!/usr/bin/env python3
import json, os, sys
args = sys.argv[1:]
if 'push' in args:
    with open('target/git-calls', 'a') as stream:
        stream.write(json.dumps([*args, {k: os.environ.get(k) for k in ('GH_HOST', 'GIT_TERMINAL_PROMPT')}]) + '\n')
    sys.exit(1 if os.getenv('FAIL_REHEARSAL_PUSH') else 0)
os.execv(@GIT@, [@GIT@, *args])
'''


# Relative links and wrapped lines stay so in the repository and the bundle; the
# release page, which breaks at each line's end, gets the tag's files and a line
# for each paragraph and list item.
NOTES = ("Synthetic release: [help](docs/HELP.md#on-a-mac), ![icon](docs/icon.svg),\n"
         "[the docs](docs/), [site](https://skwir.org/), [above](#changes) and `[code](docs/none.md)`.\n"
         "\n- A list item\n  wrapped,\n  - one in it\n    wrapped.\n"
         "\n### Known\nlimits written\nhere.\n"
         "\n```\nkept\nas written\n```\nBroken here  \nand there.\n"
         "\n[ref]: <docs/HELP.md>\n")
POSTED = ("Synthetic release: [help](https://github.com/example/skwir/blob/v1.2.3/docs/HELP.md#on-a-mac), "
          "![icon](https://github.com/example/skwir/raw/v1.2.3/docs/icon.svg), "
          "[the docs](https://github.com/example/skwir/tree/v1.2.3/docs), [site](https://skwir.org/), "
          "[above](#changes) and `[code](docs/none.md)`.\n"
          "\n- A list item wrapped,\n  - one in it wrapped.\n"
          "\n### Known\nlimits written here.\n"
          "\n```\nkept\nas written\n```\nBroken here  \nand there.\n"
          "\n[ref]: https://github.com/example/skwir/blob/v1.2.3/docs/HELP.md\n")


# The release keys' passphrase in these tests (ADR-170).
PASSPHRASE = "synthetic passphrase"
# The signatures a release carries, as release.py names them.
SIGNED = ["SHA256SUMS.sig", "SHA256SUMS.slh-dsa-sha2-128s.sig"]


def release_keys(folder, names=("ed25519", "slh-dsa-sha2-128s"), algorithms=("ED25519", "SLH-DSA-SHA2-128s")):
    """Release keys made by openssl in `folder`, encrypted by PASSPHRASE,
    and their public halves as `release-keys.txt` lists them."""
    folder.mkdir(parents=True, exist_ok=True)
    lines = []
    for name, algorithm in zip(names, algorithms):
        key = folder / f"{name}.pem"
        subprocess.run(["openssl", "genpkey", "-algorithm", algorithm, "-aes-256-cbc", "-pass", "stdin",
                        "-out", str(key)], input=(PASSPHRASE + "\n").encode(), check=True, capture_output=True)
        der = subprocess.run(["openssl", "pkey", "-in", str(key), "-passin", "stdin", "-pubout", "-outform", "DER"],
                             input=(PASSPHRASE + "\n").encode(), check=True, capture_output=True).stdout
        lines.append(f"{name} {der[-32:].hex()}\n")
    return "# Synthetic release keys\n" + "".join(lines)


def scrypt_of(key):
    """The scrypt parameters encrypting `key` (N, r and p in hex), as
    openssl parses it; none where something else encrypts it."""
    parsed = subprocess.run(["openssl", "asn1parse", "-in", str(key)], check=True, capture_output=True,
                            text=True).stdout
    if ":scrypt" not in parsed:
        return []
    after = parsed.split(":scrypt", 1)[1]
    return re.findall(r"prim: INTEGER\s+:([0-9A-F]+)", after)[:3]


class ReleaseTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # The release keys, made once (SLH-DSA's in a fraction of a
        # second), and another pair that is no release's.
        cls.keys_temp = tempfile.TemporaryDirectory(prefix="skwir-release-keys-")
        cls.keys = Path(cls.keys_temp.name) / "keys"
        cls.published_keys = release_keys(cls.keys)
        cls.other_keys = Path(cls.keys_temp.name) / "other"
        cls.other_published = release_keys(cls.other_keys)

    @classmethod
    def tearDownClass(cls):
        cls.keys_temp.cleanup()

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="skwir-release-test-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name) / "source with ' spaces"
        self.root.mkdir()
        files = {
            ".gitignore": "/target/\n",
            "Cargo.toml": '[workspace.package]\nversion = "1.2.3"\n',
            "Cargo.lock": '[[package]]\nname = "serde"\nversion = "1.0.0"\nsource = "registry+https://example.invalid"\n'
                '\n[[package]]\nname = "skwir"\nversion = "1.2.3"\n',
            "tools/package/aur/.SRCINFO": "pkgbase = skwir\n\tpkgver = 1.2.3\n\tpkgrel = 1\n",
            "tools/package/aur/skwir-bin/.SRCINFO": "pkgbase = skwir-bin\n\tpkgver = 1.2.3\n\tpkgrel = 1\n",
            "CHANGELOG.md": "# Changes\n\n## 1.2.3 (2026-10-11)\n\n" + NOTES + "\n## 1.2.2 (2026-10-10)\nOld notes.\n",
            "docs/HELP.md": "# Help\n",
            "docs/icon.svg": "<svg/>\n",
            "crates/skwir/Cargo.toml": '''[package]
name = "skwir"
version.workspace = true
[package.metadata.deb.variants.media]
name = "skwir-media"
[package.metadata.generate-rpm.variants.media]
name = "skwir-media"
''',
            "tools/package/aur/PKGBUILD": "pkgbase=skwir\npkgname=(skwir skwir-mermaid)\npkgver=1.2.3\npkgrel=1\n"
                "pkgdesc='Synthetic package'\narch=('x86_64' 'aarch64')\nlicense=('Apache-2.0')\n"
                "source=('skwir-1.2.3.tar.gz::https://github.com/example/skwir/archive/v1.2.3.tar.gz')\n"
                "sha256sums=('SKIP')\npackage_skwir() { :; }\npackage_skwir-mermaid() {\n"
                "  install=skwir-mermaid.install\n}\n",
            # What a package says as pacman installs it, beside its PKGBUILD.
            "tools/package/aur/skwir-mermaid.install": "post_install() {\n  echo 'Synthetic advice'\n}\n",
            # Release assets unpacked, a checksum each, as its packages are.
            "tools/package/aur/skwir-bin/PKGBUILD": "pkgbase=skwir-bin\npkgname=(skwir-bin)\npkgver=1.2.3\n"
                "pkgrel=1\npkgdesc='Synthetic package'\narch=('x86_64')\nlicense=('Apache-2.0')\n"
                "source=('skwir-1.2.3-linux-x86_64.tar.gz::https://github.com/example/skwir/releases/download/"
                "v1.2.3/skwir-1.2.3-linux-x86_64.tar.gz' 'skwir-1.2.3-x86_64.AppImage::"
                "https://github.com/example/skwir/releases/download/v1.2.3/skwir-1.2.3-x86_64.AppImage')\n"
                "sha256sums=('SKIP' 'SKIP')\npackage_skwir-bin() { :; }\n",
            "tools/package/aur/skwir-git/PKGBUILD": "pkgbase=skwir-git\npkgname=(skwir-git skwir-mermaid-git)\n"
                "pkgver=1.2.2.r4.g0000000\npkgrel=2\npkgdesc='Synthetic package'\narch=('x86_64' 'aarch64')\n"
                "license=('Apache-2.0')\nsource=('skwir::git+https://github.com/example/skwir.git')\n"
                "sha256sums=('SKIP')\npackage_skwir-git() { :; }\npackage_skwir-mermaid-git() { :; }\n",
            "tools/package/repository/skwir.asc": "-----BEGIN PGP PUBLIC KEY BLOCK-----\nsynthetic\n",
            "tools/package/linux/org.skwir.skwir.metainfo.xml": '<component><releases><release version="1.2.3" date="2026-10-11"/></releases></component>',
            # A package renamed in this release, made again empty (ADR-041).
            "tools/package/packages": "skwir skwir -\nmerged skwir-old skwir 1.2.3 deb rpm arch\n",
            "tools/release/release-keys.txt": self.published_keys,
        }
        for name, content in files.items():
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content)
        script = self.root / "tools/release/release.py"
        script.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(SCRIPT, script)
        shutil.copyfile(AUR_SCRIPT, script.with_name("aur.py"))
        shutil.copyfile(REPOSITORY_SCRIPT, self.root / "tools/package/repository.py")
        shutil.copyfile(PACKAGES_SCRIPT, self.root / "tools/package/packages.py")
        self.script = script
        self.bin = Path(self.temp.name) / "bin"
        self.bin.mkdir()
        for name, text in (("just", FAKE_JUST.replace("@GATE@", repr(GATE))), ("gh", FAKE_GH),
                           ("gpg", FAKE_GPG), ("gpgv", FAKE_GPGV)):
            program = self.bin / name
            program.write_text(text)
            program.chmod(0o755)
        # A stand-in for the macOS SDK `just macos-sdk` downloads, where the
        # release looks for it: never this machine's own.
        data = Path(self.temp.name) / "data"
        (data / "skwir-build/macos-sdk").mkdir(parents=True)
        (data / "skwir-build/macos-sdk/env.sh").write_text("# xmac's, in a real SDK\n")
        # What the release run around these tests was asked (a check left
        # out) is never theirs.
        outer = {k: v for k, v in os.environ.items() if k != "SKWIR_RELEASE_SKIP"}
        self.env = {**outer, "PATH": f"{self.bin}:{os.environ['PATH']}",
                    "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1",
                    "XDG_DATA_HOME": str(data),
                    "SKWIR_RELEASE_KEYS": str(self.keys), "SKWIR_RELEASE_KEYS_PASSPHRASE": PASSPHRASE}
        self.git("init", "-q")
        self.git("config", "user.name", "Release Test")
        self.git("config", "user.email", "test@example.invalid")
        self.git("add", ".")
        self.git("commit", "-qm", "Synthetic release")
        self.git("tag", "-a", "v1.2.3", "-m", "Synthetic tag")
        self.git("remote", "add", "origin", "git@github.com:example/skwir.git")
        self.bundle = self.root / "target/releases/v1.2.3"

    def git(self, *args):
        return subprocess.run(["git", *args], cwd=self.root, env=self.env,
                              check=True, capture_output=True, text=True).stdout.strip()

    def cli(self, command, ok=True, tag="v1.2.3", args=(), **env):
        result = subprocess.run([sys.executable, str(self.script), command, *args] + ([tag] if tag else []),
                                cwd=self.root, env={**self.env, **env},
                                capture_output=True, text=True)
        self.assertEqual(result.returncode == 0, ok, result.stdout + result.stderr)
        return result.stdout + result.stderr

    def stamps(self):
        """release-check's records, by commit."""
        folder = self.root / "target/release-checks"
        return {p.stem: json.loads(p.read_text()) for p in folder.glob("*.json")} if folder.is_dir() else {}

    def manifest(self):
        return json.loads((self.bundle / "manifest.json").read_text())

    def retag(self, message):
        self.git("add", ".")
        self.git("commit", "-qm", message)
        self.git("tag", "-fa", "v1.2.3", "-m", "Synthetic tag")
        return self.git("rev-parse", "HEAD")

    def forget_calls(self):
        for program in ("just", "gh", "git"):
            (self.root / f"target/{program}-calls").unlink(missing_ok=True)

    def calls(self, program):
        path = self.root / f"target/{program}-calls"
        return [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []

    def assert_no_remote_changes(self):
        self.assertFalse([c for c in self.calls("gh") if c[0] == "release"])

    def aur_setup(self):
        self.cli("build")
        self.aur = self.root / "target/aur-publish/skwir"
        remotes = Path(self.temp.name) / "aur"
        self.aur_remotes = {base: remotes / f"{base}.git" for base in AUR_BASES}
        self.aur_remote = self.aur_remotes["skwir"]
        for remote in self.aur_remotes.values():
            subprocess.run(["git", "init", "--bare", "--initial-branch=master", str(remote)],
                           env=self.env, check=True, capture_output=True)
        programs = {
            "makepkg": r'''#!/usr/bin/env python3
import os, pathlib, re, shlex, sys
assert sys.argv[1:] == ['--printsrcinfo']
if os.getenv('FAIL_MAKEPKG'):
    sys.exit(1)
text = pathlib.Path('PKGBUILD').read_text()
def values(key):
    return shlex.split(re.search(r'^' + key + r'=(.+)$', text, re.M)[1].strip('()'))
print('pkgbase = ' + re.search(r'^pkg(?:base|name)=([^(\n]+)$', text, re.M)[1])
for key in ('pkgver', 'pkgrel', 'source', 'sha256sums'):
    for value in values(key):
        print(f'\t{key} = {value}')
for name in values('pkgname'):
    print(f'pkgname = {name}')
    # makepkg reads an install file from its folder, and refuses one missing.
    body = re.search(r'^package_' + re.escape(name) + r'\(\) \{\n(.*?)^\}', text, re.M | re.S)
    if body and (install := re.search(r'^\s*install=(\S+)$', body[1], re.M)):
        if not pathlib.Path(install[1]).is_file():
            sys.exit(f'install file ({install[1]}) does not exist')
        print(f'\tinstall = {install[1]}')
''',
            "curl": r'''#!/usr/bin/env python3
import gzip, io, os, pathlib, sys, tarfile
# The tarball package-appimage makes, the same bytes (see just's fake).
data = io.BytesIO()
with tarfile.open(fileobj=data, mode='w') as tar:
    info = tarfile.TarInfo('skwir-1.2.3-linux-x86_64/usr/bin/skwir')
    info.size = len(b'synthetic skwir 1.2.3')
    tar.addfile(info, io.BytesIO(b'synthetic skwir 1.2.3'))
TARBALL = gzip.compress(data.getvalue(), mtime=0)
if os.getenv('FAIL_DOWNLOAD'):
    sys.exit(1)
url = sys.argv[-1]
out = pathlib.Path(sys.argv[sys.argv.index('--output') + 1])
if url == 'https://github.com/example/skwir/archive/v1.2.3.tar.gz':
    out.write_bytes(b'synthetic source archive')
elif url == 'https://github.com/example/skwir/releases/download/v1.2.3/skwir-1.2.3-linux-x86_64.tar.gz':
    out.write_bytes(b'not the release' if os.getenv('WRONG_ASSET') else TARBALL)
elif url == 'https://github.com/example/skwir/releases/download/v1.2.3/skwir-1.2.3-x86_64.AppImage':
    out.write_bytes(b'synthetic skwir-1.2.3-x86_64.AppImage')
else:
    sys.exit('unexpected download: ' + url)
''',
            "aur-ssh": r'''#!/usr/bin/env python3
import os, shlex, subprocess, sys
service, path = shlex.split(sys.argv[-1])
base = path.removeprefix('/').removesuffix('.git')
assert base in ('skwir', 'skwir-bin', 'skwir-git'), path
assert service in ('git-upload-pack', 'git-receive-pack')
if service == 'git-receive-pack' and os.getenv('FAIL_PUSH') in ('1', base):
    sys.exit(1)
sys.exit(subprocess.call([service, os.path.join(os.environ['AUR_TEST_REMOTES'], base + '.git')]))
''',
        }
        for name, content in programs.items():
            path = self.bin / name
            path.write_text(content)
            path.chmod(0o755)
        self.env.update(GIT_SSH_COMMAND=str(self.bin / "aur-ssh"), GIT_SSH_VARIANT="ssh",
                        AUR_TEST_REMOTES=str(remotes))

    def aur_cli(self, command, ok=True, tag="v1.2.3", **env):
        result = subprocess.run([sys.executable, str(self.script.with_name("aur.py")), command, tag],
                                cwd=self.root, env={**self.env, **env}, capture_output=True, text=True)
        self.assertEqual(result.returncode == 0, ok, result.stdout + result.stderr)
        return result.stdout + result.stderr

    def aur_git(self, *args, base="skwir"):
        return subprocess.run(["git", "-C", str(self.aur.with_name(base)), *args], env=self.env,
                              check=True, capture_output=True, text=True).stdout.strip()

    def aur_prepare(self):
        self.aur_cli("prepare")
        for base in AUR_BASES:
            self.aur_git("config", "user.name", "Release Test", base=base)
            self.aur_git("config", "user.email", "test@example.invalid", base=base)

    def aur_remote_head(self, base="skwir"):
        result = subprocess.run(["git", "--git-dir", str(self.aur_remotes[base]), "rev-parse", "--verify", "HEAD"],
                                env=self.env, capture_output=True, text=True)
        return result.stdout.strip() if result.returncode == 0 else None

    def test_aur_prepare_and_publish_split_package_with_retry(self):
        self.aur_setup()
        self.aur_prepare()
        self.assertIsNone(self.aur_remote_head())
        pkgbuild = (self.aur / "PKGBUILD").read_text()
        info = (self.aur / ".SRCINFO").read_text()
        checksum = hashlib.sha256(b"synthetic source archive").hexdigest()
        self.assertIn(f"sha256sums=('{checksum}')", pkgbuild)
        self.assertIn(f"sha256sums = {checksum}", info)
        self.assertIn("pkgname = skwir-mermaid", info)
        self.assertIn("SKIP", (self.root / "tools/package/aur/PKGBUILD").read_text())
        # The install file it names, beside it.
        self.assertIn("pkgname = skwir-mermaid\n\tinstall = skwir-mermaid.install\n", info)
        self.assertEqual((self.aur / "skwir-mermaid.install").read_text(),
                         (self.root / "tools/package/aur/skwir-mermaid.install").read_text())
        # skwir-bin: each asset GitHub serves, the bundle's own, in order.
        assets = [hashlib.sha256((self.bundle / name).read_bytes()).hexdigest()
                  for name in ("skwir-1.2.3-linux-x86_64.tar.gz", "skwir-1.2.3-x86_64.AppImage")]
        self.assertIn("sha256sums=('{}' '{}')".format(*assets),
                      (self.aur.with_name("skwir-bin") / "PKGBUILD").read_text())
        # skwir-git: named after the release's commit; its Git source unsummed.
        info = (self.aur.with_name("skwir-git") / ".SRCINFO").read_text()
        self.assertIn(f"pkgver = 1.2.3.r0.g{self.git('rev-parse', 'HEAD')[:7]}\n\tpkgrel = 1\n", info)
        self.assertIn("sha256sums = SKIP", info)
        self.aur_cli("publish", ok=False, FAIL_PUSH="1")
        self.assertIsNone(self.aur_remote_head())
        commits = {base: self.aur_git("rev-parse", "HEAD", base=base) for base in AUR_BASES}
        self.aur_cli("publish")
        self.assertEqual({base: self.aur_remote_head(base) for base in AUR_BASES}, commits)
        self.assertEqual(self.aur_git("ls-tree", "--name-only", "HEAD").splitlines(),
                         [".SRCINFO", "PKGBUILD", "skwir-mermaid.install"])
        self.assertEqual(self.aur_git("ls-tree", "--name-only", "HEAD", base="skwir-bin").splitlines(),
                         [".SRCINFO", "PKGBUILD"])
        self.aur_cli("publish")
        self.assertEqual(self.aur_remote_head(), commits["skwir"])
        self.aur_cli("prepare")
        self.aur_cli("publish")
        self.assertEqual({base: self.aur_remote_head(base) for base in AUR_BASES}, commits)

    def test_aur_takes_away_an_install_file_no_longer_named(self):
        # Published beside an earlier release's PKGBUILD (a package no longer
        # made), an install file leaves with the next.
        self.aur_setup()
        earlier = Path(self.temp.name) / "earlier"
        subprocess.run(["git", "clone", "-q", str(self.aur_remote), str(earlier)],
                       env=self.env, check=True, capture_output=True)
        for name, text in (("PKGBUILD", "earlier\n"), (".SRCINFO", "earlier\n"),
                           ("skwir-old.install", "earlier\n"), ("skwir-mermaid.install", "earlier\n")):
            (earlier / name).write_text(text)
        for args in (("config", "user.name", "Release Test"), ("config", "user.email", "test@example.invalid"),
                     ("add", "."), ("commit", "-qm", "Earlier release"), ("push", "-q", "origin", "HEAD:master")):
            subprocess.run(["git", "-C", str(earlier), *args], env=self.env, check=True, capture_output=True)
        self.aur_prepare()
        self.assertFalse((self.aur / "skwir-old.install").exists())
        self.assertIn("skwir-old.install", self.aur_git("diff", "--cached", "--name-only").splitlines())
        self.aur_cli("publish")
        self.assertEqual(self.aur_remote_head(), self.aur_git("rev-parse", "HEAD"))
        self.assertEqual(self.aur_git("ls-tree", "--name-only", "HEAD").splitlines(),
                         [".SRCINFO", "PKGBUILD", "skwir-mermaid.install"])

    def test_aur_refuses_a_missing_or_changed_install_file(self):
        self.aur_setup()
        named = self.root / "tools/package/aur/skwir-mermaid.install"
        kept = named.read_text()
        named.unlink()
        self.git("commit", "-qam", "No install file")
        self.git("tag", "-f", "-a", "v1.2.3", "-m", "Synthetic tag")
        shutil.rmtree(self.bundle)
        self.cli("build")
        self.assertIn("skwir-mermaid.install, which the PKGBUILD names, is not beside it",
                      self.aur_cli("prepare", ok=False))
        named.write_text(kept)
        self.git("add", ".")
        self.git("commit", "-qm", "The install file again")
        self.git("tag", "-f", "-a", "v1.2.3", "-m", "Synthetic tag")
        shutil.rmtree(self.bundle)
        self.cli("build")
        self.aur_prepare()
        (self.aur / "skwir-mermaid.install").write_text("changed")
        self.assertIn("files changed", self.aur_cli("publish", ok=False))
        self.assertIsNone(self.aur_remote_head())

    def test_aur_publish_retries_the_packages_left(self):
        self.aur_setup()
        self.aur_prepare()
        self.aur_cli("publish", ok=False, FAIL_PUSH="skwir-git")
        self.assertIsNotNone(self.aur_remote_head("skwir-bin"))
        self.assertIsNone(self.aur_remote_head("skwir-git"))
        self.aur_cli("publish")
        self.assertEqual(self.aur_remote_head("skwir-git"), self.aur_git("rev-parse", "HEAD", base="skwir-git"))

    def test_aur_bin_waits_for_the_published_tarball(self):
        self.aur_setup()
        self.assertIn("not the release bundle's", self.aur_cli("prepare", ok=False, WRONG_ASSET="1"))
        # No package is prepared while one cannot be.
        for base in AUR_BASES:
            self.assertFalse((self.aur.with_name(base) / "PKGBUILD").exists())
            self.assertFalse((self.aur.parent / f"{base}.json").exists())
        self.aur_prepare()

    @unittest.skipUnless(shutil.which("makepkg"), "makepkg is available in the Linux Nix shell")
    def test_aur_with_real_makepkg(self):
        real_makepkg = shutil.which("makepkg")
        self.aur_setup()
        (self.bin / "makepkg").unlink()
        (self.bin / "makepkg").symlink_to(real_makepkg)
        self.aur_prepare()
        info = (self.aur / ".SRCINFO").read_text()
        self.assertNotIn("SKIP", info)
        self.assertIn("pkgname = skwir-mermaid", info)
        self.aur_cli("publish")
        self.assertEqual(self.aur_remote_head(), self.aur_git("rev-parse", "HEAD"))

    def test_aur_rejects_missing_bundle_remote_tag_and_failed_tools(self):
        self.aur_setup()
        for env in ({"WRONG_REMOTE": "1"}, {"FAIL_DOWNLOAD": "1"}, {"FAIL_MAKEPKG": "1"}):
            with self.subTest(env=env):
                self.aur_cli("prepare", ok=False, **env)
                self.assertIsNone(self.aur_remote_head())
                self.assertFalse((self.aur / "PKGBUILD").exists())
        (self.bundle / "notes.md").write_text("changed")
        self.assertIn("asset changed", self.aur_cli("prepare", ok=False))
        self.assertIsNone(self.aur_remote_head())

    def test_aur_refuses_changed_files_wrong_release_and_unrelated_changes(self):
        self.aur_setup()
        self.aur_prepare()
        info = self.aur / ".SRCINFO"
        original = info.read_text()
        info.write_text("changed")
        self.assertIn("files changed", self.aur_cli("publish", ok=False))
        info.write_text(original)
        unrelated = self.aur / "unrelated file"
        unrelated.touch()
        self.assertIn("unrelated changes", self.aur_cli("publish", ok=False))
        unrelated.unlink()
        state = self.root / "target/aur-publish/skwir.json"
        prepared = json.loads(state.read_text())
        prepared["tag"] = "v9.9.9"
        state.write_text(json.dumps(prepared))
        self.assertIn("another release", self.aur_cli("publish", ok=False))
        self.assertIsNone(self.aur_remote_head())

    def test_aur_refuses_dirty_preparation_and_redirected_origin(self):
        self.aur_setup()
        self.aur_prepare()
        self.assertIn("checkout has changes", self.aur_cli("prepare", ok=False))
        self.aur_git("remote", "set-url", "--push", "origin", "ssh://example.invalid/wrong.git")
        self.assertIn("origin disagrees", self.aur_cli("publish", ok=False))
        self.assertIsNone(self.aur_remote_head())

    def test_aur_remote_change_rejects_push_without_force(self):
        self.aur_setup()
        self.aur_prepare()
        other = Path(self.temp.name) / "other maintainer"
        subprocess.run(["git", "clone", str(self.aur_remote), str(other)],
                       env=self.env, check=True, capture_output=True)
        for key, value in (("user.name", "Other Test"), ("user.email", "other@example.invalid")):
            subprocess.run(["git", "-C", str(other), "config", key, value], env=self.env, check=True)
        (other / "PKGBUILD").write_text("another maintainer's package")
        for args in (("add", "."), ("commit", "-qm", "Other package update"), ("push", "origin", "master")):
            subprocess.run(["git", "-C", str(other), *args], env=self.env, check=True, capture_output=True)
        remote = self.aur_remote_head()
        self.aur_cli("publish", ok=False)
        self.assertEqual(self.aur_remote_head(), remote)

    def test_aur_runs_from_main_past_the_tag_through_a_linked_target(self):
        self.aur_setup()
        tagged = self.git("rev-parse", "HEAD")
        # The guard tells a checkout of its own from a folder of the source's,
        # and from one outside any (below).
        (self.root / "target/aur-publish/skwir").mkdir(parents=True)
        self.assertIn("separate AUR checkout", self.aur_cli("prepare", ok=False))
        (self.root / "target/aur-publish/skwir").rmdir()
        # target/ reached through a link, as from a worktree.
        elsewhere = Path(self.temp.name) / "target elsewhere"
        (self.root / "target").rename(elsewhere)
        (self.root / "target").symlink_to(elsewhere)
        # main moves on past the release, a change of its own left uncommitted.
        template = self.root / "tools/package/aur/PKGBUILD"
        template.write_text(template.read_text().replace("Synthetic package", "Next package"))
        (self.root / "Cargo.toml").write_text('[workspace.package]\nversion = "1.2.4"\n')
        self.git("commit", "-qam", "Next version")
        (self.root / "tools/package/aur/skwir-bin/PKGBUILD").write_text("not a template")
        (self.root / "target/aur-publish/skwir").mkdir(parents=True)
        self.assertIn("separate AUR checkout", self.aur_cli("prepare", ok=False))
        (self.root / "target/aur-publish/skwir").rmdir()
        self.aur_prepare()
        self.assertIn("pkgdesc='Synthetic package'", (self.aur / "PKGBUILD").read_text())
        self.assertIn("sha256sums=('", (self.aur.with_name("skwir-bin") / "PKGBUILD").read_text())
        self.assertIn(f"pkgver = 1.2.3.r0.g{tagged[:7]}\n",
                      (self.aur.with_name("skwir-git") / ".SRCINFO").read_text())
        self.aur_cli("publish")
        self.assertEqual({base: self.aur_remote_head(base) for base in AUR_BASES},
                         {base: self.aur_git("rev-parse", "HEAD", base=base) for base in AUR_BASES})
        self.assertFalse([p for p in elsewhere.iterdir() if p.name.startswith(".v1.2.3-")])
        # A tag moved to another commit is not the bundle's.
        self.git("tag", "-fa", "v1.2.3", "-m", "Synthetic tag", self.git("commit-tree", f"{tagged}^{{tree}}",
                                                                         "-p", tagged, "-m", "Same files"))
        self.assertIn("Bundle identity", self.aur_cli("prepare", ok=False))

    def made_before_the_gate_record(self, **manifest):
        """The bundle as a build made it before the gate's record (0.9.2's):
        schema 1, its checks in their order then, no `gate` nor `durations`,
        nor the zstd tarball, update.json and its sets (ADR-169)."""
        for made in list(self.bundle.iterdir()):
            if made.name in ("skwir-1.2.3-linux-x86_64.tar.zst", "skwir-1.2.3-linux-x86_64.tar.zst.sha256",
                             "update.json", *SIGNED) or made.name.endswith(".patch.tar") \
                    or "aarch64" in made.name:
                made.unlink()
        data = {k: v for k, v in self.manifest().items() if k not in ("gate", "durations")}
        data["assets"] = {k: v for k, v in data["assets"].items() if (self.bundle / k).exists()}
        data.update({"schema": 1, "checks": GATE_BEFORE, **manifest})
        (self.bundle / "manifest.json").write_text(json.dumps(data, indent=2) + "\n")
        (self.bundle / "SHA256SUMS").write_text("".join(
            f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n"
            for p in sorted(self.bundle.iterdir()) if p.name != "SHA256SUMS"))

    def test_a_bundle_made_before_the_gate_record_still_verifies(self):
        self.aur_setup()
        self.made_before_the_gate_record()
        self.git("commit", "--allow-empty", "-qm", "After the release")
        self.assertIn("kept no record", self.cli("verify"))
        self.aur_prepare()
        self.aur_cli("publish")
        self.assertEqual(self.aur_remote_head(), self.aur_git("rev-parse", "HEAD"))
        # Its checks are then's, whole but for the bench.
        for checks in (GATE, GATE_BEFORE[1:]):
            with self.subTest(checks=checks):
                self.made_before_the_gate_record(checks=checks)
                self.assertIn("required checks disagree", self.cli("verify", ok=False))
        self.made_before_the_gate_record(checks=[c for c in GATE_BEFORE if c != "bench-check"],
                                         skipped=["bench-check"])
        self.assertIn("Left out of its checks", self.cli("verify"))
        self.made_before_the_gate_record(schema=6)
        self.assertIn("no schema", self.cli("verify", ok=False))

    def test_build_and_verify_isolated_bundle(self):
        stale = self.root / "target/package/linux/skwir-0.9.0-old.rpm"
        stale.parent.mkdir(parents=True)
        stale.write_bytes(b"old release")
        self.cli("build")
        self.cli("verify")
        # Linux's 18 (the AppImage's zsync file among them, ADR-142; the
        # tarball by zstd too, ADR-169), then Windows' and macOS's builds to
        # try with their sums, then update.json and a set from 1.2.2, and
        # SHA256SUMS's two signatures (ADR-170).
        # arm64's AppImage, tarballs, their sums and its zsync file too
        # (ADR-171).
        self.assertEqual(len(list(self.bundle.iterdir())), 37)
        self.assertTrue((self.bundle / "skwir-1.2.3-linux-aarch64.tar.gz").is_file())
        self.assertEqual(sorted(json.loads((self.bundle / "update.json").read_text())["targets"]),
                         ["linux-aarch64", "linux-x86_64"])
        self.assertTrue((self.bundle / "skwir-1.2.2-to-1.2.3-linux-x86_64.patch.tar").is_file())
        self.assertTrue((self.bundle / "skwir-x86_64.AppImage.zsync").is_file())
        for name in ["skwir-1.2.3-windows-x86_64.msi", "skwir-1.2.3-macos-arm64.dmg"]:
            self.assertTrue((self.bundle / name).is_file() and (self.bundle / f"{name}.sha256").is_file())
        self.assertNotIn("Old notes", (self.bundle / "notes.md").read_text())
        self.assertTrue(stale.exists())
        self.assertEqual(self.calls("just"), [[r] for r in GATE] + PACKAGES)
        # Its own gate, timed, each package too, and its commit stamped.
        head = self.git("rev-parse", "HEAD")
        manifest = self.manifest()
        self.assertEqual((manifest["schema"], manifest["checks"]), (5, GATE))
        # Signed in hex, as Mandara signs its own (ADR-170): Ed25519's 64
        # bytes, SLH-DSA-SHA2-128s's 7,856; neither listed in what it signs.
        self.assertEqual([len((self.bundle / n).read_text()) for n in SIGNED], [129, 15713])
        sums = (self.bundle / "SHA256SUMS").read_text()
        self.assertFalse(any(n in sums for n in SIGNED))
        self.assertFalse(any(n in manifest["assets"] for n in SIGNED))
        self.assertEqual((manifest["gate"]["commit"], manifest["gate"]["stamp"]), (head, False))
        self.assertEqual(list(manifest["gate"]["durations"]), GATE)
        self.assertEqual(list(manifest["durations"]), GATE + PACKAGED)
        self.assertEqual(self.stamps()[head]["checks"], GATE)
        self.assertIn("Its checks passed on this commit", self.cli("verify"))
        self.cli("build", ok=False)
        self.cli("verify")

    def test_a_signature_no_release_key_made_or_missing_refuses_upload(self):
        self.cli("build")
        genuine = {n: (self.bundle / n).read_text() for n in SIGNED}
        sums = self.bundle / "SHA256SUMS"
        # Each signature in turn: another key's, cut short, not hex, gone.
        with tempfile.TemporaryDirectory() as work:
            other = Path(work) / "SHA256SUMS"
            other.write_bytes(sums.read_bytes())
            for name, key in zip(SIGNED, ("ed25519", "slh-dsa-sha2-128s")):
                signed = subprocess.run(["openssl", "pkeyutl", "-sign", "-rawin", "-inkey",
                                         str(self.other_keys / f"{key}.pem"), "-passin", "stdin", "-in", str(other)],
                                        input=(PASSPHRASE + "\n").encode(), check=True, capture_output=True).stdout
                for wrong, said in ((signed.hex() + "\n", "no release key's signature"),
                                    (genuine[name][:64] + "\n", "no release key's signature"),
                                    ("not hex\n", "not a signature in hex"), (None, "Expected exactly one asset")):
                    with self.subTest(name=name, said=said):
                        if wrong is None:
                            (self.bundle / name).unlink()
                        else:
                            (self.bundle / name).write_text(wrong)
                        self.assertIn(said, self.cli("upload", ok=False))
                        (self.bundle / name).write_text(genuine[name])
        self.assertEqual(self.calls("gh"), [])
        self.cli("verify")

    def test_a_key_changed_verifies_while_both_are_listed(self):
        # The keys that sign listed after another pair, as while a key
        # changes (ADR-170): any key listed of each algorithm.
        (self.root / "tools/release/release-keys.txt").write_text(self.other_published + self.published_keys)
        self.retag("A key added")
        self.cli("build")
        self.cli("verify")

    def test_release_keys_not_there_or_not_published_stop_before_the_checks(self):
        for env, said in (({"SKWIR_RELEASE_KEYS": str(Path(self.temp.name) / "none")}, "just release-keys"),
                          ({"SKWIR_RELEASE_KEYS_PASSPHRASE": "wrong"}, "a wrong passphrase"),
                          ({"SKWIR_RELEASE_KEYS": str(self.other_keys)}, "no release key's signature")):
            with self.subTest(said=said):
                self.forget_calls()
                self.assertIn(said, self.cli("build", ok=False, **env))
                self.assertEqual(self.calls("just"), [])
                self.assertFalse(self.bundle.exists())
        (self.root / "tools/release/release-keys.txt").write_text("# none yet\n")
        self.retag("No keys")
        self.assertIn("names no ed25519 key", self.cli("build", ok=False))
        self.assertEqual(self.calls("just"), [])

    def test_a_password_manager_gives_the_passphrase(self):
        ask = self.bin / "ask-passphrase"
        ask.write_text("#!/bin/sh\n[ \"$1 $2\" = 'entry test' ] && printf '%s\\n' \"$PASS\"\n")
        ask.chmod(0o755)
        env = {k: v for k, v in self.env.items() if k != "SKWIR_RELEASE_KEYS_PASSPHRASE"}
        env["SKWIR_RELEASE_KEYS_ASK"] = f"{ask} entry test"
        def build(**more):
            return subprocess.run([sys.executable, str(self.script), "build", "v1.2.3"], cwd=self.root,
                                  env={**env, **more}, capture_output=True, text=True, stdin=subprocess.DEVNULL)
        # A database locked or no entry: stopped before the checks.
        refused = build(PASS="")
        self.assertNotEqual(refused.returncode, 0)
        self.assertIn("gave no passphrase", refused.stdout + refused.stderr)
        self.assertEqual(self.calls("just"), [])
        made = build(PASS=PASSPHRASE)
        self.assertEqual(made.returncode, 0, made.stdout + made.stderr)
        self.cli("verify")

    def test_release_keys_are_made_once_theirs_alone_and_listed(self):
        folder = Path(self.temp.name) / "made"
        listed = self.root / "tools/release/release-keys.txt"
        before = listed.read_text()
        env = {"SKWIR_RELEASE_KEYS": str(folder)}
        self.assertIn("12 characters", self.cli("keys", ok=False, tag=None, SKWIR_RELEASE_KEYS_PASSPHRASE="short", **env))
        self.assertIn("commit it", self.cli("keys", tag=None, **env))
        self.assertEqual(folder.stat().st_mode & 0o777, 0o700)
        for name in ("ed25519", "slh-dsa-sha2-128s"):
            self.assertEqual((folder / f"{name}.pem").stat().st_mode & 0o777, 0o600)
            self.assertIn("ENCRYPTED PRIVATE KEY", (folder / f"{name}.pem").read_text())
            self.assertEqual(scrypt_of(folder / f"{name}.pem"), ["4000", "08", "10"])
        # Made beside, then put in place: nothing else left there.
        self.assertEqual(sorted(p.name for p in folder.iterdir()), ["ed25519.pem", "slh-dsa-sha2-128s.pem"])
        # Added after the keys listed before, never over them.
        added = listed.read_text().removeprefix(before).splitlines()
        self.assertEqual([line.split()[0] for line in added], ["ed25519", "slh-dsa-sha2-128s"])
        self.assertIn("never made over another", self.cli("keys", ok=False, tag=None, **env))
        self.assertEqual(len(listed.read_text().splitlines()), len(before.splitlines()) + 2)

    def test_keys_made_before_are_encrypted_again_by_the_same_passphrase(self):
        # Keys as `genpkey` encrypts them (PBKDF2, 2,048 iterations).
        folder = Path(self.temp.name) / "older"
        shutil.copytree(self.keys, folder)
        before = {name: (folder / f"{name}.pem").read_bytes() for name in ("ed25519", "slh-dsa-sha2-128s")}
        self.assertEqual(scrypt_of(folder / "ed25519.pem"), [])
        env = {"SKWIR_RELEASE_KEYS": str(folder)}
        self.assertIn("did not open", self.cli("keys", ok=False, tag=None, args=("--encrypt-again",),
                                               SKWIR_RELEASE_KEYS_PASSPHRASE="not theirs at all", **env))
        self.assertEqual({name: (folder / f"{name}.pem").read_bytes() for name in before}, before)
        self.assertIn("proven", self.cli("keys", tag=None, args=("--encrypt-again",), **env))
        for name in before:
            key = folder / f"{name}.pem"
            self.assertEqual(scrypt_of(key), ["4000", "08", "10"])
            self.assertEqual(key.stat().st_mode & 0o777, 0o600)
        self.assertEqual(sorted(p.name for p in folder.iterdir()), ["ed25519.pem", "slh-dsa-sha2-128s.pem"])
        self.assertIn("go with keys", self.cli("verify", ok=False, args=("--encrypt-again",)))

    def test_a_new_passphrase_takes_the_old_one_s_place(self):
        folder = Path(self.temp.name) / "changing"
        shutil.copytree(self.keys, folder)
        before = {name: (folder / f"{name}.pem").read_bytes() for name in ("ed25519", "slh-dsa-sha2-128s")}
        env = {"SKWIR_RELEASE_KEYS": str(folder)}
        new = "an entirely other passphrase"
        # The old one wrong: nothing changes, and it says so.
        self.assertIn("did not open", self.cli("keys", ok=False, tag=None, args=("--change-passphrase",),
                                               SKWIR_RELEASE_KEYS_OLD_PASSPHRASE="not theirs at all",
                                               SKWIR_RELEASE_KEYS_PASSPHRASE=new, **env))
        self.assertEqual({name: (folder / f"{name}.pem").read_bytes() for name in before}, before)
        # Opened by the old one, encrypted under scrypt by the new.
        old = PASSPHRASE
        self.assertIn("new passphrase", self.cli("keys", tag=None, args=("--change-passphrase",),
                                                 SKWIR_RELEASE_KEYS_OLD_PASSPHRASE=old,
                                                 SKWIR_RELEASE_KEYS_PASSPHRASE=new, **env))
        for name in before:
            self.assertEqual(scrypt_of(folder / f"{name}.pem"), ["4000", "08", "10"])
        # The old one opens them no more; an encrypting again by the same
        # passphrase says where to go when the one it is given is not theirs.
        said = self.cli("keys", ok=False, tag=None, args=("--encrypt-again",),
                        SKWIR_RELEASE_KEYS_PASSPHRASE=old, **env)
        self.assertIn("--change-passphrase", said)
        self.assertIn("proven", self.cli("keys", tag=None, args=("--encrypt-again",),
                                         SKWIR_RELEASE_KEYS_PASSPHRASE=new, **env))
        self.assertIn("one or the other", self.cli("keys", ok=False, tag=None,
                                                   args=("--encrypt-again", "--change-passphrase")))

    def test_dirty_source_and_wrong_tag_stop_before_checks(self):
        (self.root / "untracked").write_text("synthetic")
        self.assertIn("clean", self.cli("build", ok=False))
        (self.root / "untracked").unlink()
        self.git("commit", "--allow-empty", "-qm", "Different source")
        self.assertIn("Check out", self.cli("build", ok=False))
        self.assertEqual(self.calls("just"), [])

    def test_unreleased_and_disagreeing_metadata(self):
        changelog = self.root / "CHANGELOG.md"
        original = changelog.read_text()
        changelog.write_text(original.replace("2026-10-11", "unreleased"))
        self.assertIn("dated section", self.cli("metadata", ok=False))
        changelog.write_text(original.replace("2026-10-11", "2026-10-12"))
        self.assertIn("AppStream", self.cli("metadata", ok=False))
        changelog.write_text(original.replace("# Changes\n\n", "# Changes\n\n## Unreleased\n\n- More.\n\n"))
        self.assertIn("“## Unreleased” above 1.2.3", self.cli("metadata", ok=False))
        for target in ("docs/gone.md", "../outside.md"):
            changelog.write_text(original.replace("docs/HELP.md#on-a-mac", target))
            self.assertIn(f"not in the source: {target}", self.cli("metadata", ok=False))
        self.cli("metadata", ok=False, tag="v1.2.4")
        self.cli("metadata", ok=False, tag="v1.2.3;echo unsafe")
        changelog.write_text(original)
        # What the version's bump changes beside: Cargo.lock, which the
        # packages build `--locked` with, and the AUR's .SRCINFO.
        for path, said in (("Cargo.lock", "Cargo.lock names skwir 1.2.2, not 1.2.3"),
                           ("tools/package/aur/skwir-bin/.SRCINFO",
                            "tools/package/aur/skwir-bin/.SRCINFO's version disagrees")):
            stale = self.root / path
            kept = stale.read_text()
            stale.write_text(kept.replace('version = "1.2.3"', 'version = "1.2.2"').replace("= 1.2.3", "= 1.2.2"))
            self.assertIn(said, self.cli("metadata", ok=False))
            stale.write_text(kept)
        self.cli("metadata")

    def test_a_merged_package_is_merged_after_the_last_release_that_made_it(self):
        # The first version without a merged package's files (ADR-041) is
        # this release's or an earlier one's, and after the last release
        # that still made it: one whose table did not name it merged.
        table = self.root / "tools/package/packages"
        renamed = table.read_text()
        table.write_text(renamed.replace("1.2.3", "1.2.4"))
        self.assertIn("merges skwir-old from 1.2.4, after 1.2.3", self.cli("metadata", ok=False))
        # Two releases before this one: v1.2.1 without the table, v1.2.2
        # whose table merges skwir-older from 1.2.2.
        self.git("rm", "-qf", "tools/package/packages")
        self.git("commit", "-qm", "Before the table")
        self.git("tag", "-a", "v1.2.1", "-m", "Synthetic tag")
        older = "merged skwir-older skwir 1.2.2 deb\n"
        table.write_text("skwir skwir -\n" + older)
        self.git("add", ".")
        self.git("commit", "-qm", "The release before")
        self.git("tag", "-a", "v1.2.2", "-m", "Synthetic tag")
        table.write_text(renamed + older)
        self.cli("metadata")
        for text, said in ((renamed.replace("1.2.3", "1.2.2") + older,
                            "merges skwir-old from 1.2.2, but v1.2.2 still made it: say a version after 1.2.2"),
                           (renamed + older.replace("1.2.2", "1.2.1"),
                            "merges skwir-older from 1.2.1, but v1.2.1 still made it")):
            table.write_text(text)
            self.assertIn(said, self.cli("metadata", ok=False))

    def test_documents_name_the_release_or_no_version(self):
        readme, guide = self.root / "README.md", self.root / "docs/guide.md"
        readme.write_text("Releases are for Linux.\n\n```sh\nsudo apt install ./skwir_1.2.3-1_amd64.deb\n"
                          "./skwir-1.2.3-x86_64.AppImage\n```\n\nSkwir 1.2 under the GPL version 3.\n")
        guide.write_text("This guide is for Skwir on Linux, with Rust 1.96.\n")
        self.cli("metadata")
        for document, text, named in (
            (readme, "sudo dnf install ./skwir-media-1.2.2-1.x86_64.rpm\n", "1.2.2"),
            (readme, "tar -xzf skwir-1.2.2-linux-x86_64.tar.gz\n", "1.2.2"),
            (readme, "sudo apt install ./skwir*_1.2.2-1_amd64.deb\n", "1.2.2"),
            (readme, "sudo dnf install ./skwir*-1.2.2-1.x86_64.rpm\n", "1.2.2"),
            (guide, "This guide is for Skwir 1.1 on Linux.\n", "1.1"),
            (guide, "Version 1.2.4 is for Linux.\n", "1.2.4"),
        ):
            original = document.read_text()
            document.write_text(text)
            self.assertIn(f"{document.relative_to(self.root)} names {named}, not 1.2.3",
                          self.cli("metadata", ok=False))
            document.write_text(original)
        self.cli("metadata")

    def test_no_macos_sdk_stops_before_the_checks(self):
        (Path(self.env["XDG_DATA_HOME"]) / "skwir-build/macos-sdk/env.sh").unlink()
        self.assertIn("just macos-sdk", self.cli("build", ok=False))
        self.assertEqual(self.calls("just"), [])
        self.assertFalse(self.bundle.exists())

    def test_a_key_the_repositories_would_refuse_stops_before_the_checks(self):
        # Each as `just repositories` reads it (repository.py), before the
        # hour of checks and the builds: no secret part, a key that cannot
        # sign here, one valid for less than 180 days, a file that does not
        # read what the key signs.
        for flag, reason in (
            ("NO_SECRET_KEY", "F6EB0DC17B1A3E878C482DB30CF3A0EA48004329: its secret part is not in GnuPG's keyring"),
            ("CANNOT_SIGN", "F6EB0DC17B1A3E878C482DB30CF3A0EA48004329: gpg cannot sign with it here"
                            " (gpg: signing failed: No secret key)"),
            ("EXPIRES_SOON", "F6EB0DC17B1A3E878C482DB30CF3A0EA48004329 expires on"),
            ("OTHER_KEY", "tools/package/repository/skwir.asc: does not read what"
                          " F6EB0DC17B1A3E878C482DB30CF3A0EA48004329 signs"),
        ):
            with self.subTest(flag=flag):
                said = self.cli("build", ok=False, **{flag: "1"})
                self.assertIn(reason, said)
                self.assertIn("Release stopped", said)
                self.assertEqual(self.calls("just"), [])
                self.assertFalse(self.bundle.exists())

    def test_failed_checks_do_not_package(self):
        said = self.cli("build", ok=False, FAIL_RECIPE="frames-check")
        self.assertEqual(self.calls("just"), [[r] for r in GATE[:GATE.index("frames-check") + 1]])
        self.assertIn("release-check: frames-check failed after", said)
        self.assertFalse(self.bundle.exists())
        self.assertEqual(self.stamps(), {})

    def test_full_gate_stops_at_the_first_failure(self):
        (self.root / "target").mkdir()
        self.cli("check", ok=False, tag=None, FAIL_RECIPE="deny")
        self.assertEqual(self.calls("just"), [["lint-text"], ["deny"]])
        (self.root / "target/just-calls").unlink()
        said = self.cli("check", tag=None)
        self.assertEqual(self.calls("just"), [[r] for r in GATE])
        # Each says how long it took as it ends, then all of them.
        for number, name in enumerate(GATE, 1):
            self.assertIn(f"release-check: {name} passed in 0s ({number}/{len(GATE)})", said)
        self.assertIn("release-check passed in", said)

    def test_the_gate_leaves_out_the_bench_alone_when_asked(self):
        (self.root / "target").mkdir()
        self.cli("check", tag=None, SKWIR_RELEASE_SKIP="bench-check")
        self.assertEqual(self.calls("just"), [[r] for r in GATE if r != "bench-check"])
        (self.root / "target/just-calls").unlink()
        said = self.cli("check", ok=False, tag=None, SKWIR_RELEASE_SKIP="bench-check, test-all")
        self.assertIn("test-all is not left out of a release", said)
        self.assertFalse((self.root / "target/just-calls").exists())

    def test_a_bundle_built_without_the_bench_says_so_and_verifies(self):
        said = self.cli("build", SKWIR_RELEASE_SKIP="bench-check")
        self.assertIn("Left out of its checks, as its build was asked: bench-check", said)
        manifest = json.loads((self.bundle / "manifest.json").read_text())
        self.assertEqual(manifest["skipped"], ["bench-check"])
        self.assertNotIn("bench-check", manifest["checks"])
        self.assertIn("Left out of its checks", self.cli("verify"))
        # A bundle claiming to have left out what no release may is refused.
        manifest["skipped"] = ["test-all"]
        manifest["checks"] = [c for c in manifest["checks"] if c != "test-all"] + ["bench-check"]
        (self.bundle / "manifest.json").write_text(json.dumps(manifest))
        self.cli("verify", ok=False)

    def test_a_check_no_release_may_leave_out_stops_before_the_checks(self):
        said = self.cli("build", ok=False, SKWIR_RELEASE_SKIP="lint-all")
        self.assertIn("lint-all is not left out of a release", said)
        self.assertEqual(self.calls("just"), [])
        self.assertFalse(self.bundle.exists())

    def test_the_gate_runs_every_crate_under_wine_whatever_the_shell_narrowed(self):
        (self.root / "target").mkdir()
        # (Run directly, not by release.py, which would take the release
        # keys' passphrase out of what it starts.)
        narrowed = {**{k: v for k, v in self.env.items() if k != "SKWIR_RELEASE_KEYS_PASSPHRASE"},
                    "SKWIR_WINE_CRATES": "skwir-plugin-remote"}
        # The fake refuses a narrowed Wine gate...
        refused = subprocess.run([str(self.bin / "just"), "test-windows"], cwd=self.root, env=narrowed,
                                 capture_output=True, text=True)
        self.assertNotEqual(refused.returncode, 0, refused.stderr)
        (self.root / "target/just-calls").unlink()
        # ...which release-check, run from that shell, never runs.
        self.cli("check", tag=None, SKWIR_WINE_CRATES="skwir-plugin-remote")
        self.assertIn(["test-windows"], self.calls("just"))

    def test_the_gate_stamps_a_clean_commit_it_passed_on_alone(self):
        (self.root / "target").mkdir()
        (self.root / "untracked").write_text("synthetic")
        self.assertIn("the tree has changes, so this gate stamps no commit", self.cli("check", tag=None))
        self.assertEqual(self.stamps(), {})
        (self.root / "untracked").unlink()
        self.cli("check", ok=False, tag=None, FAIL_RECIPE="test-all")
        self.assertEqual(self.stamps(), {})
        # The first group alone (release-preflight) stamps nothing either,
        # and checks a tag's metadata first.
        self.forget_calls()
        self.assertIn("release-preflight: v1.2.3's metadata agrees", self.cli("check", args=["--first"]))
        self.assertEqual(self.calls("just"), [[r] for r in FIRST])
        self.assertEqual(self.stamps(), {})
        self.forget_calls()
        self.cli("check", ok=False, tag="v1.2.4", args=["--first"])
        self.assertEqual(self.calls("just"), [])
        said = self.cli("check", tag=None)
        head = self.git("rev-parse", "HEAD")
        self.assertIn(f"Stamped {head[:12]}", said)
        record = self.stamps()[head]
        self.assertEqual((record["commit"], record["checks"], list(record["durations"])), (head, GATE, GATE))
        self.assertNotIn("skipped", record)
        self.assertLessEqual(record["began"], record["ended"])

    def test_a_stamp_spares_the_build_the_gate_but_not_the_advisories(self):
        (self.root / "target").mkdir()
        self.cli("check", tag=None)
        head = self.git("rev-parse", "HEAD")
        self.forget_calls()
        said = self.cli("build")
        self.assertIn("the checks passed on this commit from", said)
        self.assertIn("deny runs again", said)
        self.assertEqual(self.calls("just"), AGAIN + PACKAGES)
        manifest = self.manifest()
        self.assertEqual(manifest["checks"], GATE)
        self.assertEqual((manifest["gate"]["commit"], manifest["gate"]["stamp"]), (head, True))
        self.assertEqual(manifest["gate"]["began"], self.stamps()[head]["began"])
        self.assertEqual(list(manifest["durations"]), ["deny"] + PACKAGED)
        self.assertIn("Its checks passed on this commit, from", said := self.cli("verify"))
        self.assertIn("by its stamp, and its build ran deny again", said)
        # Its record of the first group run again alone is refused.
        tampered = {**manifest, "durations": {**{c: 0 for c in FIRST}, **{c: 0 for c in PACKAGED}}}
        (self.bundle / "manifest.json").write_text(json.dumps(tampered))
        self.assertIn("durations disagree", self.cli("verify", ok=False))
        # The advisories failing stop the build all the same.
        shutil.rmtree(self.bundle)
        self.forget_calls()
        self.cli("build", ok=False, FAIL_RECIPE="deny")
        self.assertEqual(self.calls("just"), [["deny"]])
        self.assertFalse(self.bundle.exists())

    def test_a_stamp_counts_across_documents_alone(self):
        (self.root / "target").mkdir()
        self.cli("check", tag=None)
        stamped = self.git("rev-parse", "HEAD")
        (self.root / "docs/HELP.md").write_text("# Help, said better\n")
        (self.root / "docs/notes on a page.txt").write_text("synthetic\n")
        (self.root / "tools/package/aur/NOTES.md").write_text("synthetic\n")
        head = self.retag("Documents alone")
        self.forget_calls()
        self.cli("build")
        self.assertEqual(self.calls("just"), AGAIN + PACKAGES)
        self.assertEqual(self.manifest()["gate"]["commit"], stamped)
        self.assertIn(f"Its checks passed on {stamped[:12]}, documents alone changed since",
                      self.cli("verify"))
        # A version's bump is no document (Cargo.lock here): the whole gate
        # runs again, and stamps its commit.
        shutil.rmtree(self.bundle)
        lock = self.root / "Cargo.lock"
        lock.write_text(lock.read_text() + "\n")
        bumped = self.retag("Cargo.lock again")
        self.forget_calls()
        said = self.cli("build")
        self.assertIn(f"Stamp of {stamped[:12]} (0 h old): Cargo.lock changed since, so it does not count", said)
        self.assertNotIn(head, self.stamps())
        self.assertEqual(self.calls("just"), [[r] for r in GATE] + PACKAGES)
        self.assertEqual(self.manifest()["gate"]["commit"], bumped)
        self.assertIn(bumped, self.stamps())

    def test_a_stamp_old_or_leaving_out_more_than_the_build_does_not_count(self):
        (self.root / "target").mkdir()
        head = self.git("rev-parse", "HEAD")
        # A stamp that left the budgets out counts for a build that does too.
        self.cli("check", tag=None, SKWIR_RELEASE_SKIP="bench-check")
        self.assertEqual(self.stamps()[head]["skipped"], ["bench-check"])
        self.forget_calls()
        self.cli("build", SKWIR_RELEASE_SKIP="bench-check")
        self.assertEqual(self.calls("just"), AGAIN + PACKAGES)
        self.assertEqual(self.manifest()["skipped"], ["bench-check"])
        self.assertIn("Left out of its checks", self.cli("verify"))
        # ...and for no other: that one runs the whole gate, and stamps anew.
        shutil.rmtree(self.bundle)
        self.forget_calls()
        said = self.cli("build")
        self.assertIn("it left out bench-check, which this build does not, so it does not count", said)
        self.assertEqual(self.calls("just"), [[r] for r in GATE] + PACKAGES)
        self.assertNotIn("skipped", self.stamps()[head])
        # A stamp that ran the budgets counts for a build asked to leave
        # them out, and the release says they ran.
        shutil.rmtree(self.bundle)
        self.forget_calls()
        self.cli("build", SKWIR_RELEASE_SKIP="bench-check")
        self.assertEqual(self.calls("just"), AGAIN + PACKAGES)
        self.assertEqual(self.manifest()["checks"], GATE)
        self.assertNotIn("skipped", self.manifest())
        # One older than 72 hours, or not of this gate's checks, counts for none.
        path = self.root / f"target/release-checks/{head}.json"
        record = json.loads(path.read_text())
        for changed, said in (({"began": "2026-10-01T10:00:00Z", "ended": "2026-10-01T11:00:00Z"},
                               "a stamp counts for 72 h"),
                              ({"checks": ["lint-all", *GATE[1:]]}, "not a record of this gate's checks")):
            with self.subTest(said=said):
                path.write_text(json.dumps({**record, **changed}))
                shutil.rmtree(self.bundle)
                self.forget_calls()
                self.assertIn(said, self.cli("build"))
                self.assertEqual(self.calls("just"), [[r] for r in GATE] + PACKAGES)

    def test_a_bundle_says_where_its_checks_passed(self):
        self.cli("build")
        manifest = self.bundle / "manifest.json"
        original = json.loads(manifest.read_text())
        for changed, said in ((lambda m: m["gate"].update(commit="0" * 40), "neither its commit nor"),
                              (lambda m: m.pop("gate"), "does not say where its checks passed"),
                              (lambda m: m["gate"].pop("stamp"), "does not say where its checks passed"),
                              (lambda m: m["durations"].pop("package-try arch"), "durations disagree")):
            with self.subTest(said=said):
                tampered = json.loads(json.dumps(original))
                changed(tampered)
                manifest.write_text(json.dumps(tampered))
                self.assertIn(said, self.cli("verify", ok=False))

    def test_the_gate_lists_its_order_and_whether_a_stamp_counts(self):
        (self.root / "target").mkdir()
        said = self.cli("check", tag=None, args=["--list"])
        self.assertEqual(sorted(GATE, key=lambda n: re.search(rf"[0-9]\. {n}\s", said).start()), GATE)
        self.assertIn("no stamp counts; release-build would run the whole gate", said)
        self.assertEqual(self.calls("just"), [])
        self.cli("check", tag=None)
        said = self.cli("check", tag=None, args=["--list"])
        self.assertIn("the stamp of this commit counts; release-build would run deny alone", said)
        self.assertRegex(said, r"1\. lint-text +0s\n")
        self.assertIn("--first and --list go with check", self.cli("build", ok=False, args=["--list"]))

    def fake_git(self):
        """A rehearsal's push, recorded and sent nowhere; git itself else."""
        real = shutil.which("git")
        program = self.bin / "git"
        program.write_text(FAKE_GIT.replace("@GIT@", repr(real)))
        program.chmod(0o755)
        (self.root / "target").mkdir(exist_ok=True)

    def test_a_rehearsal_asks_github_for_its_checks_then_stamps_its_commit(self):
        self.fake_git()
        head, short = self.git("rev-parse", "HEAD"), self.git("rev-parse", "--short", "HEAD")
        branch = f"check/rehearse-{short}"
        said = self.cli("rehearse", tag="v1.2.3")
        # One branch, over HTTPS with gh's token; no tag goes with it.
        self.assertEqual(self.calls("git"), [[
            "-c", "credential.helper=", "-c", "credential.helper=!gh auth git-credential",
            "push", "--no-follow-tags", "https://github.com/example/skwir.git", f"{head}:refs/heads/{branch}",
            {"GH_HOST": "github.com", "GIT_TERMINAL_PROMPT": "0"}]])
        self.assertIn(["workflow", "run", "full.yml", "--repo", "example/skwir", "--ref", branch],
                      self.calls("gh"))
        self.assert_no_remote_changes()
        self.assertIn("release-rehearse: v1.2.3's metadata agrees", said)
        self.assertIn("https://github.com/example/skwir/actions/runs/4242", said)
        self.assertIn("gh run watch 4242 --repo example/skwir", said)
        # Said again after the hour of checks, with how to delete the branch.
        self.assertEqual(said.count(f"gh api -X DELETE repos/example/skwir/git/refs/heads/{branch}"), 2)
        self.assertEqual(self.calls("just"), [[r] for r in GATE])
        self.assertIn(head, self.stamps())

    def test_a_rehearsal_finds_its_run_where_gh_does_not_say_it(self):
        self.fake_git()
        said = self.cli("rehearse", tag=None, NO_RUN_URL="1")
        self.assertIn("gh run watch 4243 --repo example/skwir", said)
        self.assertTrue([c for c in self.calls("gh") if c[:2] == ["run", "list"]])

    def test_a_local_rehearsal_asks_nothing_of_github(self):
        self.fake_git()
        self.git("remote", "set-url", "origin", "ssh://example.invalid/elsewhere.git")
        self.cli("rehearse", tag=None, args=["--local"])
        self.assertEqual((self.calls("git"), self.calls("gh")), ([], []))
        self.assertEqual(self.calls("just"), [[r] for r in GATE])
        self.assertIn(self.git("rev-parse", "HEAD"), self.stamps())

    def test_a_rehearsal_stops_before_its_gate_where_it_cannot_ask_github(self):
        self.fake_git()
        (self.root / "untracked").write_text("synthetic")
        self.assertIn("commit or put aside every change first", self.cli("rehearse", ok=False, tag=None))
        (self.root / "untracked").unlink()
        self.cli("rehearse", ok=False, tag="v1.2.4")
        for env in ({"FAIL_REHEARSAL_PUSH": "1"}, {"FAIL_DISPATCH": "1"}):
            with self.subTest(env=env):
                self.cli("rehearse", ok=False, tag=None, **env)
        self.assertEqual(len(self.calls("git")), 2)
        self.git("remote", "set-url", "origin", "ssh://example.invalid/elsewhere.git")
        self.assertIn("origin must name", self.cli("rehearse", ok=False, tag=None))
        self.assertEqual((len(self.calls("git")), self.calls("just"), self.stamps()), (2, [], {}))
        # A gate failing after GitHub was asked says again how to clean up.
        self.git("remote", "set-url", "origin", "git@github.com:example/skwir.git")
        said = self.cli("rehearse", ok=False, tag=None, FAIL_RECIPE="smoke")
        self.assertEqual(said.count("gh api -X DELETE repos/example/skwir/git/refs/heads/check/rehearse-"), 2)
        self.assertEqual(self.stamps(), {})

    def test_extra_missing_assets_and_source_changes_leave_no_bundle(self):
        for flag in ("EXTRA_ASSET", "MISSING_ASSET", "CHANGE_SOURCE"):
            with self.subTest(flag=flag):
                self.cli("build", ok=False, **{flag: "1"})
                self.assertFalse(self.bundle.exists())
                self.git("checkout", "--", "CHANGELOG.md")

    def test_a_wrong_companion_checksum_leaves_no_bundle(self):
        self.assertIn("companion checksum", self.cli("build", ok=False, WRONG_COMPANION="1"))
        self.assertFalse(self.bundle.exists())

    def test_an_update_json_that_disagrees_leaves_no_bundle(self):
        self.assertIn("update.json disagrees", self.cli("build", ok=False, BAD_UPDATE="1"))
        self.assertIn("update.json's program is not the tarball's",
                      self.cli("build", ok=False, BAD_UPDATE="binary"))
        self.assertIn("says it is another set", self.cli("build", ok=False, BAD_UPDATE="from"))
        self.assertFalse(self.bundle.exists())

    def test_modified_assets_refuse_upload_before_gh(self):
        self.cli("build")
        image = self.bundle / "skwir-1.2.3-x86_64.AppImage"
        image.write_bytes(b"tampered")
        self.assertIn("asset changed", self.cli("upload", ok=False))
        self.assertEqual(self.calls("gh"), [])

    def test_checksum_and_manifest_corruption(self):
        self.cli("build")
        manifest = self.bundle / "manifest.json"
        original = manifest.read_text()
        data = json.loads(original)
        data["checks"] = []
        manifest.write_text(json.dumps(data))
        self.cli("verify", ok=False)
        manifest.write_text(original)
        (self.bundle / "SHA256SUMS").write_text("wrong checksum list\n")
        self.cli("upload", ok=False)
        self.assertEqual(self.calls("gh"), [])

    def test_remote_mismatch_published_immutable_and_unknown_assets_refused(self):
        self.cli("build")
        for flags in ({"WRONG_REMOTE": "1"}, {"EXISTING": "1", "PUBLISHED": "1"},
                      {"EXISTING": "1", "IMMUTABLE": "1"}, {"EXISTING": "1", "REMOTE_EXTRA": "1"}):
            with self.subTest(flags=flags):
                self.cli("upload", ok=False, **flags)
                self.assert_no_remote_changes()

    def test_create_draft_with_exact_assets_and_annotated_remote_tag(self):
        self.cli("build")
        self.cli("upload", ANNOTATED="1", GH_HOST="example.invalid")
        mutations = [c for c in self.calls("gh") if c[0] == "release"]
        self.assertEqual([c[1] for c in mutations], ["create", "upload", "edit"])
        self.assertIn("--draft", mutations[0])
        self.assertIn("--verify-tag", mutations[0])
        self.assertIn("--draft=true", mutations[-1])
        self.assertEqual({Path(p).name for p in mutations[1][6:]},
                         {p.name for p in self.bundle.iterdir()})
        self.assertEqual((self.bundle / "notes.md").read_text(), NOTES)
        self.assertEqual(mutations[0][-1], "--notes=" + POSTED)
        self.assertEqual(mutations[-1][-1], "--notes=" + POSTED)

    def test_the_steps_after_the_build_read_the_tag_whatever_head(self):
        self.cli("build")
        tagged = self.git("rev-parse", "HEAD")
        # main moves on: another version, notes above the release's, which
        # the tag's metadata would refuse, and a change not committed.
        (self.root / "Cargo.toml").write_text('[workspace.package]\nversion = "1.2.4"\n')
        changelog = self.root / "CHANGELOG.md"
        changelog.write_text(changelog.read_text().replace("# Changes\n", "# Changes\n\n## Unreleased\nNext.\n", 1))
        self.git("commit", "-qam", "Next version")
        (self.root / "docs/HELP.md").write_text("# Help, changed\n")
        (self.root / "untracked").write_text("synthetic")
        self.assertIn("Its checks passed on this commit", self.cli("verify"))
        self.cli("upload")
        mutations = [c for c in self.calls("gh") if c[0] == "release"]
        self.assertEqual([c[1] for c in mutations], ["create", "upload", "edit"])
        self.assertEqual(mutations[-1][-1], "--notes=" + POSTED)
        self.assertFalse([p for p in (self.root / "target").iterdir() if p.name.startswith(".v1.2.3-")])
        # A bundle not of the tag's commit is refused as before.
        self.git("tag", "-fa", "v1.2.3", "-m", "Synthetic tag", self.git("commit-tree", f"{tagged}^{{tree}}",
                                                                         "-p", tagged, "-m", "Same files"))
        self.assertIn("Bundle identity", self.cli("verify", ok=False))
        self.assertIn("No tag v1.2.4 here", self.cli("verify", ok=False, tag="v1.2.4"))
        # A build still reads the working tree, the tag's checked out alone.
        self.cli("build", ok=False)

    def test_the_page_shows_a_section_above_its_details_and_links_to_them(self):
        changelog = self.root / "CHANGELOG.md"
        changelog.write_text("# Changes\n\n## 1.2.3 (2026-10-11)\n\nSummary,\nwrapped.\n\n- One highlight.\n"
                             "\n```\n### All changes\n```\n\n### All changes\n\n- Every change, in full.\n"
                             "\n## 1.2.2 (2026-10-10)\nOld notes.\n")
        self.git("commit", "-qam", "A release page")
        self.git("tag", "-fa", "v1.2.3", "-m", "Synthetic tag")
        self.cli("build")
        self.assertIn("- Every change, in full.\n", (self.bundle / "notes.md").read_text())
        self.cli("upload")
        mutations = [c for c in self.calls("gh") if c[0] == "release"]
        self.assertEqual(mutations[-1][-1], "--notes=Summary, wrapped.\n\n- One highlight.\n"
                         "\n```\n### All changes\n```\n\n**Full details**: [CHANGELOG.md]"
                         "(https://github.com/example/skwir/blob/v1.2.3/CHANGELOG.md#123-2026-10-11)\n")
        # A page or details left empty stops the release.
        for section in ("### All changes\n\n- Every change.\n", "Summary.\n\n### All changes\n"):
            changelog.write_text("# Changes\n\n## 1.2.3 (2026-10-11)\n\n" + section)
            self.assertIn("All changes", self.cli("metadata", ok=False))

    def test_update_draft_and_retry_failed_upload(self):
        self.cli("build")
        self.cli("upload", ok=False, EXISTING="1", FAIL_UPLOAD="1")
        self.assertFalse([c for c in self.calls("gh") if c[:2] == ["release", "edit"]])
        self.cli("upload", EXISTING="1")
        self.assertFalse([c for c in self.calls("gh") if c[:2] == ["release", "create"]])
        self.assertTrue([c for c in self.calls("gh") if c[:2] == ["release", "edit"]])

    def test_remote_digest_mismatch_fails_before_notes_update(self):
        self.cli("build")
        self.assertIn("SHA256 digests disagree", self.cli("upload", ok=False, WRONG_DIGEST="1"))
        self.assertFalse([c for c in self.calls("gh") if c[:2] == ["release", "edit"]])

    def test_distribution_outputs_are_fresh_and_only_copied_after_checks(self):
        # Exercise the real package root orchestrator, stubbing only namespace
        # entry. No network, package manager or privileged operation is used.
        package_script = self.root / "tools/package/try.sh"
        shutil.copyfile(TRY_SCRIPT, package_script)
        test_home = Path(self.temp.name) / "home"
        roots = test_home / ".cache/skwir-tests/roots"
        builder = roots / "debian-build"
        builder.mkdir(parents=True)
        (builder / ".skwir-prepared").touch()
        stale = builder / "build/target/debian/skwir_0.9.0-1_amd64.deb"
        stale.parent.mkdir(parents=True)
        stale.write_bytes(b"old version")
        rootfs = Path(self.temp.name) / "rootfs"
        for directory in ("root", "etc/apt/apt.conf.d"):
            (rootfs / directory).mkdir(parents=True)
        with tarfile.open(roots / "debian.rootfs.tar.xz", "w:xz") as archive:
            archive.add(rootfs, arcname=".")
        fake = self.bin / "bwrap"
        fake.write_text(r'''#!/usr/bin/env python3
import os, pathlib, sys
args = sys.argv[1:]
root = pathlib.Path(args[args.index('--bind') + 1])
if 'cd /src && tools/package/deb.sh' in args:
    made = root / 'build/target/debian'
    assert not made.exists(), 'stale package outputs reached the build'
    made.mkdir(parents=True)
    for name in ['skwir', 'skwir-media']:
        (made / f'{name}_1.2.3-1_amd64.deb').write_bytes(b'synthetic package')
if '/tools/package/linux/prepare.sh' in args:
    with (root / 'prepared').open('a') as log:
        log.write('prepared\n')
if '/tools/package/linux/check.sh' in args and os.getenv('FAIL_PACKAGE_CHECK'):
    sys.exit(1)
''')
        fake.chmod(0o755)
        output = Path(self.temp.name) / "verified packages"
        for fail in (True, False):
            result = subprocess.run(["sh", str(package_script), "debian"], cwd=self.root,
                                    env={**self.env, "HOME": str(test_home),
                                         "SKWIR_PACKAGE_OUT": str(output),
                                         "FAIL_PACKAGE_CHECK": "1" if fail else ""},
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode == 0, not fail, result.stdout + result.stderr)
            self.assertFalse(stale.exists())
            self.assertEqual({p.name for p in output.iterdir()}, set() if fail else
                             {"skwir_1.2.3-1_amd64.deb", "skwir-media_1.2.3-1_amd64.deb"})
        # The kept root was not unpacked again, and each try brought it up
        # to date: a library added to the lists since reaches it.
        self.assertEqual((builder / "prepared").read_text(), "prepared\n" * 2)


if __name__ == "__main__":
    unittest.main()
