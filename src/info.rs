//! Collects the system facts. Every probe is a direct OS call, registry read
//! or system file read (no shelling out, no WMI), and the slower probes run
//! on scoped threads. The OS-specific readers live in `platform/`; the text
//! they produce is shaped by the shared helpers below so all systems match.

use std::borrow::Cow;
use std::fmt::Write as _;
use std::time::Instant;

pub struct Line {
    pub key: String,
    pub value: String,
    /// Usage percentage, shown coloured after the value.
    pub pct: Option<f32>,
    /// Text after the percentage (e.g. a file system name).
    pub tail: String,
    /// A colour sample shown after the value.
    pub swatch: Option<[u8; 3]>,
    /// The value is the uptime and keeps counting.
    pub live: bool,
    /// The Colors line: blocks of the terminal's colours instead of text.
    pub blocks: bool,
}

impl Line {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Line { key: key.into(), value: value.into(), pct: None, tail: String::new(), swatch: None, live: false, blocks: false }
    }

    fn usage(key: impl Into<String>, used: u64, total: u64) -> Self {
        let pct = if total == 0 { 0.0 } else { used as f32 * 100.0 / total as f32 };
        Line { pct: Some(pct), ..Line::new(key, format!("{} / {}", bytes(used), bytes(total))) }
    }

    fn uptime(secs: u64) -> Self {
        Line { live: true, ..Line::new("Uptime", uptime(secs)) }
    }

    /// The row of colour blocks, last by default like Fastfetch's.
    fn colors() -> Self {
        Line { blocks: true, ..Line::new("Colors", "") }
    }
}

pub struct Info {
    pub user: String,
    pub host: String,
    pub lines: Vec<Line>,
    uptime_secs: u64,
    taken: Instant,
}

/// Runs `probe` only when `wanted`; otherwise yields nothing.
fn when<T: Default>(wanted: bool, probe: impl FnOnce() -> T) -> T {
    if wanted { probe() } else { T::default() }
}

/// True when the line or module `key` answers to `name`, ignoring case: its
/// own name, or a numbered or detailed line of it ("GPU 2" and "Disk (C:\)"
/// answer to "GPU" and "Disk"), but "WM Theme" does not answer to "WM".
fn answers_to(key: &str, name: &str) -> bool {
    let (key, name) = (key.to_ascii_lowercase(), name.to_ascii_lowercase());
    match key.strip_prefix(name.as_str()) {
        Some("") => true,
        Some(tail) => tail.strip_prefix(' ').is_some_and(|t| t.starts_with('(') || t.bytes().all(|b| b.is_ascii_digit())),
        None => false,
    }
}

/// The lines that will be shown, so the platform readers can skip the probes
/// behind the others. A probe runs whenever one of its lines could be kept
/// by `Info::select`, which uses the same rule seen from the other side.
pub struct Want<'a>(&'a [String]);

impl<'a> Want<'a> {
    pub fn new(names: &'a [String]) -> Self {
        Want(names)
    }

    /// True when a line of `module` ("GPU", "Disk"...) may be shown: a name
    /// asked for is the module itself or one of its lines ("GPU 2").
    pub fn has(&self, module: &str) -> bool {
        self.0.iter().any(|n| answers_to(n, module))
    }

    /// True when a line of any of these modules may be shown.
    pub fn any(&self, modules: &[&str]) -> bool {
        modules.iter().any(|m| self.has(m))
    }
}

impl Info {
    /// Reads the system. Probes behind lines that `want` excludes are skipped.
    pub fn collect(want: &Want) -> Info {
        let (user, host, mut lines, uptime_secs) = platform::collect(want);
        lines.push(Line::colors());
        Info { user, host, lines, uptime_secs, taken: Instant::now() }
    }

    pub fn value<'a>(&self, line: &'a Line) -> Cow<'a, str> {
        if line.live {
            uptime(self.uptime_secs + self.taken.elapsed().as_secs()).into()
        } else {
            line.value.as_str().into()
        }
    }

    /// The full value of a line as text pieces, shared by the text and JSON
    /// output. A piece with a colour is the usage percentage.
    pub fn segments<'a>(&self, line: &'a Line) -> Vec<(Cow<'a, str>, Option<[u8; 3]>)> {
        let mut out = vec![(self.value(line), None)];
        if let Some(p) = line.pct {
            out.extend([(" (".into(), None), (format!("{p:.0}%").into(), Some(tone(p))), (")".into(), None)]);
        }
        if !line.tail.is_empty() {
            out.push((line.tail.as_str().into(), None));
        }
        out
    }

    /// Keeps the lines named, in the order named. A name keeps its own line
    /// and the numbered or detailed lines of that module ("GPU" keeps "GPU 2").
    pub fn select(&mut self, names: &[String]) {
        let mut rest = std::mem::take(&mut self.lines);
        for name in names {
            let (picked, kept): (Vec<Line>, Vec<Line>) = rest.into_iter().partition(|l| answers_to(&l.key, name));
            self.lines.extend(picked);
            rest = kept;
        }
    }

    /// Plain or ANSI-coloured text, with or without the logo beside it.
    pub fn to_text(&self, ansi: bool, logo: &crate::logo::Art) -> String {
        let paint = |rgb: [u8; 3], s: &str| {
            if ansi { format!("\x1b[38;2;{};{};{}m{s}\x1b[0m", rgb[0], rgb[1], rgb[2]) } else { s.to_string() }
        };
        let key = logo.key;
        let mut right = vec![
            format!("{}@{}", paint(key, &self.user), paint(key, &self.host)),
            "-".repeat(self.user.chars().count() + 1 + self.host.chars().count()),
        ];
        for l in &self.lines {
            if l.blocks {
                // Without colours there is nothing to show.
                if ansi {
                    right.push(String::new());
                    right.extend(color_blocks());
                }
                continue;
            }
            let mut s = format!("{}: ", paint(key, &l.key));
            for (text, color) in self.segments(l) {
                match color {
                    Some(c) => s.push_str(&paint(c, &text)),
                    None => s.push_str(&text),
                }
            }
            if let (Some(c), true) = (l.swatch, ansi) {
                s.push(' ');
                s.push_str(&paint(c, "\u{25A0}"));
            }
            right.push(s);
        }

        let width = logo.width();
        let rows = right.len().max(logo.lines.len());
        let mut out = String::new();
        for i in 0..rows {
            if !logo.lines.is_empty() {
                let mut used = 0;
                for (text, color) in logo.lines.get(i).map(Vec::as_slice).unwrap_or_default() {
                    used += text.chars().count();
                    match color {
                        Some(c) => out.push_str(&paint(*c, text)),
                        None => out.push_str(text),
                    }
                }
                out.push_str(&" ".repeat(width - used + 3));
            }
            if let Some(r) = right.get(i) {
                out.push_str(r);
            }
            out.push('\n');
        }
        out
    }

    pub fn to_json(&self) -> String {
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let mut out = format!("{{\n  \"user\": \"{}\",\n  \"host\": \"{}\",\n  \"modules\": [", esc(&self.user), esc(&self.host));
        for (i, l) in self.lines.iter().filter(|l| !l.blocks).enumerate() {
            let v: String = self.segments(l).into_iter().map(|(text, _)| text).collect();
            let _ = write!(out, "{}\n    {{ \"key\": \"{}\", \"value\": \"{}\" }}", if i == 0 { "" } else { "," }, esc(&l.key), esc(&v));
        }
        out.push_str("\n  ]\n}\n");
        out
    }
}

/// The 16 colours of the terminal's own theme, as two rows of blocks: the
/// standard colours (SGR 40-47), then the bright ones (100-107). Unlike the
/// fixed colours elsewhere, these follow whatever theme the terminal uses.
fn color_blocks() -> [String; 2] {
    let row = |first: u8| (first..first + 8).map(|n| format!("\x1b[{n}m   ")).collect::<String>() + "\x1b[0m";
    [row(40), row(100)]
}

/// Standard 16-colour terminal palette (normal row, then bright row).
pub const PALETTE: [[u8; 3]; 16] = [
    [0x0c, 0x0c, 0x0c], [0xc5, 0x0f, 0x1f], [0x13, 0xa1, 0x0e], [0xc1, 0x9c, 0x00],
    [0x00, 0x37, 0xda], [0x88, 0x17, 0x98], [0x3a, 0x96, 0xdd], [0xcc, 0xcc, 0xcc],
    [0x76, 0x76, 0x76], [0xe7, 0x48, 0x56], [0x16, 0xc6, 0x0c], [0xf9, 0xf1, 0xa5],
    [0x3b, 0x78, 0xff], [0xb4, 0x00, 0x9e], [0x61, 0xd6, 0xd6], [0xf2, 0xf2, 0xf2],
];

/// Green below 50 %, yellow below 80 %, red above.
pub fn tone(pct: f32) -> [u8; 3] {
    if pct < 50.0 { PALETTE[10] } else if pct < 80.0 { PALETTE[11] } else { PALETTE[9] }
}

pub fn bytes(b: u64) -> String {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = b as f64;
    if b >= GIB { format!("{:.2} GiB", b / GIB) } else { format!("{:.2} MiB", b / (1024.0 * 1024.0)) }
}

pub fn uptime(secs: u64) -> String {
    let (d, h, m) = (secs / 86_400, secs / 3_600 % 24, secs / 60 % 60);
    let unit = |n: u64, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    let mut parts = Vec::with_capacity(3);
    if d > 0 { parts.push(unit(d, "day")); }
    if h > 0 { parts.push(unit(h, "hour")); }
    if m > 0 { parts.push(unit(m, "min")); }
    if parts.is_empty() { parts.push(unit(secs, "sec")); }
    parts.join(", ")
}

#[cfg(windows)]
pub(crate) use platform::console_font;

/// Windows build number (0 elsewhere), used to pick the logo. Read once.
pub fn windows_build() -> u64 {
    #[cfg(windows)]
    return platform::build();
    #[cfg(not(windows))]
    0
}

/// An environment variable, treating an empty one as unset.
pub(crate) fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.is_empty())
}

/// A value from os-release, with which Linux and the BSDs describe
/// themselves. The file is read once, however many values are asked for.
pub(crate) fn os_release(key: &str) -> Option<String> {
    static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let text = TEXT.get_or_init(|| {
        if cfg!(unix) {
            std::fs::read_to_string("/etc/os-release").or_else(|_| std::fs::read_to_string("/usr/lib/os-release")).unwrap_or_default()
        } else {
            String::new()
        }
    });
    text.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
        .map(|v| v.trim().trim_matches(['"', '\'']).to_string())
        .filter(|v| !v.is_empty())
}

/// Local address of the default route. The UDP "connect" only picks a route;
/// no packet is sent.
fn local_ip() -> Option<String> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("192.0.2.1:9").ok()?;
    Some(sock.local_addr().ok()?.ip().to_string())
}

// ---- Text shaping shared by every system ----

/// Turns a possibly empty probe result into a line.
fn add(lines: &mut Vec<Line>, key: &str, value: Option<String>) {
    lines.extend(value.map(|v| Line::new(key, v)));
}

/// "12 (scoop), 3 (choco)", leaving out managers with nothing installed.
fn package_list(counts: &[(usize, &str)]) -> Option<String> {
    let parts: Vec<String> = counts.iter().filter(|(n, _)| *n > 0).map(|(n, m)| format!("{n} ({m})")).collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

// The BSD reader has no portable display or GPU source.
#[cfg(not(any(target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly")))]
fn display_line(name: &str, value: String) -> Line {
    Line::new(if name.is_empty() { "Display".into() } else { format!("Display ({name})") }, value)
}

#[cfg(not(any(target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly")))]
/// GPU names with their memory when known, numbered when there are several.
fn gpu_lines(found: Vec<(String, Option<u64>)>) -> Vec<Line> {
    let many = found.len() > 1;
    found
        .into_iter()
        .enumerate()
        .map(|(n, (name, mem))| {
            let key = if many { format!("GPU {}", n + 1) } else { "GPU".into() };
            match mem.filter(|&m| m > 0) {
                Some(m) => Line::new(key, format!("{name} ({})", bytes(m))),
                None => Line::new(key, name),
            }
        })
        .collect()
}

fn cpu_text(name: &str, threads: usize, mhz: Option<u64>) -> String {
    let mut v = format!("{} ({threads})", name.split_whitespace().collect::<Vec<_>>().join(" "));
    if let Some(mhz) = mhz.filter(|&m| m > 0) {
        let _ = write!(v, " @ {:.2} GHz", mhz as f64 / 1000.0);
    }
    v
}

fn disk_line(mount: &str, used: u64, total: u64, fs: Option<&str>) -> Line {
    let mut l = Line::usage(format!("Disk ({mount})"), used, total);
    if let Some(fs) = fs.filter(|f| !f.is_empty()) {
        l.tail = format!(" - {fs}");
    }
    l
}

// Only FreeBSD among the BSDs reports a battery.
#[cfg(not(any(target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly")))]
/// `ac`: plugged in (None when unknown).
fn battery_text(pct: u32, ac: Option<bool>, charging: bool) -> String {
    let state = match ac {
        Some(true) if charging => " [AC Connected, Charging]",
        Some(true) => " [AC Connected]",
        Some(false) => " [Discharging]",
        None => "",
    };
    format!("{pct}%{state}")
}

/// Number of folders inside `path`, leaving out one named `skip`.
fn count_dirs(path: impl AsRef<std::path::Path>, skip: &str) -> usize {
    std::fs::read_dir(path)
        .map(|it| it.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && e.file_name() != skip).count())
        .unwrap_or(0)
}

/// "Maker Product (version)", for the Host and Board lines: leaves out the
/// placeholders firmware makers leave in these fields, a maker already named
/// in the product, and a version already in it. macOS names its model itself.
#[cfg(not(target_os = "macos"))]
fn model_text(maker: Option<String>, product: Option<String>, version: Option<String>) -> Option<String> {
    let product = product.filter(|p| !is_junk(p))?;
    let mut v = match maker.filter(|m| !is_junk(m) && !product.starts_with(m.as_str())) {
        Some(m) => format!("{m} {product}"),
        None => product,
    };
    if let Some(ver) = version.filter(|x| !is_junk(x) && !v.contains(x.as_str())) {
        let _ = write!(v, " ({ver})");
    }
    Some(v)
}

// macOS has no DMI tables and OpenBSD does not expose them.
#[cfg(not(any(target_os = "macos", target_os = "openbsd")))]
/// "Vendor version (date) [UEFI]"; `kind` is how the system booted.
fn bios_text(vendor: Option<String>, version: Option<String>, date: Option<String>, kind: Option<&str>) -> Option<String> {
    let version = version.filter(|v| !is_junk(v))?;
    let mut v = match vendor.filter(|m| !is_junk(m)) {
        Some(m) => format!("{m} {version}"),
        None => version,
    };
    if let Some(d) = date.filter(|d| !d.is_empty()) {
        let _ = write!(v, " ({})", iso_date(&d));
    }
    if let Some(k) = kind {
        let _ = write!(v, " [{k}]");
    }
    Some(v)
}

/// Firmware dates come as "MM/DD/YYYY" (SMBIOS); shown as "YYYY-MM-DD".
/// Anything else is kept as it is.
#[cfg(not(any(target_os = "macos", target_os = "openbsd")))]
fn iso_date(d: &str) -> String {
    let parts: Vec<&str> = d.trim().split('/').collect();
    match parts.as_slice() {
        [m, day, y] if y.len() == 4 && m.len() <= 2 && day.len() <= 2 && [m, day, y].iter().all(|p| p.bytes().all(|b| b.is_ascii_digit())) => {
            format!("{y}-{m:0>2}-{day:0>2}")
        }
        _ => d.trim().to_string(),
    }
}

/// First value of `key` in `[section]` of an INI-style file.
pub(crate) fn ini_get(text: &str, section: &str, key: &str) -> Option<String> {
    let mut current = "";
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            current = line.trim_matches(|c| c == '[' || c == ']');
        } else if current == section {
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim().trim_matches('"');
                if k.trim() == key && !v.is_empty() {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

/// Placeholder text firmware makers leave in the model fields.
fn is_junk(s: &str) -> bool {
    let l = s.trim().to_ascii_lowercase().replace('_', " ");
    l.is_empty()
        || ["to be filled", "system product name", "system manufacturer", "default string", "o.e.m.", "not applicable", "not specified", "type1productconfigid"]
            .iter()
            .any(|j| l.contains(j))
        || ["none", "unknown", "invalid", "x.x", "rev x.0x", "rev 1.xx", "0123456789", "xxxxx", "all series"].contains(&l.as_str())
}

// ---- Shell and terminal, found by walking up the process tree ----

fn shell_name(exe: &str) -> Option<String> {
    Some(
        match exe {
            "pwsh" => "PowerShell",
            "powershell" => "Windows PowerShell",
            "cmd" => "Command Prompt",
            "nu" => "Nushell",
            "bash" | "zsh" | "fish" | "sh" | "dash" | "ksh" | "mksh" | "tcsh" | "csh" | "elvish" | "xonsh" | "ion" | "oil" => exe,
            _ => return None,
        }
        .to_string(),
    )
}

fn terminal_name(exe: &str) -> Option<String> {
    Some(
        match exe {
            "windowsterminal" => "Windows Terminal",
            "com.termux" => "Termux",
            "openconsole" | "conhost" => "Windows Console",
            "code" => "Visual Studio Code",
            "wezterm-gui" | "wezterm" => "WezTerm",
            "conemu64" | "conemu" => "ConEmu",
            "gnome-terminal-server" | "gnome-terminal" => "GNOME Terminal",
            "konsole" => "Konsole",
            "ptyxis" | "ptyxis-agent" => "Ptyxis",
            "xfce4-terminal" => "Xfce Terminal",
            "terminal" => "Apple Terminal",
            "iterm2" => "iTerm2",
            "alacritty" | "kitty" | "foot" | "mintty" | "tabby" | "hyper" | "rio" | "ghostty" | "warp" | "st" | "xterm"
            | "urxvt" | "sakura" | "terminator" | "tilix" | "guake" | "yakuake" | "lxterminal" | "terminology" | "qterminal" => exe,
            _ => return None,
        }
        .to_string(),
    )
}

fn terminal_from_env() -> Option<String> {
    if env("WT_SESSION").is_some() {
        return Some("Windows Terminal".into());
    }
    if env("KONSOLE_VERSION").is_some() {
        return Some("Konsole".into());
    }
    if env("TERMUX_VERSION").is_some() {
        return Some("Termux".into());
    }
    env("TERM_PROGRAM").map(|t| match t.as_str() {
        "Apple_Terminal" => "Apple Terminal".into(),
        "iTerm.app" => "iTerm2".into(),
        "vscode" => "Visual Studio Code".into(),
        _ => t,
    })
}

/// Walks up from our parent process to find the shell and the terminal we
/// run in. `parent_of(pid)` gives a process's parent id and executable name.
fn walk_parents(parent_of: impl Fn(u32) -> Option<(u32, String)>) -> (Option<String>, Option<String>) {
    let (mut shell, mut term) = (None, None);
    let mut pid = std::process::id();
    for _ in 0..16 {
        let Some((ppid, _)) = parent_of(pid) else { break };
        let Some((_, exe)) = parent_of(ppid) else { break };
        let exe = exe.to_ascii_lowercase();
        // Login shells show up as "-bash"; Windows names end in ".exe".
        let exe = exe.trim_start_matches('-').trim_end_matches(".exe");
        match exe {
            "explorer" => {
                shell = shell.or_else(|| Some("Windows Explorer".into()));
                break;
            }
            "systemd" | "init" | "launchd" | "sshd" => break,
            _ => {}
        }
        shell = shell.or_else(|| shell_name(exe));
        term = term.or_else(|| terminal_name(exe));
        if term.is_some() || ppid == 0 || ppid == pid {
            break;
        }
        pid = ppid;
    }
    let shell = shell.or_else(|| {
        let sh = env("SHELL")?;
        let exe = sh.rsplit(['/', '\\']).next()?.trim_end_matches(".exe");
        Some(exe.to_string()).filter(|s| !s.is_empty())
    });
    (shell, term.or_else(terminal_from_env))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(not(any(target_os = "macos", target_os = "openbsd")))]
    fn firmware_text() {
        let s = |v: &str| Some(v.to_string());
        assert_eq!(model_text(s("ASUSTeK COMPUTER INC."), s("PRIME B550-PLUS"), s("Rev X.0x")).unwrap(), "ASUSTeK COMPUTER INC. PRIME B550-PLUS");
        assert_eq!(model_text(s("LENOVO"), s("LENOVO 20XW"), s("SDK0J40697 WIN")).unwrap(), "LENOVO 20XW (SDK0J40697 WIN)");
        assert_eq!(model_text(s("Default string"), s("To be filled by O.E.M."), None), None);
        assert_eq!(
            bios_text(s("American Megatrends Inc."), s("2803"), s("04/27/2022"), Some("UEFI")).unwrap(),
            "American Megatrends Inc. 2803 (2022-04-27) [UEFI]"
        );
        assert_eq!(bios_text(None, s("1.2"), s("2/3/2021"), None).unwrap(), "1.2 (2021-02-03)");
        assert_eq!(bios_text(s("x"), None, s("01/01/2020"), Some("UEFI")), None);
        assert_eq!(iso_date("20230115"), "20230115");
        assert_eq!(iso_date("13/2021"), "13/2021");
    }

    #[test]
    fn placeholders() {
        for junk in ["To Be Filled By O.E.M.", "Default string", "None", "unknown", "  ", "x.x", "Not Specified", "System Product Name"] {
            assert!(is_junk(junk), "{junk:?}");
        }
        for real in ["Nonesuch Board", "ThinkPad X1", "B550"] {
            assert!(!is_junk(real), "{real:?}");
        }
    }
}

/// Shared by Linux and macOS.
#[cfg(unix)]
mod unix {
    use std::ffi::{CStr, CString};

    pub fn hostname() -> String {
        let mut buf = [0u8; 256];
        if unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) } != 0 {
            return String::new();
        }
        CStr::from_bytes_until_nul(&buf).map(|c| c.to_string_lossy().into_owned()).unwrap_or_default()
    }

    pub fn user() -> String {
        if let Some(u) = super::env("USER").or_else(|| super::env("LOGNAME")) {
            return u;
        }
        unsafe {
            let pw = libc::getpwuid(libc::getuid());
            if pw.is_null() || (*pw).pw_name.is_null() {
                return String::new();
            }
            CStr::from_ptr((*pw).pw_name).to_string_lossy().into_owned()
        }
    }

    /// Used and total bytes of the file system holding `path`.
    pub fn disk(path: &str) -> Option<(u64, u64)> {
        let c = CString::new(path).ok()?;
        let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
            return None;
        }
        let unit = s.f_frsize as u64;
        let (total, free) = (s.f_blocks as u64 * unit, s.f_bfree as u64 * unit);
        (total > 0).then(|| (total - free, total))
    }

    pub fn locale() -> Option<String> {
        ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| super::env(k))
    }

    /// The kernel's release, as `uname -r` gives it.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    pub fn kernel_release() -> Option<String> {
        let mut u: libc::utsname = unsafe { std::mem::zeroed() };
        if unsafe { libc::uname(&mut u) } != 0 {
            return None;
        }
        let r = unsafe { CStr::from_ptr(u.release.as_ptr()) }.to_string_lossy().trim().to_string();
        (!r.is_empty()).then_some(r)
    }

    pub fn home() -> String {
        super::env("HOME").unwrap_or_default()
    }

    /// The desktop environment, as the session names it: the last of
    /// "ubuntu:GNOME" is the desktop itself.
    #[cfg(not(target_os = "macos"))]
    pub fn desktop() -> Option<String> {
        let d = super::env("XDG_CURRENT_DESKTOP").or_else(|| super::env("DESKTOP_SESSION"))?;
        d.rsplit(':').next().map(String::from)
    }

    /// GTK theme, icons, font and cursor, from the GTK or KDE settings files.
    /// Shared by Linux and the BSDs, whose desktops keep them in the same place.
    #[cfg(not(target_os = "macos"))]
    pub fn appearance() -> [Option<String>; 4] {
        let home = home();
        let gtk = std::fs::read_to_string(format!("{home}/.config/gtk-3.0/settings.ini"))
            .or_else(|_| std::fs::read_to_string(format!("{home}/.config/gtk-4.0/settings.ini")))
            .unwrap_or_default();
        let kde = std::fs::read_to_string(format!("{home}/.config/kdeglobals")).unwrap_or_default();
        let g = |k: &str| super::ini_get(&gtk, "Settings", k);
        let theme = g("gtk-theme-name").or_else(|| super::ini_get(&kde, "KDE", "LookAndFeelPackage")).map(|t| {
            match g("gtk-application-prefer-dark-theme").as_deref() {
                Some("1") | Some("true") => format!("{t} (Dark)"),
                _ => t,
            }
        });
        let icons = g("gtk-icon-theme-name").or_else(|| super::ini_get(&kde, "Icons", "Theme"));
        let font = g("gtk-font-name").or_else(|| super::ini_get(&kde, "General", "font").map(|f| f.split(',').take(2).collect::<Vec<_>>().join(" ")));
        let cursor = g("gtk-cursor-theme-name").map(|c| match g("gtk-cursor-theme-size") {
            Some(px) => format!("{c} ({px}px)"),
            None => c,
        });
        [theme, icons, font, cursor]
    }
}

// One module per system. The BSDs used to fall through to the Linux reader,
// which compiles there but finds almost nothing: it reads /proc and /sys,
// which those systems do not have.
#[cfg_attr(windows, path = "platform/windows.rs")]
#[cfg_attr(target_os = "macos", path = "platform/macos.rs")]
// Android runs a Linux kernel: the same files in /proc and /sys, plus its
// own system properties, read where they differ.
#[cfg_attr(any(target_os = "linux", target_os = "android"), path = "platform/linux.rs")]
#[cfg_attr(
    any(target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly"),
    path = "platform/bsd.rs"
)]
mod platform;
