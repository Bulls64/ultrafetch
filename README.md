<img src="assets/ultrafetch.png" alt="" width="96" align="right">

# Ultrafetch

[![CI](https://github.com/Bulls64/ultrafetch/actions/workflows/ci.yml/badge.svg)](https://github.com/Bulls64/ultrafetch/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/Bulls64/ultrafetch?sort=semver)](https://github.com/Bulls64/ultrafetch/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A fast, lightweight system information tool for the terminal, written in Rust.
Ultrafetch prints a summary of your machine (OS, CPU, GPU, memory, disks and more)
beside the logo of your operating system.

![Ultrafetch on Linux](docs/screenshots/ultrafetch.png)

## Features

- **Fast.** Every probe is a direct system call, registry read or system file read:
  no shelling out, no WMI. The slower probes run in parallel, and only the probes
  behind the lines you ask for run at all. A full run takes a few milliseconds.
- **Small.** A single executable of a few hundred kilobytes, with no runtime to install.
- **Cross-platform.** Native code paths for Windows, Linux, macOS, Android and
  the BSDs, on x64 and ARM64.
- **28 modules**, each shown only when the system can report it.
- **Configurable.** A small configuration file keeps your choice of lines, logo
  and colours, so you need not type options each time.
- **Scriptable.** JSON output, line selection, and colours that switch off
  automatically when the output is piped or `NO_COLOR` is set.
- **At home in the shell.** Tab completion for bash, zsh, fish and PowerShell,
  and a man page.

## Supported platforms

| System | Architectures | Status |
| --- | --- | --- |
| Windows 10 / 11 | x64, ARM64 | Supported; run by CI on x64 and ARM64 machines |
| Linux | x86_64, aarch64 | Supported (glibc 2.17 or newer); run by CI on x86_64 and aarch64 machines |
| macOS | x86_64, Apple Silicon | Run by CI on Apple Silicon and Intel machines; not yet tried by hand on a Mac |
| Android 7.0 or newer (in Termux) | aarch64, x86_64 | Run by CI in the Android emulator (x86_64); not yet tried on a device |
| FreeBSD, OpenBSD, NetBSD, DragonFly | x86_64 | Experimental: run by CI in virtual machines; not yet tried on real hardware. Native packages for OpenBSD and NetBSD |

"Run by CI" means that every push builds Ultrafetch on that system, runs its
unit tests where Rust runs, and runs the program itself through
[`scripts/smoke-test.sh`](scripts/smoke-test.sh), which checks its output.
The latest results are on the [Actions](../../actions) page.

On the BSDs, the Display and GPU lines are not available, the battery is read
on FreeBSD only, and Board and BIOS are not available on OpenBSD. macOS has no
Board or BIOS line.

## Installation

### Windows

Download `ultrafetch-<version>-windows-x64-setup.exe` (or `-arm64-setup.exe` on
ARM devices) from the [Releases](../../releases) page and run it.

The installer can install for your account only (no administrator rights needed)
or for all users. It adds Ultrafetch to your `PATH`, creates a Start menu
shortcut, and registers an uninstaller in *Settings > Apps*.

Then open a **new** terminal and run:

```
ultrafetch
```

### Linux

Download the archive for your architecture from the [Releases](../../releases)
page, then:

```sh
tar -xzf ultrafetch-<version>-linux-<arch>.tar.gz
cd ultrafetch-<version>-linux-<arch>
sudo install -m 755 ultrafetch /usr/local/bin/
```

The archive also holds the man page; to install it as well:

```sh
sudo install -Dm644 ultrafetch.1 /usr/local/share/man/man1/ultrafetch.1
```

To uninstall: `sudo rm /usr/local/bin/ultrafetch /usr/local/share/man/man1/ultrafetch.1`.

### macOS

Download `ultrafetch-<version>-macos-aarch64.tar.gz` (Apple Silicon) or
`-macos-x86_64.tar.gz` (Intel) from the [Releases](../../releases) page and
install it as on Linux.

### Android

Ultrafetch runs in [Termux](https://termux.dev). Download
`ultrafetch-<version>-android-aarch64.tar.gz` (`-x86_64` for the emulator or
an Intel or AMD Chromebook) from the [Releases](../../releases) page, then in
Termux:

```sh
tar -xzf ultrafetch-<version>-android-aarch64.tar.gz
install -m 755 ultrafetch-<version>-android-aarch64/ultrafetch $PREFIX/bin/
```

On Android, the OS line gives the Android version and Host the device's maker
and model, read from the system properties. Display, GPU and Battery are often
hidden from apps by Android itself, and Board and BIOS are not available.

To try it on a device or emulator from a computer, with `adb`:

```sh
adb push ultrafetch /data/local/tmp/
adb shell chmod 755 /data/local/tmp/ultrafetch
adb shell /data/local/tmp/ultrafetch
```

### OpenBSD and NetBSD

Each release carries a native package for amd64:
`ultrafetch-<version>-openbsd-amd64.tgz` and `ultrafetch-<version>-netbsd-amd64.tgz`.
Download it from the [Releases](../../releases) page, then as root:

```sh
# OpenBSD: the package does not come from the official mirrors, so it is unsigned
pkg_add -D unsigned ultrafetch-<version>-openbsd-amd64.tgz

# NetBSD
pkg_add ultrafetch-<version>-netbsd-amd64.tgz
```

The package installs the program, its man page, its documentation and the
bash, zsh and fish completions, under `/usr/local` on OpenBSD and `/usr/pkg`
on NetBSD; `pkg_delete ultrafetch` removes them all.

OpenBSD keeps its libraries compatible within one release only, so the
OpenBSD package works on the release that was current when it was built; the
NetBSD one works on that major version of NetBSD. On other releases, and on
FreeBSD and DragonFly, build Ultrafetch from source (see below) with the Rust
the system's packages provide (`pkg_add rust`, or `pkg install rust`).

### Package managers

Ultrafetch is not in any package manager yet. Each release carries
ready-made files for Scoop, winget, Homebrew and the AUR; see
[`packaging/README.md`](packaging/README.md) for how they are submitted.

### From source

With a [Rust toolchain](https://rustup.rs) installed:

```sh
cargo install --path .
```

This builds an optimised binary and places it in `~/.cargo/bin`, which `rustup`
adds to your `PATH`.

## Usage

```
ultrafetch [options]
```

Run without options, Ultrafetch shows every line your system can report,
except `Board`, `BIOS` and `Processes`, which are shown only when named.

### Choosing the lines

| Option | Description |
| --- | --- |
| `--short` | Shows only OS, Kernel, Display, CPU, GPU, Memory, Swap, Disk, Local IP and Locale, then the colours |
| `--shorter` | Shows only OS, Kernel, Local IP and Locale, then the colours |
| `-s`, `--structure <list>` | Shows only the lines you name, in your order, separated by `:` (e.g. `OS:CPU:Memory:Disk`) |
| `--list-modules` | Lists the line names usable with `--structure` |

### Choosing the logo

| Option | Description |
| --- | --- |
| `-l`, `--logo <name>` | Uses another logo: `windows11`, `windows10`, `linux`, `macos`, `generic` or `none` (default: the logo of the running system) |
| `-n`, `--no-logo` | Hides the logo (same as `--logo none`) |
| `--logo-file <path>` | Uses a logo from a text file in Fastfetch's format (see [Custom logos](#custom-logos)) |
| `--logo-colors <list>` | Colours for `$1`, `$2`… in a logo file, separated by `,`: `#rrggbb`, or a name such as `red` or `bright-blue` |
| `--list-logos` | Lists the logo names, the logo files folder and the file used automatically, if any |

### Choosing the output

| Option | Description |
| --- | --- |
| `-j`, `--json` | Prints the summary as JSON, for scripts |
| `--color` | Always uses colours, even when piped to a file |
| `--no-color`, `--plain`, `--pipe` | Never uses colours (default: colours only in a terminal, and only when `NO_COLOR` is not set) |

### Configuration file

| Option | Description |
| --- | --- |
| `--config <path>` | Reads this file instead of the default one |
| `--no-config` | Ignores the configuration file |
| `--gen-config` | Writes a configuration file to fill in, with every setting commented out; an existing file is kept |
| `--gen-config-force` | Same, replacing an existing file |

See [Configuration](#configuration).

### Other

| Option | Description |
| --- | --- |
| `--time` | Shows the machine's local date and time |
| `--completions <shell>` | Prints a tab completion script for `bash`, `zsh`, `fish` or `powershell` (see [Tab completion](#tab-completion)) |
| `-h`, `--help` | Shows the help |
| `-V`, `--version` | Shows the version |
| `--about` | Shows the version and the credits |

### Examples

![ultrafetch --shorter](docs/screenshots/ultrafetch-shorter.png)

```sh
ultrafetch --short
ultrafetch -s OS:CPU:GPU:Memory --no-logo
ultrafetch --shorter --json
```

JSON output looks like this:

```json
{
  "user": "user",
  "host": "host",
  "modules": [
    { "key": "OS", "value": "Ubuntu 24.04.5 LTS x86_64" },
    { "key": "Kernel", "value": "Linux 6.18.44" },
    { "key": "Local IP", "value": "192.168.1.20" },
    { "key": "Locale", "value": "en_US.UTF-8" }
  ]
}
```

## Modules

`OS`, `Host`, `Board`, `BIOS`, `Kernel`, `Uptime`, `Processes`, `Packages`,
`Shell`, `Display`, `DE`, `WM`, `WM Theme`, `Theme`, `Icons`, `Font`, `Cursor`,
`Terminal`, `Terminal Font`, `CPU`, `GPU`, `Memory`, `Swap`, `Disk`,
`Local IP`, `Battery`, `Locale`, `Colors`.

`Board` (the motherboard), `BIOS` (firmware version, date, and whether the
machine booted in UEFI or legacy mode) and `Processes` (how many are running)
are shown only when named, with `--structure` or in the configuration file:

```sh
ultrafetch -s Host:Board:BIOS:Processes
```

`Terminal Font` is read from the settings of Windows Terminal (the profile in
use), the Windows console, Visual Studio Code, kitty, Alacritty, foot, Konsole
and Xfce Terminal. Other terminals keep their settings where Ultrafetch does
not read them, and the line is left out.

`Colors` is the row of colour blocks under the summary. It uses the 16 colours
of your terminal's theme, so it shows the palette you actually have, and it
appears only when colours are on. Leave it out of `--structure` (or of
`structure` in the configuration file) to hide it, or place it elsewhere in the
list to move it.

A name passed to `--structure` also matches its numbered or detailed forms:
`GPU` selects `GPU 1` and `GPU 2`, and `Disk` selects every `Disk (…)` line.

## Tab completion

`ultrafetch --completions <shell>` prints a completion script for options,
logo names and line names. To load it:

| Shell | How to load it |
| --- | --- |
| PowerShell | Add to your profile (`notepad $PROFILE`): `ultrafetch --completions powershell \| Out-String \| Invoke-Expression` |
| bash | Add to `~/.bashrc`: `source <(ultrafetch --completions bash)` |
| zsh | Add to `~/.zshrc`, after `compinit`: `source <(ultrafetch --completions zsh)` |
| fish | Run once: `ultrafetch --completions fish > ~/.config/fish/completions/ultrafetch.fish` |

## Configuration

Ultrafetch reads its settings from a configuration file, if there is one:

| System | File |
| --- | --- |
| Windows | `%APPDATA%\ultrafetch\config.toml` |
| Linux, macOS, BSD | `~/.config/ultrafetch/config.toml` (or `$XDG_CONFIG_HOME/ultrafetch/config.toml`) |

`ultrafetch --gen-config` creates it with every setting present but commented
out; remove the `#` in front of the ones you want. A complete file looks like this:

```toml
# Lines to show, in this order.
structure = ["OS", "Kernel", "CPU", "GPU", "Memory", "Disk", "Colors"]

# A built-in logo: windows11, windows10, linux, macos, generic or none.
logo = "generic"

# Or a logo file in Fastfetch's format, instead of "logo".
# A relative path starts from the configuration folder.
# logo_file = 'logos/my-logo.txt'

# Colours for $1, $2... in a logo file.
logo_colors = ["#e95420", "white"]

# "auto" (only in a terminal), "always" or "never".
color = "auto"
```

Every setting is optional. Options typed on the command line take precedence:
with the file above, `ultrafetch --short` still shows the `--short` lines, and
`ultrafetch -l linux` still shows the penguin. `--no-config` ignores the file.

The file uses a small part of [TOML](https://toml.io): `key = value` lines,
strings in quotes, `true` or `false`, and lists in `[...]`, which may span
several lines. In single quotes (`'C:\Users\me\logo.txt'`), backslashes are kept
as typed, which suits Windows paths. A mistake stops Ultrafetch with a message
giving the line, rather than being silently ignored.

## Custom logos

Ultrafetch reads logos written in [Fastfetch](https://github.com/fastfetch-cli/fastfetch)'s
text format, so the logo files made for Fastfetch work as they are.

![ultrafetch --logo-file](docs/screenshots/ultrafetch-logo-file.png)

### The format

A logo file is plain text. `$1` to `$9` switch to that colour until the next
switch, even across lines; `$$` writes a dollar sign. A tab counts as four
spaces. [`docs/example-logo.txt`](docs/example-logo.txt) is a small example.

### Using a file once

```sh
ultrafetch --logo-file path/to/logo.txt
```

### Using a file automatically

Put the file in the logo files folder, named after your system, and Ultrafetch
picks it up on its own:

| System | Folder | File names tried, in order |
| --- | --- | --- |
| Windows | `%APPDATA%\ultrafetch\logos` | `windows_11.txt` or `windows_10.txt`, then `windows.txt` |
| Linux, BSD | `~/.config/ultrafetch/logos` (or `$XDG_CONFIG_HOME/ultrafetch/logos`) | the `ID` of `/etc/os-release` (e.g. `ubuntu.txt`), then each name in its `ID_LIKE` (e.g. `debian.txt`), then `linux.txt` |
| macOS | `~/.config/ultrafetch/logos` | `macos.txt` |

These are the names Fastfetch gives its own files, which live in its repository
under `src/logo/ascii/`, sorted by first letter (`u/ubuntu.txt`, `w/windows_11.txt`…).
`ultrafetch --list-logos` shows the folder on your machine and the file in use.

A logo named with `--logo` or `--no-logo` always takes precedence over files.

### Colours

Logo files do not carry their colours. By default, `$1` takes the colour your
distribution declares in `/etc/os-release` (`ANSI_COLOR`), or bright blue when
it declares none, and `$2` is white. Choose your own with `--logo-colors`:

```sh
ultrafetch --logo-colors "#e95420,white"
```

The keys of the summary (`OS:`, `CPU:`…) take the colour of `$1`.

## Show Ultrafetch when a terminal opens

**PowerShell** — open your profile:

```powershell
if (!(Test-Path $PROFILE)) { New-Item -Path $PROFILE -Force }
notepad $PROFILE
```

and add a line containing `ultrafetch` (or `ultrafetch --short`).

**bash / zsh** — add the same line at the end of `~/.bashrc` or `~/.zshrc`.

## Building

```sh
cargo build --release
```

The binary is written to `target/release/`. The release profile uses full
link-time optimisation; for the smallest possible binary instead, use
`cargo build --profile release-small`.

The `installer` folder holds the scripts used to produce release packages:

| Script | Produces | Requires |
| --- | --- | --- |
| `installer/build.ps1` | Windows installers and portable `.zip` archives for x64 and ARM64 | [Inno Setup 6](https://jrsoftware.org/isinfo.php); for ARM64, the MSVC ARM64 linker: *MSVC Build Tools for ARM64/ARM64EC* in Visual Studio 2026, *MSVC v143 - VS 2022 C++ ARM64/ARM64EC build tools* in Visual Studio 2022 (the script checks for it) |
| `installer/build-linux.ps1` | Linux archives for x86_64 and aarch64, built from Windows | [zig](https://ziglang.org) and `cargo install cargo-zigbuild --locked` |
| `installer/build-android.ps1` | Android archives for aarch64 and x86_64, built from Windows | The Android NDK: in Android Studio, *SDK Manager > SDK Tools > NDK (Side by side)* |

Run them from PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -File installer\build.ps1
powershell -ExecutionPolicy Bypass -File installer\build-linux.ps1
powershell -ExecutionPolicy Bypass -File installer\build-android.ps1
```

Packages are written to `dist/`.

On Windows, the build also gives `ultrafetch.exe` its file properties and icon
(see `build.rs`). This uses the resource compiler that comes with Visual Studio;
without it, the program still builds, without them.

### Continuous integration and releases

`.github/workflows/ci.yml` runs on every push and pull request:

| Job | What it checks |
| --- | --- |
| Version consistency | The five places holding the version agree (`scripts/release.py check`) |
| Test (Linux, Windows, macOS) | Clippy, unit tests, a build and the smoke test, on Linux x86_64, Windows x64, macOS Apple Silicon and Intel; Linux aarch64 and Windows ARM64 too in a public repository |
| Test (FreeBSD, NetBSD, OpenBSD, DragonFly) | Unit tests, a build and the smoke test, in a virtual machine of each; on OpenBSD and NetBSD, the native package too: built, installed with `pkg_add`, run and removed |
| Test (Android) | Clippy and builds for aarch64 and x86_64, and the smoke test in the Android emulator |
| Check | Clippy with the latest Rust for the BSDs and the ARM targets |

The smoke test, [`scripts/smoke-test.sh`](scripts/smoke-test.sh), runs the
program and checks its output: the main lines are there, `--json`,
`--structure`, `--completions` and the configuration file work, and an
unknown option is refused. It can be run by hand too:
`sh scripts/smoke-test.sh target/release/ultrafetch`.

`.github/workflows/release.yml` runs when a tag such as `v0.2.0` is pushed: it
builds the Windows installers and portable archives, the Linux, macOS and
Android archives and the OpenBSD and NetBSD packages, smoke-tests them, and prepares a draft release with them,
their checksums and the package manager files, ready to be reviewed and
published.

### Publishing a release

1. Set the version and today's date everywhere it is written (Cargo.toml,
   Cargo.lock, the installer script, the man page and CHANGELOG.md):

   ```sh
   python3 scripts/release.py prepare 0.2.0
   ```

2. Commit, then push a tag: `git tag v0.2.0 && git push origin v0.2.0`.
3. The release workflow refuses to build if the tag, the versions and the
   changelog date disagree, and refuses to prepare the release unless every
   archive holds the right files, each binary carries the version, and the
   checksums match (`scripts/release.py check --tag v0.2.0 --dist dist`).
4. Review the draft release on GitHub and publish it.

## Project layout

```
src/
  bin/ultrafetch.rs     entry point
  cli.rs                command-line options and help
  completions.rs        tab completion scripts
  config.rs             configuration file
  jsonc.rs              reader for other programs' JSON settings
  termfont.rs           terminal font detection
  info.rs               data model, text and JSON output, shared probes
  logo.rs               built-in logos and logo files
  platform/
    windows.rs          Win32 calls and registry reads
    linux.rs            /proc, /sys and configuration files (Linux, Android)
    macos.rs            sysctl, Mach, CoreGraphics and IOKit
    bsd.rs              sysctl on FreeBSD, OpenBSD, NetBSD and DragonFly
build.rs                Windows file properties and icon
assets/ultrafetch.ico   program icon
installer/              Windows installer and release scripts
docs/example-logo.txt   example logo file in Fastfetch's format
docs/ultrafetch.1       man page
packaging/              package manager files generator, OpenBSD and NetBSD packages
scripts/smoke-test.sh   runs a built binary and checks its output
scripts/release.py      version consistency and release checks
docs/screenshots/       images used in this README
.github/                CI and release workflows, issue templates, Dependabot
```

Only one platform module is compiled into a given binary, chosen at build time.

## Contributing

Bug reports, ideas and pull requests are welcome: see
[CONTRIBUTING.md](CONTRIBUTING.md). Security issues are reported privately, as
[SECURITY.md](SECURITY.md) explains.

## Credits

Created in Rust by [@Bulls64](https://github.com/Bulls64).

This project was inspired by [Fastfetch](https://github.com/fastfetch-cli/fastfetch).
Ultrafetch is an independent implementation and shares no code with it.

## License

Ultrafetch is released under the [MIT License](LICENSE).
