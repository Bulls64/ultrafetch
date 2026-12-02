#!/usr/bin/env python3
"""Writes the package manager files for one Ultrafetch release.

Scoop, winget, Homebrew and the AUR each want a description of the release
with the address and SHA-256 checksum of every download. This script reads
the release files in a folder, computes their checksums, and writes the
four sets of files into one zip, ready to submit (see packaging/README.md).

    python3 packaging/generate.py --version 0.2.0 --repo Bulls64/ultrafetch \\
        --dist dist --out dist/ultrafetch-0.2.0-packaging.zip

Only the Python standard library is used, so it runs as it is on GitHub's
machines and on any computer with Python 3.8 or newer.
"""

import argparse
import datetime
import hashlib
import json
import pathlib
import sys
import zipfile

DESCRIPTION = "Fast, lightweight system information tool for the terminal"
NAME = "ultrafetch"
WINGET_ID = "Bulls64.Ultrafetch"
PUBLISHER = "Bulls64"


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


class Release:
    def __init__(self, version, repo, dist):
        self.version = version
        self.repo = repo
        self.dist = pathlib.Path(dist)
        self.home = f"https://github.com/{repo}"
        self.base = f"{self.home}/releases/download/v{version}"
        self.missing = []

    def file(self, name):
        """(address, checksum) of a release file, or a note that it is missing."""
        path = self.dist / name
        if not path.is_file():
            if name not in self.missing:
                self.missing.append(name)
            return f"{self.base}/{name}", "MISSING"
        return f"{self.base}/{name}", sha256(path)


def scoop(r):
    v = r.version
    arch = {}
    for key, a in (("64bit", "x64"), ("arm64", "arm64")):
        url, digest = r.file(f"{NAME}-{v}-windows-{a}.zip")
        arch[key] = {"url": url, "hash": digest}
    auto = {key: {"url": f"{r.home}/releases/download/v$version/{NAME}-$version-windows-{a}.zip"} for key, a in (("64bit", "x64"), ("arm64", "arm64"))}
    manifest = {
        "version": v,
        "description": DESCRIPTION,
        "homepage": r.home,
        "license": "MIT",
        "architecture": arch,
        "bin": f"{NAME}.exe",
        "checkver": "github",
        "autoupdate": {"architecture": auto},
    }
    return {"scoop/ultrafetch.json": json.dumps(manifest, indent=4) + "\n"}


def winget(r):
    v = r.version
    head = f"PackageIdentifier: {WINGET_ID}\nPackageVersion: {v}\n"
    tail = "ManifestVersion: 1.6.0\n"
    installers = []
    for a in ("x64", "arm64"):
        url, digest = r.file(f"{NAME}-{v}-windows-{a}-setup.exe")
        # The installer asks for the scope unless told; these switches answer it.
        for scope, switch in (("user", "/CURRENTUSER"), ("machine", "/ALLUSERS")):
            installers.append(
                f"- Architecture: {a}\n"
                f"  Scope: {scope}\n"
                f"  InstallerUrl: {url}\n"
                f"  InstallerSha256: {digest.upper()}\n"
                f"  InstallerSwitches:\n"
                f"    Custom: {switch}\n"
            )
    files = {
        f"winget/{WINGET_ID}.yaml": f"{head}DefaultLocale: en-US\nManifestType: version\n{tail}",
        f"winget/{WINGET_ID}.installer.yaml": (
            f"{head}InstallerType: inno\nUpgradeBehavior: install\nCommands:\n- {NAME}\n"
            f"ReleaseDate: {datetime.date.today().isoformat()}\nInstallers:\n" + "".join(installers) + f"ManifestType: installer\n{tail}"
        ),
        f"winget/{WINGET_ID}.locale.en-US.yaml": (
            f"{head}PackageLocale: en-US\nPublisher: {PUBLISHER}\nPublisherUrl: https://github.com/{PUBLISHER}\n"
            f"PackageName: Ultrafetch\nPackageUrl: {r.home}\nLicense: MIT\nLicenseUrl: {r.home}/blob/v{v}/LICENSE\n"
            f"ShortDescription: {DESCRIPTION}\nTags:\n- cli\n- fetch\n- system-information\n"
            f"ReleaseNotesUrl: {r.home}/releases/tag/v{v}\nManifestType: defaultLocale\n{tail}"
        ),
    }
    return files


def homebrew(r):
    v = r.version

    def block(system, arch):
        url, digest = r.file(f"{NAME}-{v}-{system}-{arch}.tar.gz")
        return f'      url "{url}"\n      sha256 "{digest}"\n'

    formula = f'''class Ultrafetch < Formula
  desc "{DESCRIPTION}"
  homepage "{r.home}"
  version "{v}"
  license "MIT"

  on_macos do
    on_arm do
{block("macos", "aarch64")}    end
    on_intel do
{block("macos", "x86_64")}    end
  end

  on_linux do
    on_arm do
{block("linux", "aarch64")}    end
    on_intel do
{block("linux", "x86_64")}    end
  end

  def install
    bin.install "{NAME}"
    man1.install "{NAME}.1"
    generate_completions_from_executable(bin/"{NAME}", "--completions")
  end

  test do
    assert_match version.to_s, shell_output("#{{bin}}/{NAME} --version")
  end
end
'''
    return {"homebrew/ultrafetch.rb": formula}


def aur(r):
    v = r.version
    pkg = f"{NAME}-bin"
    sums = {a: r.file(f"{NAME}-{v}-linux-{a}.tar.gz")[1] for a in ("x86_64", "aarch64")}
    source = {a: f"{NAME}-{v}-{a}.tar.gz::{r.base}/{NAME}-{v}-linux-{a}.tar.gz" for a in ("x86_64", "aarch64")}
    pkgbuild = f'''# Maintainer: {PUBLISHER} <https://github.com/{PUBLISHER}>
pkgname={pkg}
pkgver={v}
pkgrel=1
pkgdesc="{DESCRIPTION}"
arch=('x86_64' 'aarch64')
url="{r.home}"
license=('MIT')
depends=('glibc')
provides=('{NAME}')
conflicts=('{NAME}')
source_x86_64=("{source["x86_64"].replace(v, "$pkgver")}")
source_aarch64=("{source["aarch64"].replace(v, "$pkgver")}")
sha256sums_x86_64=('{sums["x86_64"]}')
sha256sums_aarch64=('{sums["aarch64"]}')

package() {{
  cd "{NAME}-$pkgver-linux-$CARCH"
  install -Dm755 {NAME} "$pkgdir/usr/bin/{NAME}"
  install -Dm644 {NAME}.1 "$pkgdir/usr/share/man/man1/{NAME}.1"
  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
  install -Dm644 README.md "$pkgdir/usr/share/doc/$pkgname/README.md"
  install -d "$pkgdir/usr/share/bash-completion/completions" \\
    "$pkgdir/usr/share/zsh/site-functions" "$pkgdir/usr/share/fish/vendor_completions.d"
  ./{NAME} --completions bash > "$pkgdir/usr/share/bash-completion/completions/{NAME}"
  ./{NAME} --completions zsh > "$pkgdir/usr/share/zsh/site-functions/_{NAME}"
  ./{NAME} --completions fish > "$pkgdir/usr/share/fish/vendor_completions.d/{NAME}.fish"
}}
'''
    # The AUR also wants .SRCINFO, which makepkg would write; it is plain
    # text derived from the PKGBUILD above.
    srcinfo = (
        f"pkgbase = {pkg}\n\tpkgdesc = {DESCRIPTION}\n\tpkgver = {v}\n\tpkgrel = 1\n\turl = {r.home}\n"
        f"\tarch = x86_64\n\tarch = aarch64\n\tlicense = MIT\n\tdepends = glibc\n\tprovides = {NAME}\n\tconflicts = {NAME}\n"
        f"\tsource_x86_64 = {source['x86_64']}\n\tsha256sums_x86_64 = {sums['x86_64']}\n"
        f"\tsource_aarch64 = {source['aarch64']}\n\tsha256sums_aarch64 = {sums['aarch64']}\n\npkgname = {pkg}\n"
    )
    return {"aur/PKGBUILD": pkgbuild, "aur/.SRCINFO": srcinfo}


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("--version", required=True, help="release version, without the leading v")
    p.add_argument("--repo", required=True, help="GitHub repository, as owner/name")
    p.add_argument("--dist", required=True, help="folder holding the release files")
    p.add_argument("--out", required=True, help="zip file to write")
    p.add_argument("--allow-missing", action="store_true", help="write the files even if some downloads are missing")
    a = p.parse_args(argv)

    r = Release(a.version.lstrip("v"), a.repo, a.dist)
    files = {}
    for make in (scoop, winget, homebrew, aur):
        files.update(make(r))
    if r.missing and not a.allow_missing:
        sys.exit("missing release files: " + ", ".join(r.missing))

    out = pathlib.Path(a.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for name, text in sorted(files.items()):
            z.writestr(name, text)
    print(f"Wrote {out} ({len(files)} files)")
    for name in r.missing:
        print(f"warning: {name} is missing; its checksum reads MISSING", file=sys.stderr)


if __name__ == "__main__":
    main()
