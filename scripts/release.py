#!/usr/bin/env python3
"""Keeps Ultrafetch's version consistent and checks a release before it ships.

The version is written in five places: Cargo.toml (the reference),
Cargo.lock, the Windows installer script's default, the man page and the top
entry of CHANGELOG.md. Two commands:

  check     Checks that they agree. With --tag (a release), the changelog entry
            must carry a date instead of "unreleased" and the tag must match.
            With --dist, checks the release files too: every expected file is
            there, each archive holds the binary, README, licence and man page,
            each binary carries this version, and SHA256SUMS.txt matches.

  prepare   Sets a version and the release date in all five places, for the
            commit that will be tagged.

  python3 scripts/release.py check
  python3 scripts/release.py check --tag v0.2.0 --dist dist
  python3 scripts/release.py prepare 0.2.0 [--date 2026-12-01]

Only the Python standard library is used.
"""

import argparse
import datetime
import hashlib
import io
import pathlib
import re
import sys
import tarfile
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
NAME = "ultrafetch"

# Where the version is written: file, pattern whose group 1 is the version.
PLACES = {
    "Cargo.toml": r'(?m)^version\s*=\s*"([^"]+)"',
    "Cargo.lock": r'(?m)^name = "ultrafetch"\nversion = "([^"]+)"',
    "installer/ultrafetch.iss": r'(?m)^\s*#define AppVersion "([^"]+)"',
    "docs/ultrafetch.1": r'(?m)^\.TH ULTRAFETCH 1 \S+ "ultrafetch ([^"]+)"',
    "CHANGELOG.md": r"(?m)^## (\S+) — ",
}
CHANGELOG_TOP = re.compile(r"(?m)^## (\S+) — (.+)$")

# Release files and what each archive must hold.
ARCHIVES = {
    "windows": [f"{NAME}-{{v}}-windows-{a}{ext}" for a in ("x64", "arm64") for ext in ("-setup.exe", ".zip")],
    "linux": [f"{NAME}-{{v}}-linux-{a}.tar.gz" for a in ("x86_64", "aarch64")],
    "macos": [f"{NAME}-{{v}}-macos-{a}.tar.gz" for a in ("aarch64", "x86_64")],
    "android": [f"{NAME}-{{v}}-android-{a}.tar.gz" for a in ("aarch64", "x86_64")],
    # Native packages, made by packaging/bsd-package.sh.
    "openbsd": [f"{NAME}-{{v}}-openbsd-amd64.tgz"],
    "netbsd": [f"{NAME}-{{v}}-netbsd-amd64.tgz"],
}
PKG_MEMBERS = {"+CONTENTS", f"bin/{NAME}", f"man/man1/{NAME}.1"}
TAR_MEMBERS = {NAME, "README.md", "LICENSE", f"{NAME}.1"}
ZIP_MEMBERS = {f"{NAME}.exe", "README.md", "LICENSE"}


def read(rel):
    return (ROOT / rel).read_text(encoding="utf-8-sig")


def versions():
    found = {}
    for rel, pattern in PLACES.items():
        m = re.search(pattern, read(rel))
        found[rel] = m.group(1) if m else None
    return found


def sha256(data):
    return hashlib.sha256(data).hexdigest()


class Report:
    def __init__(self):
        self.errors = 0

    def ok(self, msg):
        print(f"ok    {msg}")

    def fail(self, msg):
        print(f"FAIL  {msg}")
        self.errors += 1

    def note(self, msg):
        print(f"note  {msg}")


def check_binary(r, label, data, version, windows=False):
    """The --version text is stored as is in the binary."""
    if f"{NAME}-cli v{version}".encode() in data:
        r.ok(f"{label}: binary is version {version}")
    else:
        r.fail(f"{label}: binary does not carry version {version}")
    magic = b"MZ" if windows else b"\x7fELF"
    # macOS binaries are Mach-O.
    if not windows and data[:4] in (b"\xcf\xfa\xed\xfe", b"\xca\xfe\xba\xbe"):
        magic = data[:4]
    if not data.startswith(magic):
        r.fail(f"{label}: not an executable for its system")


def check_dist(r, dist, version, platforms):
    dist = pathlib.Path(dist)
    expected = [f.format(v=version) for p in platforms for f in ARCHIVES[p]]
    for name in expected:
        path = dist / name
        if not path.is_file():
            r.fail(f"{name} missing")
            continue
        data = path.read_bytes()
        if name.endswith(".tgz"):
            # A pkg_add package: its packing list, then the files under the prefix.
            with tarfile.open(fileobj=io.BytesIO(data)) as t:
                members = {m.name.removeprefix("./"): m for m in t.getmembers() if m.isfile()}
                missing = PKG_MEMBERS - set(members)
                if missing:
                    r.fail(f"{name}: package without {sorted(missing)}")
                    continue
                check_binary(r, name, t.extractfile(members[f"bin/{NAME}"]).read(), version)
        elif name.endswith(".tar.gz"):
            top = name[: -len(".tar.gz")]
            with tarfile.open(fileobj=io.BytesIO(data)) as t:
                members = {m.name: m for m in t.getmembers() if m.isfile()}
                inside = {n.split("/", 1)[1] for n in members if n.startswith(top + "/")}
                missing = TAR_MEMBERS - inside
                if missing or len(inside) != len(members):
                    r.fail(f"{name}: missing {sorted(missing)} or files outside {top}/")
                    continue
                exe = members[f"{top}/{NAME}"]
                if not exe.mode & 0o111:
                    r.fail(f"{name}: {NAME} is not executable")
                check_binary(r, name, t.extractfile(exe).read(), version)
        elif name.endswith(".zip"):
            with zipfile.ZipFile(io.BytesIO(data)) as z:
                missing = ZIP_MEMBERS - set(z.namelist())
                if missing:
                    r.fail(f"{name}: missing {sorted(missing)}")
                    continue
                check_binary(r, name, z.read(f"{NAME}.exe"), version, windows=True)
        elif name.endswith(".exe"):
            # The installer compresses the program, so only its own header is checked.
            if not data.startswith(b"MZ"):
                r.fail(f"{name}: not a Windows program")
            else:
                r.ok(f"{name}: Windows installer")

    sums = dist / "SHA256SUMS.txt"
    if not sums.is_file():
        r.fail("SHA256SUMS.txt missing")
        return
    before = r.errors
    listed = {}
    for line in sums.read_text().splitlines():
        if line.strip():
            digest, file = line.split(maxsplit=1)
            listed[file.lstrip("*")] = digest
    for name in expected:
        if name not in listed:
            r.fail(f"SHA256SUMS.txt does not list {name}")
    for file, digest in listed.items():
        path = dist / file
        if not path.is_file():
            r.fail(f"SHA256SUMS.txt lists {file}, which is missing")
        elif sha256(path.read_bytes()) != digest:
            r.fail(f"checksum of {file} does not match SHA256SUMS.txt")
    if r.errors == before:
        r.ok(f"SHA256SUMS.txt matches its {len(listed)} files")


def cmd_check(a):
    r = Report()
    found = versions()
    version = found["Cargo.toml"]
    for rel, v in found.items():
        if v is None:
            r.fail(f"{rel}: version not found")
        elif v != version:
            r.fail(f"{rel}: version {v}, but Cargo.toml says {version}")
        else:
            r.ok(f"{rel}: {v}")

    m = CHANGELOG_TOP.search(read("CHANGELOG.md"))
    status = m.group(2).strip() if m else ""
    dated = re.fullmatch(r"\d{4}-\d{2}-\d{2}", status) is not None
    if a.tag:
        if a.tag.lstrip("v") != version:
            r.fail(f"tag {a.tag} does not match version {version}")
        else:
            r.ok(f"tag {a.tag}")
        if dated:
            r.ok(f"CHANGELOG.md: {version} released {status}")
        else:
            r.fail(f'CHANGELOG.md: {version} is "{status}"; run: python3 scripts/release.py prepare {version}')
    elif dated:
        r.ok(f"CHANGELOG.md: {version} released {status}")
    else:
        r.note(f'CHANGELOG.md: {version} is "{status}" (fine until it is released)')

    if a.dist:
        platforms = a.platforms.split(",") if a.platforms else list(ARCHIVES)
        unknown = set(platforms) - set(ARCHIVES)
        if unknown:
            sys.exit(f"unknown platforms: {', '.join(sorted(unknown))}")
        check_dist(r, a.dist, version, platforms)

    print()
    print("All checks passed." if r.errors == 0 else f"{r.errors} check(s) failed.")
    return 1 if r.errors else 0


def cmd_prepare(a):
    version = a.version.lstrip("v")
    if not re.fullmatch(r"\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?", version):
        sys.exit(f"not a version: {a.version}")
    date = a.date or datetime.date.today().isoformat()
    datetime.date.fromisoformat(date)

    def update(rel, pattern, repl):
        path = ROOT / rel
        raw = path.read_bytes()
        bom = raw.startswith(b"\xef\xbb\xbf")
        text = raw.decode("utf-8-sig")
        new, n = re.subn(pattern, repl, text, count=1)
        if n != 1:
            sys.exit(f"{rel}: version not found")
        if new != text:
            path.write_bytes((b"\xef\xbb\xbf" if bom else b"") + new.encode("utf-8"))
            print(f"updated {rel}")

    update("Cargo.toml", r'(?m)^(version\s*=\s*")[^"]+(")', rf"\g<1>{version}\g<2>")
    update("Cargo.lock", r'(?m)^(name = "ultrafetch"\nversion = ")[^"]+(")', rf"\g<1>{version}\g<2>")
    update("installer/ultrafetch.iss", r'(?m)^(\s*#define AppVersion ")[^"]+(")', rf"\g<1>{version}\g<2>")
    update("docs/ultrafetch.1", r'(?m)^\.TH ULTRAFETCH 1 \S+ "ultrafetch [^"]+"', f'.TH ULTRAFETCH 1 {date} "ultrafetch {version}"')
    # The top entry becomes this version, released today; a dated entry for
    # another version stays as it is and a new entry goes above it.
    text = read("CHANGELOG.md")
    m = CHANGELOG_TOP.search(text)
    if m and (m.group(1) == version or not re.fullmatch(r"\d{4}-\d{2}-\d{2}", m.group(2).strip())):
        update("CHANGELOG.md", r"(?m)^## \S+ — .+$", f"## {version} — {date}")
    else:
        head = text.split("\n## ", 1)
        new = head[0].rstrip() + f"\n\n## {version} — {date}\n\n" + ("## " + head[1] if len(head) > 1 else "")
        (ROOT / "CHANGELOG.md").write_text(new, encoding="utf-8")
        print("updated CHANGELOG.md (new entry: fill it in)")
    print(f"\nNext: commit, then tag and push: git tag v{version} && git push origin v{version}")
    return 0


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("check", help="check versions, and release files with --dist")
    c.add_argument("--tag", help="release tag, such as v0.2.0")
    c.add_argument("--dist", help="folder holding the release files")
    c.add_argument("--platforms", help="comma-separated subset of: " + ", ".join(ARCHIVES))
    c.set_defaults(func=cmd_check)
    pr = sub.add_parser("prepare", help="set a version and today's date everywhere")
    pr.add_argument("version")
    pr.add_argument("--date", help="release date, YYYY-MM-DD (default: today)")
    pr.set_defaults(func=cmd_prepare)
    a = p.parse_args(argv)
    sys.exit(a.func(a))


if __name__ == "__main__":
    main()
