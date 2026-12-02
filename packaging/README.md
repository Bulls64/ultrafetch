# Package manager files

Each release built by `.github/workflows/release.yml` carries
`ultrafetch-<version>-packaging.zip`. It holds the files that Scoop, winget,
Homebrew and the AUR need, already filled in with that release's download
addresses and SHA-256 checksums. They are written by `generate.py`, which can
also be run by hand on a folder of release files:

```sh
python3 packaging/generate.py --version 0.2.0 --repo Bulls64/ultrafetch \
    --dist dist --out dist/ultrafetch-0.2.0-packaging.zip
```

Nothing is submitted automatically: each channel below is opted into once, by
hand, and then updated for each release.

| Folder | Channel | Downloads it points to |
| --- | --- | --- |
| `scoop/` | [Scoop](https://scoop.sh) | `windows-x64.zip`, `windows-arm64.zip` |
| `winget/` | [winget](https://github.com/microsoft/winget-pkgs) | `windows-x64-setup.exe`, `windows-arm64-setup.exe` |
| `homebrew/` | [Homebrew](https://brew.sh) | `macos-*.tar.gz`, `linux-*.tar.gz` |
| `aur/` | [AUR](https://aur.archlinux.org), as `ultrafetch-bin` | `linux-*.tar.gz` |

## Scoop

The simplest route is a bucket of your own: a GitHub repository named, for
example, `scoop-ultrafetch`, with `ultrafetch.json` in a `bucket/` folder.
Users then run:

```powershell
scoop bucket add ultrafetch https://github.com/Bulls64/scoop-ultrafetch
scoop install ultrafetch
```

The manifest has `checkver` and `autoupdate`, so Scoop's own tools can bump
it for later releases.

## winget

Copy the three files to `manifests/b/Bulls64/Ultrafetch/<version>/` in a fork
of [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs), check
them with `winget validate --manifest <folder>`, and open a pull request.
Microsoft's automated checks run the installer before the package is accepted.
The manifest offers both scopes: `winget install Bulls64.Ultrafetch --scope user`
needs no administrator rights.

## Homebrew

Create a tap: a GitHub repository named `homebrew-tap`, with `ultrafetch.rb`
in a `Formula/` folder. Users then run:

```sh
brew install Bulls64/tap/ultrafetch
```

The formula installs the prebuilt binary, the man page and the bash, zsh and
fish completions, on macOS (Apple Silicon and Intel) and Linux.

## AUR

```sh
git clone ssh://aur@aur.archlinux.org/ultrafetch-bin.git
cp PKGBUILD .SRCINFO ultrafetch-bin/
cd ultrafetch-bin && makepkg -si   # try it locally first
git add PKGBUILD .SRCINFO && git commit -m "ultrafetch-bin <version>" && git push
```

An AUR account with an SSH key is needed. The package installs the binary,
the man page, the licence and the completions.

## crates.io

Not part of the zip: `cargo publish` from the repository uploads the source,
after which anyone with Rust can run `cargo install ultrafetch`. Check first
with `cargo publish --dry-run`.
