# Contributing to Ultrafetch

Bug reports, ideas and pull requests are welcome. For a bug, the issue form
asks for the output of `ultrafetch --json`, which usually says most of what
is needed.

## Building and checking

Ultrafetch needs only a stable Rust toolchain ([rustup.rs](https://rustup.rs)).
Before opening a pull request, run:

```sh
cargo clippy --release --all-targets -- -D warnings
cargo test --release
cargo build --release
sh scripts/smoke-test.sh target/release/ultrafetch
```

On Windows, run the last line in Git Bash, with `target/release/ultrafetch.exe`.
The smoke test runs the program and checks its output; continuous integration
runs it on Linux, Windows, macOS, the four BSDs and Android for every pull
request.

## Where things are

Each system has its own reader in `src/platform/`, and only the one for the
system being built is compiled. A new line usually means a probe in each
reader that can provide it, and its name in `MODULES` in `src/cli.rs`. The
README's "Project layout" section describes the rest.

## Guidelines

- No new dependency unless it is clearly worth its weight: Ultrafetch reads
  system files and calls the system directly, which keeps it small and fast.
- A line the system cannot report is left out, never shown empty or guessed.
- Probes run only when their line is shown: check them with `-s <Line>`.
- Update `README.md` and the top entry of `CHANGELOG.md` when the behaviour,
  the options or the supported systems change.
- Brand logos are not included in the code; users can load any logo from a
  file in Fastfetch's format.

## Releases

Releases are made by the maintainer; the steps are in the README, under
"Publishing a release".
