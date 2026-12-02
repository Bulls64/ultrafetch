//! Logos drawn with characters: one built in per operating system, coloured
//! with a vertical gradient, or one read from a text file in Fastfetch's format.
//! The right one is picked from the running system.

use std::path::PathBuf;

pub struct Logo {
    pub name: &'static str,
    pub lines: &'static [&'static str],
    top: [u8; 3],
    bottom: [u8; 3],
}

impl Logo {
    /// Colour of line `i`, blending from the top colour to the bottom one.
    fn color(&self, i: usize) -> [u8; 3] {
        let t = i.min(self.lines.len().saturating_sub(1)) as f32 / (self.lines.len().saturating_sub(1)).max(1) as f32;
        let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        [mix(self.top[0], self.bottom[0]), mix(self.top[1], self.bottom[1]), mix(self.top[2], self.bottom[2])]
    }

    /// Ready to draw; the keys and the title take the top colour.
    pub fn art(&self) -> Art {
        Art { lines: self.lines.iter().enumerate().map(|(i, l)| vec![(l.to_string(), Some(self.color(i)))]).collect(), key: self.top }
    }
}

/// Four flat panes.
pub static WINDOWS_11: Logo = Logo {
    name: "windows11",
    lines: &[
        "lllllllllllll  lllllllllllll",
        "lllllllllllll  lllllllllllll",
        "lllllllllllll  lllllllllllll",
        "lllllllllllll  lllllllllllll",
        "lllllllllllll  lllllllllllll",
        "lllllllllllll  lllllllllllll",
        "lllllllllllll  lllllllllllll",
        "",
        "lllllllllllll  lllllllllllll",
        "lllllllllllll  lllllllllllll",
        "lllllllllllll  lllllllllllll",
        "lllllllllllll  lllllllllllll",
        "lllllllllllll  lllllllllllll",
        "lllllllllllll  lllllllllllll",
        "lllllllllllll  lllllllllllll",
    ],
    top: [0x00, 0xa2, 0xed],
    bottom: [0x00, 0x78, 0xd4],
};

/// Four panes in perspective, the right side closer.
pub static WINDOWS_10: Logo = Logo {
    name: "windows10",
    lines: &[
        "                        lllll",
        "               llllllllllllll",
        "     llllllll  llllllllllllll",
        "lllllllllllll  llllllllllllll",
        "lllllllllllll  llllllllllllll",
        "lllllllllllll  llllllllllllll",
        "lllllllllllll  llllllllllllll",
        "lllllllllllll  llllllllllllll",
        "lllllllllllll  llllllllllllll",
        "",
        "lllllllllllll  llllllllllllll",
        "lllllllllllll  llllllllllllll",
        "lllllllllllll  llllllllllllll",
        "lllllllllllll  llllllllllllll",
        "lllllllllllll  llllllllllllll",
        "lllllllllllll  llllllllllllll",
        "     llllllll  llllllllllllll",
        "               llllllllllllll",
        "                        lllll",
    ],
    top: [0x00, 0xb4, 0xf0],
    bottom: [0x00, 0x8c, 0xe0],
};

/// A penguin.
pub static LINUX: Logo = Logo {
    name: "linux",
    lines: &[
        "      .-\"\"\"\"-.",
        "     /  _  _  \\",
        "    |  (o)(o)  |",
        "    |    /\\    |",
        "     \\  `--'  /",
        "   .-'        '-.",
        "  /   .-\"\"\"\"-.   \\",
        " /   /        \\   \\",
        "|   |          |   |",
        "|   |          |   |",
        " \\   \\        /   /",
        "  '._ '------' _.'",
        "   __/ |    | \\__",
        "  (____/    \\____)",
    ],
    top: [0xe6, 0xe6, 0xe6],
    bottom: [0xf5, 0xc2, 0x11],
};

/// An apple with a bite out of its side.
pub static MACOS: Logo = Logo {
    name: "macos",
    lines: &[
        "               ,/",
        "             ,'/",
        "      .--.  /'.--.",
        "    .'    `''    `.",
        "   /               \\",
        "  |              .-'",
        "  |             (",
        "  |             (",
        "  |              '-.",
        "   \\               /",
        "    \\             /",
        "     '.   .--.  .'",
        "       '-'    '-'",
    ],
    top: [0x5e, 0xbd, 0x3e],
    bottom: [0x96, 0x3d, 0x97],
};

/// Neutral shape for systems without a logo of their own here.
pub static GENERIC: Logo = Logo {
    name: "generic",
    lines: &[
        "       /\\",
        "      /  \\",
        "     / /\\ \\",
        "    / /  \\ \\",
        "   / / /\\ \\ \\",
        "  / / /  \\ \\ \\",
        " / / / /\\ \\ \\ \\",
        "/ / / /  \\ \\ \\ \\",
        "\\ \\ \\ \\  / / / /",
        " \\ \\ \\ \\/ / / /",
        "  \\ \\ \\  / / /",
        "   \\ \\ \\/ / /",
        "    \\ \\  / /",
        "     \\ \\/ /",
        "      \\  /",
        "       \\/",
    ],
    top: [0x47, 0xc4, 0xff],
    bottom: [0xb0, 0x7c, 0xff],
};

/// No logo at all.
pub static NONE: Logo = Logo { name: "none", lines: &[], top: [0x47, 0xc4, 0xff], bottom: [0x47, 0xc4, 0xff] };

pub static ALL: [&Logo; 6] = [&WINDOWS_11, &WINDOWS_10, &LINUX, &MACOS, &GENERIC, &NONE];

pub fn by_name(name: &str) -> Option<&'static Logo> {
    ALL.into_iter().find(|l| l.name.eq_ignore_ascii_case(name))
}

/// The logo of the running operating system.
pub fn detect() -> &'static Logo {
    if cfg!(windows) {
        if crate::info::windows_build() >= 22000 { &WINDOWS_11 } else { &WINDOWS_10 }
    } else if cfg!(target_os = "macos") {
        &MACOS
    } else if cfg!(target_os = "linux") {
        &LINUX
    } else {
        &GENERIC
    }
}

// ---- Logos ready to draw ----

/// A logo ready to draw: each line split into runs of one colour. `None` is the
/// terminal's own text colour.
pub struct Art {
    pub lines: Vec<Vec<(String, Option<[u8; 3]>)>>,
    /// Colour of the keys and the title.
    pub key: [u8; 3],
}

impl Art {
    /// Widest line, in characters.
    pub fn width(&self) -> usize {
        self.lines.iter().map(|l| l.iter().map(|(t, _)| t.chars().count()).sum::<usize>()).max().unwrap_or(0)
    }
}

// ---- Logo files in Fastfetch's format ----

/// Reads a logo in Fastfetch's text format. `$1` to `$9` switch to that colour
/// until the next switch, carrying over to the following lines; `$$` is a dollar
/// sign, and so is a `$` followed by anything else; a tab is four spaces. Text
/// before the first switch keeps the terminal's colour. `colors[n]` is the
/// colour of `$n+1`.
pub fn parse_fastfetch(text: &str, colors: &[[u8; 3]; 9]) -> Art {
    let mut current: Option<[u8; 3]> = None;
    let mut lines = Vec::new();
    for raw in text.trim_start_matches('\u{feff}').lines() {
        let mut runs: Vec<(String, Option<[u8; 3]>)> = Vec::new();
        let mut buf = String::new();
        let mut chars = raw.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\t' => buf.push_str("    "),
                '$' => match chars.peek() {
                    Some(&d @ '1'..='9') => {
                        chars.next();
                        if !buf.is_empty() {
                            runs.push((std::mem::take(&mut buf), current));
                        }
                        current = Some(colors[d as usize - '1' as usize]);
                    }
                    Some('$') => {
                        chars.next();
                        buf.push('$');
                    }
                    _ => buf.push('$'),
                },
                // Raw terminal codes that some files carry are dropped: kept,
                // they would be counted as visible text and break the columns.
                '\x1b' if chars.peek() == Some(&'[') => {
                    chars.next();
                    for n in chars.by_ref() {
                        if n.is_ascii_alphabetic() {
                            break;
                        }
                    }
                }
                _ => buf.push(c),
            }
        }
        if !buf.is_empty() || runs.is_empty() {
            runs.push((buf, current));
        }
        lines.push(runs);
    }
    while lines.last().is_some_and(|l| l.iter().all(|(t, _)| t.trim().is_empty())) {
        lines.pop();
    }
    Art { lines, key: colors[0] }
}

/// Colours of `$1` to `$9` when the command line gives none: the colour the
/// system declares for itself first, then the usual terminal colours.
pub fn default_colors() -> [[u8; 3]; 9] {
    let p = crate::info::PALETTE;
    let mut c = [p[12], p[15], p[12], p[9], p[10], p[11], p[13], p[14], p[8]];
    if let Some(own) = crate::info::os_release("ANSI_COLOR").as_deref().and_then(ansi_color) {
        c[0] = own;
    }
    c
}

const COLOR_NAMES: [&str; 8] = ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"];

/// A colour from the command line: "#rrggbb", or a terminal colour name such as
/// "red" or "bright-red".
pub fn parse_color(s: &str) -> Option<[u8; 3]> {
    let s = s.trim().to_ascii_lowercase();
    if let Some(h) = s.strip_prefix('#') {
        if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let v = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
        return Some([v(0)?, v(2)?, v(4)?]);
    }
    let (bright, base) = match s.strip_prefix("bright-") {
        Some(b) => (true, b),
        None => (false, s.as_str()),
    };
    let i = COLOR_NAMES.iter().position(|n| *n == base)?;
    Some(crate::info::PALETTE[i + if bright { 8 } else { 0 }])
}

/// A colour written as terminal codes, as os-release's `ANSI_COLOR` does:
/// "0;38;2;233;84;32" (exact colour) or "1;34" (bold blue).
pub fn ansi_color(s: &str) -> Option<[u8; 3]> {
    let p: Vec<u32> = s.split(';').filter_map(|x| x.trim().parse().ok()).collect();
    if let Some(i) = p.windows(2).position(|w| w == [38, 2]) {
        if let [r, g, b, ..] = &p[i + 2..] {
            return Some([(*r).min(255) as u8, (*g).min(255) as u8, (*b).min(255) as u8]);
        }
    }
    let bold = p.contains(&1);
    p.iter().rev().find_map(|&c| match c {
        30..=37 => Some(crate::info::PALETTE[(c - 30) as usize + if bold { 8 } else { 0 }]),
        90..=97 => Some(crate::info::PALETTE[(c - 90) as usize + 8]),
        _ => None,
    })
}

/// Folder searched for logo files: `%APPDATA%\\ultrafetch\\logos` on Windows,
/// `$XDG_CONFIG_HOME/ultrafetch/logos` (by default `~/.config/...`) elsewhere.
pub fn folder() -> Option<PathBuf> {
    crate::config::dir().map(|d| d.join("logos"))
}

/// File names tried in that folder, most specific first, matching Fastfetch's
/// own file names: on Linux and the BSDs the distribution's ID, then the ones
/// it derives from (ubuntu, then debian); windows_11 or windows_10, then
/// windows; macos.
fn names() -> Vec<String> {
    if cfg!(windows) {
        let version = if crate::info::windows_build() >= 22000 { "windows_11" } else { "windows_10" };
        vec![version.into(), "windows".into()]
    } else if cfg!(target_os = "macos") {
        vec!["macos".into()]
    } else {
        let mut n: Vec<String> = crate::info::os_release("ID").into_iter().collect();
        if let Some(like) = crate::info::os_release("ID_LIKE") {
            n.extend(like.split_whitespace().map(String::from));
        }
        n.push(std::env::consts::OS.into());
        n
    }
}

/// The logo file meant for this system, if one sits in the folder.
pub fn find_file() -> Option<PathBuf> {
    let dir = folder()?;
    names().into_iter().map(|n| dir.join(format!("{}.txt", n.to_ascii_lowercase()))).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: [[u8; 3]; 9] = [[1, 0, 0], [2, 0, 0], [3, 0, 0], [4, 0, 0], [5, 0, 0], [6, 0, 0], [7, 0, 0], [8, 0, 0], [9, 0, 0]];

    #[test]
    fn markers_switch_colours_and_carry_to_the_next_line() {
        let a = parse_fastfetch("ab$1cd$2ef\ngh$3ij", &C);
        assert_eq!(a.lines[0], vec![("ab".to_string(), None), ("cd".to_string(), Some(C[0])), ("ef".to_string(), Some(C[1]))]);
        assert_eq!(a.lines[1], vec![("gh".to_string(), Some(C[1])), ("ij".to_string(), Some(C[2]))]);
        assert_eq!(a.key, C[0]);
    }

    #[test]
    fn dollar_signs_that_are_not_markers_stay() {
        let a = parse_fastfetch("$1a$$b$xc$", &C);
        assert_eq!(a.lines[0], vec![("a$b$xc$".to_string(), Some(C[0]))]);
    }

    #[test]
    fn tabs_trailing_blank_lines_and_windows_line_ends() {
        let a = parse_fastfetch("\u{feff}$1\tx\r\n  \r\n\n", &C);
        assert_eq!(a.lines.len(), 1);
        assert_eq!(a.lines[0], vec![("    x".to_string(), Some(C[0]))]);
        assert_eq!(a.width(), 5);
    }

    #[test]
    fn raw_terminal_codes_are_dropped() {
        let a = parse_fastfetch("\x1b[1;31mab", &C);
        assert_eq!(a.width(), 2);
    }

    #[test]
    fn os_release_colours() {
        assert_eq!(ansi_color("0;38;2;233;84;32"), Some([233, 84, 32]));
        assert_eq!(ansi_color("1;34"), Some(crate::info::PALETTE[12]));
        assert_eq!(ansi_color("0;31"), Some(crate::info::PALETTE[1]));
        assert_eq!(ansi_color("nonsense"), None);
    }

    #[test]
    fn command_line_colours() {
        assert_eq!(parse_color("#E95420"), Some([0xe9, 0x54, 0x20]));
        assert_eq!(parse_color(" red "), Some(crate::info::PALETTE[1]));
        assert_eq!(parse_color("bright-blue"), Some(crate::info::PALETTE[12]));
        assert_eq!(parse_color("#12345"), None);
        assert_eq!(parse_color("orange"), None);
    }
}
