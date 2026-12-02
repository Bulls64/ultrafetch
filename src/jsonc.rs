//! A small, lenient JSON reader for the settings files of other programs
//! (Windows Terminal, VS Code). Those files allow comments and trailing
//! commas, which strict JSON does not, so this reader accepts both. It only
//! reads; Ultrafetch never writes these files.

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Value>),
    /// Members in file order; a repeated key keeps its last value on lookup.
    Obj(Vec<(String, Value)>),
}

impl Value {
    /// The member `key` of an object.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Obj(m) => m.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> Option<&[Value]> {
        match self {
            Value::Arr(a) => Some(a),
            _ => None,
        }
    }
}

/// Parses a whole document; `None` if it is not valid (lenient) JSON.
pub fn parse(text: &str) -> Option<Value> {
    let mut p = Parser { b: text.strip_prefix('\u{feff}').unwrap_or(text).as_bytes(), i: 0, depth: 0 };
    let v = p.value()?;
    p.skip();
    (p.i == p.b.len()).then_some(v)
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
    depth: u32,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    /// Skips white space and // or /* */ comments.
    fn skip(&mut self) {
        loop {
            while self.peek().is_some_and(|c| c.is_ascii_whitespace()) {
                self.i += 1;
            }
            match (self.peek(), self.b.get(self.i + 1)) {
                (Some(b'/'), Some(b'/')) => {
                    while self.peek().is_some_and(|c| c != b'\n') {
                        self.i += 1;
                    }
                }
                (Some(b'/'), Some(b'*')) => {
                    self.i += 2;
                    while self.i < self.b.len() && !self.b[self.i..].starts_with(b"*/") {
                        self.i += 1;
                    }
                    self.i = (self.i + 2).min(self.b.len());
                }
                _ => return,
            }
        }
    }

    fn value(&mut self) -> Option<Value> {
        self.skip();
        // Settings files are shallow; this only guards against a hostile file.
        if self.depth > 64 {
            return None;
        }
        match self.peek()? {
            b'{' => {
                self.depth += 1;
                self.i += 1;
                let mut members = Vec::new();
                loop {
                    self.skip();
                    if self.peek()? == b'}' {
                        self.i += 1;
                        break;
                    }
                    let key = self.string()?;
                    self.skip();
                    (self.peek()? == b':').then_some(())?;
                    self.i += 1;
                    members.push((key, self.value()?));
                    self.skip();
                    match self.peek()? {
                        b',' => self.i += 1,
                        b'}' => {}
                        _ => return None,
                    }
                }
                self.depth -= 1;
                Some(Value::Obj(members))
            }
            b'[' => {
                self.depth += 1;
                self.i += 1;
                let mut items = Vec::new();
                loop {
                    self.skip();
                    if self.peek()? == b']' {
                        self.i += 1;
                        break;
                    }
                    items.push(self.value()?);
                    self.skip();
                    match self.peek()? {
                        b',' => self.i += 1,
                        b']' => {}
                        _ => return None,
                    }
                }
                self.depth -= 1;
                Some(Value::Arr(items))
            }
            b'"' => self.string().map(Value::Str),
            b't' => self.word(b"true", Value::Bool(true)),
            b'f' => self.word(b"false", Value::Bool(false)),
            b'n' => self.word(b"null", Value::Null),
            _ => {
                let start = self.i;
                while self.peek().is_some_and(|c| c.is_ascii_digit() || b"+-.eE".contains(&c)) {
                    self.i += 1;
                }
                std::str::from_utf8(&self.b[start..self.i]).ok()?.parse().ok().map(Value::Num)
            }
        }
    }

    fn word(&mut self, w: &[u8], v: Value) -> Option<Value> {
        self.b[self.i..].starts_with(w).then(|| {
            self.i += w.len();
            v
        })
    }

    fn string(&mut self) -> Option<String> {
        (self.peek()? == b'"').then_some(())?;
        self.i += 1;
        let mut out = Vec::new();
        loop {
            match self.peek()? {
                b'"' => {
                    self.i += 1;
                    return String::from_utf8(out).ok();
                }
                b'\\' => {
                    self.i += 1;
                    let c = self.peek()?;
                    self.i += 1;
                    let ch = match c {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let mut code = self.hex4()?;
                            // A surrogate pair encodes one character beyond U+FFFF.
                            if (0xD800..0xDC00).contains(&code) && self.b[self.i..].starts_with(b"\\u") {
                                self.i += 2;
                                let low = self.hex4()?;
                                code = 0x10000 + ((code - 0xD800) << 10) + (low.checked_sub(0xDC00)? & 0x3FF);
                            }
                            char::from_u32(code).unwrap_or('\u{fffd}')
                        }
                        _ => return None,
                    };
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                }
                c => {
                    out.push(c);
                    self.i += 1;
                }
            }
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let s = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?;
        self.i += 4;
        u32::from_str_radix(s, 16).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_settings_with_comments_and_trailing_commas() {
        let v = parse(
            "\u{feff}// header\n{\n  \"a\": 1.5, /* note */\n  \"b\": [\"x\", true, null,],\n  \"c\": { \"d\": \"\\u00e9\\n\" },\n  \"a\": 2,\n}\n",
        )
        .unwrap();
        assert_eq!(v.get("a").and_then(Value::as_num), Some(2.0));
        assert_eq!(v.get("b").and_then(Value::as_arr).map(<[Value]>::len), Some(3));
        assert_eq!(v.get("c").and_then(|c| c.get("d")).and_then(Value::as_str), Some("é\n"));
    }

    #[test]
    fn surrogate_pairs_and_slashes_in_strings() {
        let v = parse(r#"{"e": "😀", "url": "http://x/y"}"#).unwrap();
        assert_eq!(v.get("e").and_then(Value::as_str), Some("😀"));
        assert_eq!(v.get("url").and_then(Value::as_str), Some("http://x/y"));
    }

    #[test]
    fn rejects_broken_documents() {
        for bad in ["{", "{\"a\" 1}", "[1 2]", "{\"a\": tru}", "\"open", "{} extra", ""] {
            assert_eq!(parse(bad), None, "{bad:?}");
        }
        let deep = "[".repeat(100) + &"]".repeat(100);
        assert_eq!(parse(&deep), None);
    }
}
