//! The font of the terminal Ultrafetch runs in, read from that terminal's own
//! settings. Each terminal keeps them in its own place and format, so this
//! covers the common ones and leaves the line out for the others (GNOME
//! Terminal and Ptyxis keep theirs in dconf, Apple Terminal and iTerm2 in
//! binary property lists, WezTerm in Lua).

use crate::config::base_dir;
use crate::info::ini_get;
use crate::jsonc::{self, Value};
use std::path::PathBuf;

/// "Cascadia Mono (12pt)" for the terminal named as the Terminal line names it.
pub fn detect(terminal: &str) -> Option<String> {
    match terminal {
        "Windows Terminal" => windows_terminal(),
        #[cfg(windows)]
        "Windows Console" => crate::info::console_font(),
        "Visual Studio Code" => vscode(),
        "kitty" => kitty(),
        "alacritty" => alacritty(),
        "foot" => foot(),
        "Konsole" => konsole(),
        "Xfce Terminal" => xfce(),
        _ => None,
    }
}

fn env(key: &str) -> Option<PathBuf> {
    crate::info::env(key).map(PathBuf::from)
}

fn read(path: impl Into<PathBuf>) -> Option<String> {
    std::fs::read_to_string(path.into()).ok()
}

/// "Name (12pt)", or the name alone when the size is unknown.
fn with_size(name: &str, size: Option<f64>) -> String {
    let name = name.trim().trim_matches(['"', '\'']);
    match size.filter(|s| *s > 0.0) {
        Some(s) => format!("{name} ({}pt)", trim_num(s)),
        None => name.to_string(),
    }
}

/// 12.0 → "12", 10.5 → "10.5".
fn trim_num(n: f64) -> String {
    let s = format!("{n:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The first font of a CSS-style list: "'Fira Code', monospace" → "Fira Code".
fn first_family(list: &str) -> &str {
    list.split(',').next().unwrap_or(list).trim().trim_matches(['"', '\''])
}

// ---- Windows Terminal ----

fn windows_terminal() -> Option<String> {
    let local = env("LOCALAPPDATA")?;
    let text = [
        r"Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json",
        r"Packages\Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe\LocalState\settings.json",
        r"Microsoft\Windows Terminal\settings.json",
    ]
    .iter()
    .find_map(|p| read(local.join(p)))?;
    let profile = std::env::var("WT_PROFILE_ID").ok();
    windows_terminal_font(&jsonc::parse(&text)?, profile.as_deref())
}

/// The font of `profile` (its GUID, from WT_PROFILE_ID), else the default
/// profile settings, else Windows Terminal's own default.
fn windows_terminal_font(settings: &Value, profile: Option<&str>) -> Option<String> {
    let profiles = settings.get("profiles");
    // Older files hold the list directly; newer ones split defaults and list.
    let list = profiles.and_then(|p| p.as_arr().or_else(|| p.get("list").and_then(Value::as_arr))).unwrap_or_default();
    let mine = profile.and_then(|id| {
        list.iter().find(|p| p.get("guid").and_then(Value::as_str).is_some_and(|g| g.eq_ignore_ascii_case(id)))
    });
    let defaults = profiles.and_then(|p| p.get("defaults"));
    // A profile's "font" object may set only some fields, so each falls back on its own.
    let field = |obj: &str, old: &str| {
        [mine, defaults].into_iter().flatten().find_map(|p| p.get("font").and_then(|f| f.get(obj)).or_else(|| p.get(old)))
    };
    let face = field("face", "fontFace").and_then(Value::as_str).unwrap_or("Cascadia Mono");
    let size = field("size", "fontSize").and_then(Value::as_num).unwrap_or(12.0);
    Some(with_size(face, Some(size)))
}

// ---- Visual Studio Code ----

fn vscode() -> Option<String> {
    let path = if cfg!(target_os = "macos") {
        env("HOME")?.join("Library/Application Support/Code/User/settings.json")
    } else {
        base_dir()?.join("Code").join("User").join("settings.json")
    };
    // No settings file means every setting is at its default.
    let settings = read(path).and_then(|t| jsonc::parse(&t)).unwrap_or(Value::Obj(Vec::new()));
    Some(vscode_font(&settings))
}

/// The terminal follows the editor font unless it has its own; these are
/// VS Code's built-in defaults otherwise.
fn vscode_font(settings: &Value) -> String {
    let get = |k: &str| settings.get(k).and_then(Value::as_str).filter(|s| !s.trim().is_empty());
    let family = get("terminal.integrated.fontFamily").or_else(|| get("editor.fontFamily")).map(first_family).unwrap_or(if cfg!(windows) {
        "Consolas"
    } else if cfg!(target_os = "macos") {
        "Menlo"
    } else {
        "Droid Sans Mono"
    });
    let default_size = if cfg!(target_os = "macos") { 12.0 } else { 14.0 };
    let size = settings.get("terminal.integrated.fontSize").and_then(Value::as_num).unwrap_or(default_size);
    with_size(family, Some(size))
}

// ---- kitty, alacritty, foot ----

fn kitty() -> Option<String> {
    let dir = env("KITTY_CONFIG_DIRECTORY").or_else(|| base_dir().map(|c| c.join("kitty")))?;
    Some(kitty_font(&read(dir.join("kitty.conf")).unwrap_or_default()))
}

/// kitty.conf is "key value" per line; the last setting of a key wins.
fn kitty_font(conf: &str) -> String {
    let (mut family, mut size) = ("monospace".to_string(), 11.0);
    for line in conf.lines().map(str::trim) {
        let Some((key, value)) = line.split_once(char::is_whitespace) else { continue };
        match key {
            "font_family" => family = value.trim().to_string(),
            "font_size" => size = value.trim().parse().unwrap_or(size),
            _ => {}
        }
    }
    with_size(&family, Some(size))
}

fn alacritty() -> Option<String> {
    Some(alacritty_font(&read(base_dir()?.join("alacritty").join("alacritty.toml")).unwrap_or_default()))
}

/// Reads `family` under [font.normal] (or `normal = { family = ... }` under
/// [font]) and `size` under [font] from alacritty.toml.
fn alacritty_font(toml: &str) -> String {
    let unquote = |v: &str| v.split('#').next().unwrap_or(v).trim().trim_matches(['"', '\'']).to_string();
    let (mut family, mut size) = (None, None);
    let mut section = String::new();
    for line in toml.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.trim_matches(['[', ']']).trim().to_string();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        match (section.as_str(), key.trim()) {
            ("font.normal", "family") => family = Some(unquote(value)),
            ("font", "size") => size = unquote(value).parse().ok(),
            ("font", "normal") => {
                if let Some((_, rest)) = value.split_once("family") {
                    let rest = rest.trim_start().trim_start_matches('=');
                    family = Some(unquote(rest.split([',', '}']).next().unwrap_or(rest)));
                }
            }
            _ => {}
        }
    }
    let default = if cfg!(windows) {
        "Consolas"
    } else if cfg!(target_os = "macos") {
        "Menlo"
    } else {
        "monospace"
    };
    with_size(family.as_deref().unwrap_or(default), Some(size.unwrap_or(11.25)))
}

fn foot() -> Option<String> {
    let ini = read(base_dir()?.join("foot/foot.ini")).unwrap_or_default();
    // Settings before any [section] header belong to [main].
    let font = ini_get(&format!("[main]\n{ini}"), "main", "font").unwrap_or_else(|| "monospace:size=8".into());
    Some(fontconfig_font(&font))
}

/// A fontconfig pattern such as "Fira Code:size=11, Noto Emoji" → "Fira Code (11pt)".
fn fontconfig_font(pattern: &str) -> String {
    let first = pattern.split(',').next().unwrap_or(pattern);
    let mut parts = first.split(':');
    let name = parts.next().unwrap_or(first);
    let size = parts.find_map(|p| p.trim().strip_prefix("size=")).and_then(|s| s.parse().ok());
    with_size(name, size)
}

// ---- Konsole, Xfce Terminal ----

fn konsole() -> Option<String> {
    let config = base_dir()?;
    let data = env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share")))?;
    let rc = read(config.join("konsolerc")).unwrap_or_default();
    let profile = ini_get(&rc, "Desktop Entry", "DefaultProfile").and_then(|p| read(data.join("konsole").join(p)));
    // A profile without its own font uses the system's fixed-width font.
    let font = profile
        .and_then(|p| ini_get(&p, "Appearance", "Font"))
        .or_else(|| ini_get(&read(config.join("kdeglobals")).unwrap_or_default(), "General", "fixed"))?;
    Some(qt_font(&font))
}

/// A Qt font description, "Hack,10,-1,5,50,0,0,0,0,0" → "Hack (10pt)".
fn qt_font(desc: &str) -> String {
    let mut parts = desc.split(',');
    let name = parts.next().unwrap_or(desc);
    with_size(name, parts.next().and_then(|s| s.trim().parse().ok()))
}

fn xfce() -> Option<String> {
    let rc = read(base_dir()?.join("xfce4/terminal/terminalrc"))?;
    if ini_get(&rc, "Configuration", "FontUseSystem").is_some_and(|v| v.eq_ignore_ascii_case("true")) {
        return None;
    }
    Some(pango_font(&ini_get(&rc, "Configuration", "FontName")?))
}

/// A Pango description, "DejaVu Sans Mono Bold 12" → "DejaVu Sans Mono Bold (12pt)".
fn pango_font(desc: &str) -> String {
    match desc.trim().rsplit_once(' ') {
        Some((name, size)) if size.parse::<f64>().is_ok() => with_size(name, size.parse().ok()),
        _ => desc.trim().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_terminal_profile_then_defaults_then_builtin() {
        let s = jsonc::parse(
            r#"{
              // comment
              "profiles": {
                "defaults": { "font": { "face": "JetBrains Mono", "size": 11 } },
                "list": [
                  { "guid": "{AAA}", "name": "PowerShell", "font": { "size": 13.5 } },
                  { "guid": "{bbb}", "fontFace": "Consolas" },
                ]
              }
            }"#,
        )
        .unwrap();
        assert_eq!(windows_terminal_font(&s, Some("{aaa}")).unwrap(), "JetBrains Mono (13.5pt)");
        assert_eq!(windows_terminal_font(&s, Some("{BBB}")).unwrap(), "Consolas (11pt)");
        assert_eq!(windows_terminal_font(&s, None).unwrap(), "JetBrains Mono (11pt)");
        assert_eq!(windows_terminal_font(&jsonc::parse("{}").unwrap(), None).unwrap(), "Cascadia Mono (12pt)");
        // The old layout: "profiles" is the list itself.
        let old = jsonc::parse(r#"{"profiles": [{"guid": "{c}", "fontFace": "Lucida Console", "fontSize": 10}]}"#).unwrap();
        assert_eq!(windows_terminal_font(&old, Some("{c}")).unwrap(), "Lucida Console (10pt)");
    }

    #[test]
    fn vscode_terminal_then_editor_font() {
        let s = jsonc::parse(r#"{"editor.fontFamily": "'Fira Code', monospace", "terminal.integrated.fontSize": 13}"#).unwrap();
        assert_eq!(vscode_font(&s), "Fira Code (13pt)");
        let s = jsonc::parse(r#"{"terminal.integrated.fontFamily": "MesloLGS NF", "editor.fontFamily": "Hack"}"#).unwrap();
        assert!(vscode_font(&s).starts_with("MesloLGS NF ("));
    }

    #[test]
    fn text_formats() {
        assert_eq!(kitty_font("# x\nfont_family      Fira Code\nfont_size 12.0\nfont_size 13\n"), "Fira Code (13pt)");
        assert_eq!(kitty_font(""), "monospace (11pt)");
        assert_eq!(alacritty_font("[font]\nsize = 12.5\n\n[font.normal]\nfamily = \"Hack\" # mine\nstyle = \"Regular\"\n"), "Hack (12.5pt)");
        assert_eq!(alacritty_font("[font]\nnormal = { family = \"Iosevka\", style = \"Regular\" }\nsize = 10\n"), "Iosevka (10pt)");
        assert_eq!(fontconfig_font("Fira Code:size=11:weight=bold, Noto Color Emoji"), "Fira Code (11pt)");
        assert_eq!(fontconfig_font("monospace"), "monospace");
        assert_eq!(qt_font("Hack,10,-1,5,50,0,0,0,0,0"), "Hack (10pt)");
        assert_eq!(pango_font("DejaVu Sans Mono 12"), "DejaVu Sans Mono (12pt)");
        assert_eq!(pango_font("Monospace"), "Monospace");
    }
}
