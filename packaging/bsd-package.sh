#!/bin/sh
# Native packages for OpenBSD and NetBSD, made with the system's own
# pkg_create, so that pkg_add installs Ultrafetch and pkg_delete removes it.
# It must run on the system the package is for, as root for "test".
#
#   sh packaging/bsd-package.sh build target/release/ultrafetch dist
#       writes dist/ultrafetch-<version>-<openbsd|netbsd>-<arch>.tgz
#   sh packaging/bsd-package.sh test dist/ultrafetch-<version>-<os>-<arch>.tgz
#       installs it with pkg_add, checks what it installed, removes it
#
# The package holds the binary, the man page, the README, licence and
# changelog, and the bash, zsh and fish completions, under the system's
# prefix for packages: /usr/local on OpenBSD, /usr/pkg on NetBSD.

set -eu

name=ultrafetch
comment="Fast, lightweight system information tool for the terminal"
homepage="https://github.com/Bulls64/ultrafetch"

os=$(uname -s)
case $os in
    OpenBSD) prefix=/usr/local ;;
    NetBSD) prefix=/usr/pkg ;;
    *) echo "this script makes OpenBSD and NetBSD packages; this system is $os" >&2; exit 2 ;;
esac
system=$(echo "$os" | tr '[:upper:]' '[:lower:]')

build() {
    bin=$1
    out=$2
    version=$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' Cargo.toml | head -n 1)
    [ -n "$version" ] || { echo "version not found in Cargo.toml" >&2; exit 1; }
    arch=$(uname -m)

    work=$(mktemp -d "${TMPDIR:-/tmp}/$name-pkg.XXXXXX")
    trap 'rm -rf "$work"' EXIT INT TERM
    root=$work/root$prefix

    # The files, laid out as they will be installed.
    install -d "$root/bin" "$root/man/man1" "$root/share/doc/$name" \
        "$root/share/bash-completion/completions" "$root/share/zsh/site-functions" \
        "$root/share/fish/vendor_completions.d"
    install -m 755 "$bin" "$root/bin/$name"
    install -m 644 docs/$name.1 "$root/man/man1/$name.1"
    install -m 644 README.md LICENSE CHANGELOG.md "$root/share/doc/$name/"
    "$bin" --completions bash >"$root/share/bash-completion/completions/$name"
    "$bin" --completions zsh >"$root/share/zsh/site-functions/_$name"
    "$bin" --completions fish >"$root/share/fish/vendor_completions.d/$name.fish"
    chmod 644 "$root/share/bash-completion/completions/$name" \
        "$root/share/zsh/site-functions/_$name" "$root/share/fish/vendor_completions.d/$name.fish"

    desc="Ultrafetch prints a summary of the machine (operating system, processor,
graphics, memory, disks and more) beside the logo of the operating system,
in the terminal, in a few milliseconds. Written in Rust.
$homepage"
    pkg=$work/$name-$version.tgz
    if [ "$os" = OpenBSD ]; then
        # pkg_add takes the package's name from its file name and refuses a
        # package whose name inside differs, so the package is named after
        # the file: version 0.2.0 with the flavors "openbsd" and the arch.
        # pkg_info and pkg_delete still know it as plain "ultrafetch".
        pkg=$work/$name-$version-$system-$arch.tgz
    fi

    if [ "$os" = OpenBSD ]; then
        # Packing list: paths relative to the prefix; a directory ends with /.
        # Directories outside the base system's tree are the package's own.
        cat >"$work/plist" <<EOF
@comment $name $version
@bin bin/$name
@man man/man1/$name.1
share/bash-completion/
share/bash-completion/completions/
share/bash-completion/completions/$name
share/doc/$name/
share/doc/$name/CHANGELOG.md
share/doc/$name/LICENSE
share/doc/$name/README.md
share/fish/
share/fish/vendor_completions.d/
share/fish/vendor_completions.d/$name.fish
share/zsh/
share/zsh/site-functions/
share/zsh/site-functions/_$name
EOF
        # OpenBSD's pkg_create reads the description from a file only.
        printf '%s\n' "$desc" >"$work/descr"
        pkg_create -A "$(arch -s)" -d "$work/descr" -D COMMENT="$comment" -D FULLPKGPATH="sysutils/$name" \
            -D HOMEPAGE="$homepage" -B "$work/root" -p "$prefix" -f "$work/plist" "$pkg"
    else
        cat >"$work/plist" <<EOF
@name $name-$version
bin/$name
man/man1/$name.1
share/bash-completion/completions/$name
share/doc/$name/CHANGELOG.md
share/doc/$name/LICENSE
share/doc/$name/README.md
share/fish/vendor_completions.d/$name.fish
share/zsh/site-functions/_$name
@pkgdir share/doc/$name
EOF
        # pkg_add compares these with the system it installs on.
        printf 'OPSYS=NetBSD\nOS_VERSION=%s\nMACHINE_ARCH=%s\nPKGTOOLS_VERSION=%s\nHOMEPAGE=%s\n' \
            "$(uname -r)" "$(uname -p)" "$(pkg_add -V)" "$homepage" >"$work/build-info"
        pkg_create -B "$work/build-info" -c "-$comment" -d "-$desc" -f "$work/plist" \
            -I "$prefix" -p "$root" "$pkg"
    fi

    mkdir -p "$out"
    dest=$out/$name-$version-$system-$arch.tgz
    cp "$pkg" "$dest"
    echo "Wrote $dest"
}

test_package() {
    pkg=$1
    [ -f "$pkg" ] || { echo "no package at $pkg" >&2; exit 2; }
    if [ "$os" = OpenBSD ]; then
        # A package from outside the official mirrors is not signed.
        pkg_add -D unsigned "$pkg"
    else
        pkg_add "$pkg"
    fi
    fail=0
    for f in bin/$name man/man1/$name.1 share/doc/$name/LICENSE share/zsh/site-functions/_$name; do
        if [ -e "$prefix/$f" ]; then echo "ok    installed $prefix/$f"; else echo "FAIL  missing $prefix/$f"; fail=1; fi
    done
    if "$prefix/bin/$name" --version | grep -q "^$name-cli v"; then
        echo "ok    $prefix/bin/$name runs"
    else
        echo "FAIL  $prefix/bin/$name does not run"
        fail=1
    fi
    if pkg_info "$name" >/dev/null; then echo "ok    pkg_info knows $name"; else echo "FAIL  pkg_info"; fail=1; fi
    pkg_delete "$name"
    if [ -e "$prefix/bin/$name" ]; then echo "FAIL  pkg_delete left $prefix/bin/$name"; fail=1; else echo "ok    pkg_delete removed it"; fi
    if [ $fail -ne 0 ]; then echo "Package checks failed."; exit 1; fi
    echo "Package checks passed."
}

case ${1:-} in
    build) [ $# -eq 3 ] || { echo "usage: sh $0 build path/to/ultrafetch out-dir" >&2; exit 2; }; build "$2" "$3" ;;
    test) [ $# -eq 2 ] || { echo "usage: sh $0 test package.tgz" >&2; exit 2; }; test_package "$2" ;;
    *) echo "usage: sh $0 build path/to/ultrafetch out-dir | test package.tgz" >&2; exit 2 ;;
esac
