//! Command-line front end: the whole of the program's user interface.
//! It writes to the terminal on every system; there is no window mode.

use crate::config::{self, Config};
use crate::info::{Info, Want};
use crate::logo::{self, Art, Logo};
use std::io::{IsTerminal, Write};

/// The program's own name, so the help text follows the binary if it is renamed.
pub const NAME: &str = env!("CARGO_PKG_NAME");

pub const HELP: &str = concat!(
    "Usage: ", env!("CARGO_PKG_NAME"), " [options]

Shows a summary of the system beside its logo.
Run without options, it shows every line the system can report, except
Board, BIOS and Processes, which are shown only when named.

Choosing the lines:
      --short               Shows only OS, Kernel, Display, CPU, GPU, Memory,
                            Swap, Disk, Local IP and Locale, then the colours
      --shorter             Shows only OS, Kernel, Local IP and Locale, then
                            the colours
  -s, --structure <list>    Shows only the lines you name, in your order,
                            separated by ':' (e.g. OS:CPU:Memory:Disk)
      --list-modules        Lists the line names usable with --structure;
                            Colors is the row of terminal colour blocks

Choosing the logo:
  -l, --logo <name>         Uses another logo: windows11, windows10, linux,
                            macos, generic or none
                            (default: the logo of the running system)
  -n, --no-logo             Hides the logo (same as --logo none)
      --logo-file <path>    Uses a logo from a text file in Fastfetch's format,
                            where $1 to $9 switch colours
      --logo-colors <list>  Colours for $1, $2... separated by ','
                            (#rrggbb, or a name such as red or bright-blue)
      --list-logos          Lists the logo names and the logo files folder;
                            a file there named after the system (ubuntu.txt,
                            windows_11.txt...) is used automatically

Choosing the output:
  -j, --json                Prints the summary as JSON, for scripts
      --color               Always uses colours, even when piped to a file
      --no-color, --plain,  Never uses colours
      --pipe                (default: colours only in a terminal, and only
                            when the NO_COLOR variable is not set)

Configuration file (settings used on every run):
      --config <path>       Reads this file instead of the default one
      --no-config           Ignores the configuration file
      --gen-config          Writes a configuration file to fill in, with every
                            setting commented out (keeps an existing file)
      --gen-config-force    Same, replacing an existing file
                            Default file: %APPDATA%\\ultrafetch\\config.toml on
                            Windows, ~/.config/ultrafetch/config.toml elsewhere;
                            options typed on the command line take precedence

Other:
      --time                Shows the machine's local date and time
      --completions <shell> Prints a tab completion script for bash, zsh,
                            fish or powershell (see the README to load it)

About the program:
  -h, --help                Shows this help
  -V, --version             Shows the version
      --about               Shows the version and the credits

Examples:
  ", env!("CARGO_PKG_NAME"), " --short
  ", env!("CARGO_PKG_NAME"), " -s OS:CPU:GPU:Memory --no-logo
  ", env!("CARGO_PKG_NAME"), " --shorter --json"
);

/// Lines kept by `--short`, in display order.
pub const SHORT: &[&str] = &["OS", "Kernel", "Display", "CPU", "GPU", "Memory", "Swap", "Disk", "Local IP", "Locale", "Colors"];

/// Lines kept by `--shorter`.
pub const SHORTER: &[&str] = &["OS", "Kernel", "Local IP", "Locale", "Colors"];

/// Printed by `--about`, after the version line.
pub const ABOUT: &str = "Created in Rust by @Bulls64 - https://github.com/Bulls64 \nThis project was inspired by Fastfetch - https://github.com/fastfetch-cli/fastfetch\n";

/// The version line shown by --version and --about, e.g. "ultrafetch-cli v0.2.0".
pub const VERSION: &str = concat!(env!("CARGO_PKG_NAME"), "-cli v", env!("CARGO_PKG_VERSION"));

/// Line names, in display order.
pub const MODULES: &[&str] = &[
    "OS", "Host", "Board", "BIOS", "Kernel", "Uptime", "Processes", "Packages", "Shell", "Display", "DE", "WM", "WM Theme",
    "Theme", "Icons", "Font", "Cursor", "Terminal", "Terminal Font", "CPU", "GPU", "Memory", "Swap", "Disk", "Local IP",
    "Battery", "Locale", "Colors",
];

/// Lines shown only when named, with --structure or in the configuration
/// file, as Fastfetch does: useful now and then, noise every time.
pub const OPT_IN: &[&str] = &["Board", "BIOS", "Processes"];

/// The lines shown when none are chosen: every module but the opt-in ones.
fn default_structure() -> Vec<String> {
    MODULES.iter().filter(|m| !OPT_IN.contains(m)).map(|m| m.to_string()).collect()
}

enum Action {
    Show,
    Help,
    Version,
    About,
    Time,
    ListModules,
    ListLogos,
    /// Writes a configuration file; `true` replaces an existing one.
    GenConfig(bool),
    Completions(String),
}

struct Options {
    action: Action,
    logo: Option<&'static Logo>,
    /// Contents of the file given to --logo-file.
    logo_text: Option<String>,
    logo_colors: Vec<[u8; 3]>,
    color: Option<bool>,
    json: bool,
    structure: Option<Vec<String>>,
    /// File given to --config.
    config: Option<String>,
    no_config: bool,
}

fn parse(args: impl IntoIterator<Item = String>) -> Result<Options, String> {
    let mut o = Options { action: Action::Show, logo: None, logo_text: None, logo_colors: Vec::new(), color: None, json: false, structure: None, config: None, no_config: false };
    let mut args = args.into_iter();
    while let Some(a) = args.next() {
        let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
        match a.as_str() {
            "-l" | "--logo" => {
                let name = value(&a)?;
                o.logo = Some(logo::by_name(&name).ok_or_else(|| format!("unknown logo '{name}' (see --list-logos)"))?);
                o.logo_text = None;
            }
            "-n" | "--no-logo" => {
                o.logo = Some(&logo::NONE);
                o.logo_text = None;
            }
            // Like the other logo options, the last one given wins.
            "--logo-file" => {
                let path = value(&a)?;
                o.logo_text = Some(std::fs::read_to_string(&path).map_err(|e| format!("cannot read logo file '{path}': {e}"))?);
                o.logo = None;
            }
            "--logo-colors" => o.logo_colors = colors(value(&a)?.split(','))?,
            "-s" | "--structure" => o.structure = Some(value(&a)?.split(':').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()),
            // Presets for --structure; like it, the last one given wins.
            "--short" => o.structure = Some(SHORT.iter().map(|s| s.to_string()).collect()),
            "--shorter" => o.structure = Some(SHORTER.iter().map(|s| s.to_string()).collect()),
            "-j" | "--json" => o.json = true,
            "--color" => o.color = Some(true),
            "--no-color" | "--plain" | "--pipe" => o.color = Some(false),
            "--list-modules" => o.action = Action::ListModules,
            "--list-logos" => o.action = Action::ListLogos,
            "-h" | "--help" => o.action = Action::Help,
            "-V" | "--version" => o.action = Action::Version,
            "--about" => o.action = Action::About,
            "--time" => o.action = Action::Time,
            "--config" => o.config = Some(value(&a)?),
            "--no-config" => o.no_config = true,
            "--gen-config" => o.action = Action::GenConfig(false),
            "--gen-config-force" => o.action = Action::GenConfig(true),
            "--completions" => {
                let shell = value(&a)?.to_ascii_lowercase();
                if !crate::completions::SHELLS.contains(&shell.as_str()) && shell != "pwsh" {
                    return Err(format!("no completions for '{shell}' (choose {})", crate::completions::SHELLS.join(", ")));
                }
                o.action = Action::Completions(shell);
            }
            _ => return Err(format!("unknown option '{a}' (see --help)")),
        }
    }
    Ok(o)
}

/// Colours given by name or as #rrggbb.
fn colors<S: AsRef<str>>(list: impl IntoIterator<Item = S>) -> Result<Vec<[u8; 3]>, String> {
    list.into_iter()
        .map(|c| {
            let c = c.as_ref();
            logo::parse_color(c).ok_or_else(|| format!("unknown colour '{}' (use #rrggbb or a name such as red)", c.trim()))
        })
        .collect()
}

/// The configuration file to use: the one given to --config, else the
/// default one if it exists. None with --no-config.
fn config_path(o: &Options) -> Option<(std::path::PathBuf, bool)> {
    if o.no_config {
        return None;
    }
    match &o.config {
        Some(p) => Some((p.into(), true)),
        None => config::default_path().map(|p| (p, false)),
    }
}

/// Fills in what the command line left unset from the configuration file.
fn apply(o: &mut Options, c: Config) -> Result<(), String> {
    if o.structure.is_none() {
        o.structure = c.structure;
    }
    // Any logo option on the command line overrides the file's logo.
    if o.logo.is_none() && o.logo_text.is_none() {
        if let Some(name) = c.logo {
            o.logo = Some(logo::by_name(&name).ok_or_else(|| format!("config: unknown logo '{name}' (see --list-logos)"))?);
        }
        if let Some(path) = c.logo_file {
            o.logo_text = Some(
                std::fs::read_to_string(&path).map_err(|e| format!("config: cannot read logo file '{}': {e}", path.display()))?,
            );
        }
    }
    if o.logo_colors.is_empty() {
        if let Some(list) = c.logo_colors {
            o.logo_colors = colors(&list).map_err(|e| format!("config: {e}"))?;
        }
    }
    if o.color.is_none() {
        o.color = c.color.flatten();
    }
    Ok(())
}

/// Writes the commented template, and says where.
fn gen_config(o: &Options, force: bool) -> Result<String, String> {
    let path = match &o.config {
        Some(p) => std::path::PathBuf::from(p),
        None => config::default_path().ok_or("no settings folder found (APPDATA or HOME is not set); use --config <path>")?,
    };
    if path.exists() && !force {
        return Err(format!("'{}' already exists; use --gen-config-force to replace it", path.display()));
    }
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create '{}': {e}", dir.display()))?;
    }
    std::fs::write(&path, config::template(MODULES, OPT_IN)).map_err(|e| format!("cannot write '{}': {e}", path.display()))?;
    Ok(format!("Wrote {}
", path.display()))
}

/// The machine's local date and time, as "2026-11-19 14:32:05".
#[cfg(windows)]
fn local_time() -> String {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut t = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}
#[cfg(unix)]
fn local_time() -> String {
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    let mut t: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&now, &mut t) }.is_null() {
        return "unknown".into();
    }
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec)
}

/// Lets older Windows consoles understand colour codes.
#[cfg(windows)]
fn enable_colors() {
    use windows_sys::Win32::System::Console::*;
    unsafe {
        let out = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut mode = 0;
        if GetConsoleMode(out, &mut mode) != 0 {
            SetConsoleMode(out, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
        }
    }
}
#[cfg(not(windows))]
fn enable_colors() {}

/// True when Windows created a console just for this program, which happens
/// when it is started from Explorer or a shortcut rather than from a terminal.
/// That window closes the moment the program exits, before anyone can read it.
#[cfg(windows)]
fn owns_console() -> bool {
    use windows_sys::Win32::System::Console::GetConsoleProcessList;
    // A terminal shares its console with the shell, so it lists at least two
    // processes; a console of our own lists only us.
    let mut pids = [0u32; 2];
    unsafe { GetConsoleProcessList(pids.as_mut_ptr(), pids.len() as u32) == 1 }
}
#[cfg(not(windows))]
fn owns_console() -> bool {
    false
}

/// The logo to draw: one named on the command line, else a file given with
/// --logo-file, else a file for this system in the logo folder, else the
/// built-in logo of this system.
fn art(o: &Options) -> Art {
    let mut colors = logo::default_colors();
    for (slot, c) in colors.iter_mut().zip(&o.logo_colors) {
        *slot = *c;
    }
    if let Some(builtin) = o.logo {
        return builtin.art();
    }
    if let Some(text) = &o.logo_text {
        return logo::parse_fastfetch(text, &colors);
    }
    match logo::find_file().and_then(|p| std::fs::read_to_string(p).ok()) {
        Some(text) => logo::parse_fastfetch(&text, &colors),
        None => logo::detect().art(),
    }
}

/// Keeps a console of our own open until the reader is done with it.
fn hold_console() {
    if owns_console() {
        print!("\nPress Enter to close...");
        let _ = std::io::stdout().flush();
        let _ = std::io::stdin().read_line(&mut String::new());
    }
}

/// Runs the command line and returns the exit code.
pub fn run(args: impl IntoIterator<Item = String>) -> i32 {
    let fail = |e: String| {
        eprintln!("{NAME}: {e}");
        hold_console();
        2
    };
    let mut o = match parse(args) {
        Ok(o) => o,
        Err(e) => return fail(e),
    };
    // Only the summary reads the file, so a broken file never blocks --help.
    if matches!(o.action, Action::Show) {
        if let Some((path, must_exist)) = config_path(&o) {
            match config::load(&path, must_exist) {
                Ok(Some(c)) => {
                    if let Err(e) = apply(&mut o, c) {
                        return fail(e);
                    }
                }
                Ok(None) => {}
                Err(e) => return fail(e),
            }
        }
    }
    let text = match o.action {
        Action::Completions(shell) => {
            let logos: Vec<&str> = logo::ALL.iter().map(|l| l.name).collect();
            crate::completions::script(&shell, NAME, MODULES, &logos).unwrap_or_default()
        }
        Action::GenConfig(force) => match gen_config(&o, force) {
            Ok(t) => t,
            Err(e) => return fail(e),
        },
        Action::Help => format!("{HELP}\n"),
        Action::Version => format!("{VERSION}\n"),
        Action::About => format!("{VERSION}\n{ABOUT}"),
        Action::Time => local_time() + "\n",
        Action::ListModules => {
            MODULES.iter().map(|m| if OPT_IN.contains(m) { format!("{m} (only when named)\n") } else { format!("{m}\n") }).collect()
        }
        Action::ListLogos => {
            let mut s = logo::ALL.iter().map(|l| l.name).collect::<Vec<_>>().join("\n") + "\n";
            if let Some(dir) = logo::folder() {
                s += &format!("\nLogo files folder: {}\n", dir.display());
            }
            if let Some(file) = logo::find_file() {
                s += &format!("Used automatically: {}\n", file.display());
            }
            s
        }
        Action::Show => {
            let names = o.structure.clone().unwrap_or_else(default_structure);
            let mut info = Info::collect(&Want::new(&names));
            info.select(&names);
            if o.json {
                info.to_json()
            } else {
                let color = o.color.unwrap_or_else(|| std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none());
                if color {
                    enable_colors();
                }
                info.to_text(color, &art(&o))
            }
        }
    };
    // A closed pipe (e.g. `| head`) is not an error worth reporting.
    let _ = std::io::stdout().lock().write_all(text.as_bytes());
    hold_console();
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::completions::{Arg, OPTIONS};

    /// The help, the parser and the completion table must list the same options.
    #[test]
    fn help_parser_and_completions_agree() {
        let mut in_help: Vec<&str> = HELP
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|w| w.starts_with("--") && w.len() > 2 && w[2..].bytes().all(|b| b.is_ascii_lowercase() || b == b'-'))
            .collect();
        in_help.sort();
        in_help.dedup();
        let mut in_table: Vec<String> = OPTIONS.iter().map(|o| format!("--{}", o.long)).collect();
        in_table.sort();
        assert_eq!(in_help, in_table);
        for o in OPTIONS {
            for flag in o.short.map(|c| format!("-{c}")).into_iter().chain([format!("--{}", o.long)]) {
                assert!(HELP.contains(&flag), "{flag} missing from the help");
                let value = match o.arg {
                    Arg::None => None,
                    Arg::Modules => Some("OS:CPU"),
                    Arg::Logo => Some("linux"),
                    Arg::File => Some(file!()),
                    Arg::Text => Some("red"),
                    Arg::Shell => Some("bash"),
                };
                let args = std::iter::once(flag.clone()).chain(value.map(String::from));
                assert!(parse(args).is_ok(), "{flag} is not accepted");
            }
        }
    }

    #[test]
    fn every_shell_has_a_script() {
        for shell in crate::completions::SHELLS {
            let s = crate::completions::script(shell, NAME, MODULES, &["linux"]).unwrap();
            assert!(s.contains("structure") && s.contains("Terminal") && s.contains("Font"), "{shell}");
        }
        assert!(parse(["--completions".to_string(), "tcsh".to_string()]).is_err());
    }
}
