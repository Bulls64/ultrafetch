//! The configuration file: settings used on every run, so they need not be
//! typed each time. Options given on the command line take precedence.
//!
//! The file is TOML, limited to what the settings need: `key = value` pairs,
//! where a value is a string ("..." or '...'), true or false, or a list of
//! strings that may span several lines. Comments start with `#`. Keeping to
//! this subset avoids a parser dependency.

use std::path::{Path, PathBuf};

/// The settings a configuration file can hold. Each is `None` when absent.
#[derive(Debug, Default, PartialEq)]
pub struct Config {
    pub structure: Option<Vec<String>>,
    pub logo: Option<String>,
    /// Already resolved against the file's folder when relative.
    pub logo_file: Option<PathBuf>,
    pub logo_colors: Option<Vec<String>>,
    /// `Some(true)` always, `Some(false)` never, `None` automatic.
    pub color: Option<Option<bool>>,
}

/// Where programs keep their settings: `%APPDATA%` on Windows,
/// `$XDG_CONFIG_HOME` or `~/.config` elsewhere.
pub fn base_dir() -> Option<PathBuf> {
    use crate::info::env;
    if cfg!(windows) {
        env("APPDATA").map(PathBuf::from)
    } else {
        env("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| env("HOME").map(|h| PathBuf::from(h).join(".config")))
    }
}

/// Ultrafetch's own settings folder, in `base_dir`.
pub fn dir() -> Option<PathBuf> {
    base_dir().map(|b| b.join("ultrafetch"))
}

/// The configuration file read when no other is named.
pub fn default_path() -> Option<PathBuf> {
    dir().map(|d| d.join("config.toml"))
}

/// Reads the file at `path`. `Ok(None)` when it does not exist and
/// `must_exist` is false; any other problem is an error naming the file.
pub fn load(path: &Path, must_exist: bool) -> Result<Option<Config>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !must_exist => return Ok(None),
        Err(e) => return Err(format!("cannot read config file '{}': {e}", path.display())),
    };
    let base = path.parent().unwrap_or(Path::new(""));
    parse(&text, base).map(Some).map_err(|e| format!("{}: {e}", path.display()))
}

/// A parsed value.
#[derive(Debug, PartialEq)]
enum Value {
    Str(String),
    Bool(bool),
    List(Vec<String>),
}

impl Value {
    fn kind(&self) -> &'static str {
        match self {
            Value::Str(_) => "a string",
            Value::Bool(_) => "true or false",
            Value::List(_) => "a list",
        }
    }
}

/// Turns the file's text into settings. Relative paths start from `base`.
pub fn parse(text: &str, base: &Path) -> Result<Config, String> {
    let mut c = Config::default();
    let mut seen: Vec<String> = Vec::new();
    for (line, key, value) in Reader::new(text).pairs()? {
        let at = |msg: String| format!("line {line}: {msg}");
        if seen.contains(&key) {
            return Err(at(format!("'{key}' is set twice")));
        }
        seen.push(key.clone());
        let wrong = |want: &str| at(format!("'{key}' must be {want}, not {}", value.kind()));
        match key.as_str() {
            "structure" => {
                let names = match value {
                    Value::List(l) => l,
                    // Also accepted in the command line's form: "OS:CPU:Memory".
                    Value::Str(s) => s.split(':').map(String::from).collect(),
                    _ => return Err(wrong("a list of line names")),
                };
                c.structure = Some(names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()).map(String::from).collect());
            }
            "logo" => match value {
                Value::Str(s) => c.logo = Some(s),
                _ => return Err(wrong("a string")),
            },
            "logo_file" => match value {
                Value::Str(s) if s.is_empty() => return Err(at("'logo_file' is empty".into())),
                Value::Str(s) => c.logo_file = Some(base.join(s)),
                _ => return Err(wrong("a file path in quotes")),
            },
            "logo_colors" => match value {
                Value::List(l) => c.logo_colors = Some(l),
                Value::Str(s) => c.logo_colors = Some(s.split(',').map(String::from).collect()),
                _ => return Err(wrong("a list of colours")),
            },
            "color" => {
                c.color = Some(match value {
                    Value::Bool(b) => Some(b),
                    Value::Str(s) => match s.to_ascii_lowercase().as_str() {
                        "auto" => None,
                        "always" => Some(true),
                        "never" => Some(false),
                        _ => return Err(at(format!("'color' must be \"auto\", \"always\" or \"never\", not \"{s}\""))),
                    },
                    _ => return Err(wrong("\"auto\", \"always\" or \"never\"")),
                })
            }
            _ => {
                return Err(at(format!("unknown setting '{key}' (known: structure, logo, logo_file, logo_colors, color)")));
            }
        }
    }
    if c.logo.is_some() && c.logo_file.is_some() {
        return Err("set either 'logo' or 'logo_file', not both".into());
    }
    Ok(c)
}

/// Walks the text once, keeping track of the line for error messages.
struct Reader<'a> {
    rest: std::iter::Peekable<std::str::Chars<'a>>,
    line: usize,
}

impl<'a> Reader<'a> {
    fn new(text: &'a str) -> Self {
        // A byte order mark, as Notepad may write, is not part of the content.
        Reader { rest: text.strip_prefix('\u{feff}').unwrap_or(text).chars().peekable(), line: 1 }
    }

    fn err<T>(&self, msg: impl Into<String>) -> Result<T, String> {
        Err(format!("line {}: {}", self.line, msg.into()))
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.rest.next();
        if c == Some('\n') {
            self.line += 1;
        }
        c
    }

    /// Skips spaces and tabs (and, if `newlines`, line ends and comments).
    fn skip(&mut self, newlines: bool) {
        while let Some(&c) = self.rest.peek() {
            match c {
                ' ' | '\t' => {}
                '\r' | '\n' if newlines => {}
                '#' if newlines => {
                    while self.rest.peek().is_some_and(|&c| c != '\n') {
                        self.bump();
                    }
                    continue;
                }
                _ => break,
            }
            self.bump();
        }
    }

    /// Requires the rest of the line to be blank or a comment.
    fn end_of_line(&mut self) -> Result<(), String> {
        self.skip(false);
        match self.rest.peek() {
            None | Some('\n') | Some('#') => Ok(()),
            Some('\r') => {
                self.bump();
                match self.rest.peek() {
                    None | Some('\n') => Ok(()),
                    _ => self.err("unexpected carriage return"),
                }
            }
            Some(&c) => self.err(format!("unexpected '{c}' after the value")),
        }
    }

    /// Every `key = value` pair, with its line number.
    fn pairs(mut self) -> Result<Vec<(usize, String, Value)>, String> {
        let mut out = Vec::new();
        loop {
            self.skip(true);
            let Some(&c) = self.rest.peek() else { return Ok(out) };
            if c == '[' {
                return self.err("sections ([name]) are not supported: settings go at the top level");
            }
            let line = self.line;
            let mut key = String::new();
            while let Some(&c) = self.rest.peek().filter(|c| c.is_ascii_alphanumeric() || **c == '_' || **c == '-') {
                key.push(c);
                self.bump();
            }
            if key.is_empty() {
                return self.err(format!("expected a setting name, found '{c}'"));
            }
            self.skip(false);
            if self.bump() != Some('=') {
                return self.err(format!("expected '=' after '{key}'"));
            }
            self.skip(false);
            let value = self.value()?;
            self.end_of_line()?;
            out.push((line, key, value));
        }
    }

    fn value(&mut self) -> Result<Value, String> {
        match self.rest.peek() {
            Some('"') | Some('\'') => self.string().map(Value::Str),
            Some('[') => self.list().map(Value::List),
            Some(c) if c.is_alphanumeric() => {
                let mut word = String::new();
                while let Some(&c) = self.rest.peek().filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.')) {
                    word.push(c);
                    self.bump();
                }
                match word.as_str() {
                    "true" => Ok(Value::Bool(true)),
                    "false" => Ok(Value::Bool(false)),
                    _ => self.err(format!("unknown value '{word}' (text goes in quotes: \"{word}\")")),
                }
            }
            None | Some('\n') | Some('\r') => self.err("missing value after '='"),
            Some(_) => self.err("a value must be a quoted string, true, false or a [list]"),
        }
    }

    /// "basic" strings understand \" \\ \n \t \u; 'literal' ones take every
    /// character as typed, which suits Windows paths.
    fn string(&mut self) -> Result<String, String> {
        let quote = self.bump().unwrap_or('"');
        let mut s = String::new();
        loop {
            match self.bump() {
                None | Some('\n') => return self.err("string not closed before the end of the line"),
                Some(c) if c == quote => return Ok(s),
                Some('\\') if quote == '"' => match self.bump() {
                    Some('"') => s.push('"'),
                    Some('\\') => s.push('\\'),
                    Some('n') => s.push('\n'),
                    Some('t') => s.push('\t'),
                    Some('u') => {
                        let hex: String = (0..4).filter_map(|_| self.bump()).collect();
                        match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                            Some(c) => s.push(c),
                            None => return self.err(format!("bad escape '\\u{hex}'")),
                        }
                    }
                    Some(c) => {
                        return self.err(format!(
                            "unknown escape '\\{c}' (write '\\\\' for a backslash, or use single quotes: 'C:\\path')"
                        ))
                    }
                    None => return self.err("string not closed"),
                },
                Some(c) => s.push(c),
            }
        }
    }

    /// A list of strings: [ "a", "b" ], line breaks, comments and a trailing
    /// comma allowed.
    fn list(&mut self) -> Result<Vec<String>, String> {
        self.bump();
        let mut items = Vec::new();
        loop {
            self.skip(true);
            match self.rest.peek() {
                Some(']') => {
                    self.bump();
                    return Ok(items);
                }
                Some('"') | Some('\'') => items.push(self.string()?),
                None => return self.err("list not closed with ']'"),
                Some(_) => return self.err("list items must be quoted strings"),
            }
            self.skip(true);
            match self.rest.peek() {
                Some(',') => {
                    self.bump();
                }
                Some(']') => {}
                None => return self.err("list not closed with ']'"),
                Some(&c) => return self.err(format!("expected ',' or ']' in the list, found '{c}'")),
            }
        }
    }
}

/// The file written by `--gen-config`: every setting present but commented
/// out, so it changes nothing until the user edits it.
pub fn template(modules: &[&str], opt_in: &[&str]) -> String {
    let quote = |l: &[&str]| l.iter().map(|m| format!("\"{m}\"")).collect::<Vec<_>>().join(", ");
    let list = quote(&modules.iter().copied().filter(|m| !opt_in.contains(m)).collect::<Vec<_>>());
    let extra = opt_in.join(", ");
    format!(
        "# Ultrafetch configuration.
# Options typed on the command line take precedence over this file.
# Remove the '#' in front of a setting to use it.

# Lines to show, in this order (names from: ultrafetch --list-modules).
# {extra} are shown only when listed here.
# structure = [{list}]

# Built-in logo: windows11, windows10, linux, macos, generic or none.
# logo = \"generic\"

# Logo file in Fastfetch's format. A relative path starts from this folder.
# Single quotes keep backslashes as typed: 'C:\\Users\\me\\logo.txt'
# logo_file = 'logos/my-logo.txt'

# Colours for $1, $2... in a logo file: #rrggbb, or a name such as red.
# logo_colors = [\"#00a2ed\", \"bright-blue\"]

# Colours in the output: \"auto\" (only in a terminal), \"always\" or \"never\".
# color = \"auto\"
"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(text: &str) -> Result<Config, String> {
        parse(text, Path::new("/cfg"))
    }

    #[test]
    fn reads_every_setting() {
        let c = p("# comment\nstructure = [\n  \"OS\", # first\n  'CPU',\n]\ncolor = \"never\"  # trailing\r\nlogo_file = 'logos\\a.txt'\nlogo_colors = [\"red\", \"#00ff00\"]\n").unwrap();
        assert_eq!(c.structure, Some(vec!["OS".to_string(), "CPU".to_string()]));
        assert_eq!(p("logo = \"none\"").unwrap().logo.as_deref(), Some("none"));
        assert_eq!(c.logo_file, Some(Path::new("/cfg").join("logos\\a.txt")));
        assert_eq!(c.logo_colors, Some(vec!["red".to_string(), "#00ff00".to_string()]));
        assert_eq!(c.color, Some(Some(false)));
    }

    #[test]
    fn accepts_command_line_forms() {
        let c = p("structure = \"OS: CPU::Memory\"\ncolor = true\nlogo_colors = \"red,blue\"").unwrap();
        assert_eq!(c.structure, Some(vec!["OS".into(), "CPU".into(), "Memory".into()]));
        assert_eq!(c.color, Some(Some(true)));
        assert_eq!(c.logo_colors, Some(vec!["red".into(), "blue".into()]));
        assert_eq!(p("color = \"auto\"").unwrap().color, Some(None));
    }

    #[test]
    fn empty_and_commented_files_change_nothing() {
        assert_eq!(p("").unwrap(), Config::default());
        assert_eq!(p("\u{feff}# only comments\n\n   \n").unwrap(), Config::default());
        assert_eq!(p(&template(&["OS", "Board", "CPU"], &["Board"])).unwrap(), Config::default());
        assert!(template(&["OS", "Board", "CPU"], &["Board"]).contains("# structure = [\"OS\", \"CPU\"]"));
    }

    #[test]
    fn absolute_logo_path_is_kept() {
        let abs = if cfg!(windows) { "C:\\logos\\a.txt" } else { "/logos/a.txt" };
        assert_eq!(p(&format!("logo_file = '{abs}'")).unwrap().logo_file, Some(PathBuf::from(abs)));
    }

    #[test]
    fn escapes() {
        assert_eq!(p(r#"logo = "a\"b\\c\u00e9""#).unwrap().logo.as_deref(), Some("a\"b\\cé"));
        assert!(p(r#"logo_file = "C:\logos""#).unwrap_err().contains("single quotes"));
    }

    #[test]
    fn errors_name_the_line() {
        let cases = [
            ("logo = \"a\"\nlogo = \"b\"", "line 2: 'logo' is set twice"),
            ("\n\nfoo = true", "line 3: unknown setting 'foo'"),
            ("logo = linux", "line 1: unknown value 'linux' (text goes in quotes: \"linux\")"),
            ("foo = 1", "unknown value '1'"),
            ("logo = \"linux", "line 1: string not closed"),
            ("structure = [\"OS\"\n", "list not closed"),
            ("[display]", "sections"),
            ("logo \"x\"", "expected '='"),
            ("logo = \"x\" y", "unexpected 'y'"),
            ("color = \"sometimes\"", "\"auto\", \"always\" or \"never\""),
            ("logo = true", "'logo' must be a string, not true or false"),
            ("structure = [OS]", "quoted strings"),
            ("logo =", "missing value"),
            ("logo_file = ''", "'logo_file' is empty"),
            ("logo = \"none\"\nlogo_file = 'a.txt'", "either 'logo' or 'logo_file'"),
        ];
        for (text, want) in cases {
            let e = p(text).unwrap_err();
            assert!(e.contains(want), "{text:?} gave {e:?}, wanted {want:?}");
        }
    }

    #[test]
    fn missing_file() {
        let path = std::env::temp_dir().join("ultrafetch-no-such-config.toml");
        assert_eq!(load(&path, false), Ok(None));
        assert!(load(&path, true).unwrap_err().contains("cannot read config file"));
    }
}
