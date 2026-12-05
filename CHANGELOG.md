# Changelog

## 0.2.0 — unreleased

First public release. Ultrafetch is now a terminal program on every system;
the earlier window-based prototype is gone.

### Added

- Linux, macOS, FreeBSD, OpenBSD, NetBSD and DragonFly support, beside Windows.
- ARM64 builds for Windows and Linux.
- Native packages for OpenBSD and NetBSD (amd64), installed with `pkg_add`,
  with the man page and the bash, zsh and fish completions.
- Android builds (aarch64, x86_64) for Termux: the OS line gives the Android
  version and Host the device, read from the system properties.
- `--short` and `--shorter`, preset selections of lines.
- `--logo-file` and `--logo-colors`: logos read from text files in
  Fastfetch's format, picked up automatically from the logo files folder.
- A configuration file (`config.toml`) for the lines, the logo and the
  colours, with `--config`, `--no-config`, `--gen-config` and
  `--gen-config-force`. Command-line options take precedence over it.
- The `Colors` module: the row of colour blocks, now drawn in the terminal's
  own theme colours, and selectable, movable or hidden like any other line.
- `Board`, `BIOS` and `Processes` modules, shown only when named.
- The `Terminal Font` module, read from the settings of Windows Terminal, the
  Windows console, Visual Studio Code, kitty, Alacritty, foot, Konsole and
  Xfce Terminal.
- Theme, Icons, Font and Cursor lines on the BSDs.
- `--completions`: tab completion scripts for bash, zsh, fish and PowerShell.
- A man page, shipped in the Linux and macOS archives.
- Portable `.zip` archives for Windows, and package manager files (Scoop,
  winget, Homebrew, AUR) generated with each release.
- A smoke test run by CI on every system it can provide: native Linux,
  Windows and macOS machines, virtual machines for the four BSDs, and the
  Android emulator.
- `scripts/release.py`: checks that the version agrees everywhere it is
  written, sets the version and release date, and checks the release files
  and checksums before a release is prepared.
- `--time`, the machine's local date and time.
- `--about`, the version and the credits.
- A Windows installer (x64 and ARM64) that adds Ultrafetch to `PATH`, with an
  uninstaller.
- File properties and an icon on the Windows executable.
- When started from Explorer or a shortcut, the window stays open until Enter
  is pressed.

### Changed

- Only the probes behind the lines that will be shown now run, so
  `--structure`, `--short` and `--shorter` are faster.
- On ARM64 Linux, the CPU line names the cores (for example "ARM Cortex-A76")
  instead of the board.
- `--version` prints `ultrafetch-cli v<version>`.
- The DE line names the desktop itself: `GNOME` rather than `ubuntu` when the
  session says `ubuntu:GNOME`, on Linux as on the BSDs.
- os-release is read once per run instead of up to four times.
- Release builds use full link-time optimisation; the binary is a few hundred
  kilobytes.

### Removed

- The window-based interface and the `-p`, `--print` option it used.
