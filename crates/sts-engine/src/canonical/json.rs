//! Java: (none; mirrors `selfsts.canon.Json` in java/canon) — the canonical JSON value, its byte
//! writer and a strict parser (docs/contracts/canonical_state.md §2).
//!
//! The writer is the one both engines share: sorted ASCII keys, no whitespace, integers in
//! decimal, strings with the fixed escapes of §2 rule 5, and no JSON floating-point numbers
//! (floats are `"0x%08x"` strings, [`Value::f32`]). It is deliberately not `serde_json`: that
//! crate writes non-ASCII as raw UTF-8, leaves `0x7f` unescaped and keeps insertion order under
//! `preserve_order`.
//!
//! The parser accepts any valid JSON whose numbers are integers (the canonical format never has
//! floating-point numbers); it exists so the lockstep driver can re-serialise the oracle's state
//! with this writer and check the oracle's hash (§2, last paragraph).

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fmt;

use crate::num::canon_f32_bits;

/// A JSON value of the canonical format. Objects are ordered maps, so writing sorts keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Str(String),
    Arr(Vec<Value>),
    Obj(BTreeMap<String, Value>),
}

impl Value {
    /// A Java `float` as the canonical string `"0x%08x"` of `Float.floatToIntBits`.
    pub fn f32(v: f32) -> Value {
        Value::Str(hex(u64::from(canon_f32_bits(v)), 8))
    }

    /// A Java `double` as `"0x%016x"` of `Double.doubleToLongBits` (canonical NaN).
    pub fn f64(v: f64) -> Value {
        let bits = if v.is_nan() {
            0x7ff8_0000_0000_0000u64
        } else {
            v.to_bits()
        };
        Value::Str(hex(bits, 16))
    }

    pub fn str(s: &str) -> Value {
        Value::Str(s.to_string())
    }

    pub fn int(v: impl Into<i64>) -> Value {
        Value::Int(v.into())
    }

    /// `null` for `None`, else the mapped value.
    pub fn opt<T>(v: Option<T>, f: impl FnOnce(T) -> Value) -> Value {
        match v {
            Some(x) => f(x),
            None => Value::Null,
        }
    }

    /// An object from key/value pairs. Duplicate keys are a programming error.
    pub fn obj<K: Into<String>>(pairs: impl IntoIterator<Item = (K, Value)>) -> Value {
        let mut m = BTreeMap::new();
        for (k, v) in pairs {
            match m.entry(k.into()) {
                Entry::Vacant(e) => {
                    e.insert(v);
                }
                Entry::Occupied(e) => panic!("duplicate key {:?} in canonical object", e.key()),
            }
        }
        Value::Obj(m)
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Obj(m) => m.get(key),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Int(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Arr(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Value::Obj(m) => Some(m),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    /// The canonical bytes of this value (§2), as a `String` (always ASCII).
    pub fn to_canonical(&self) -> String {
        // A state is some tens to hundreds of kilobytes: start past the first few doublings.
        let mut s = String::with_capacity(if matches!(self, Value::Obj(_)) {
            1 << 14
        } else {
            0
        });
        write(self, &mut s);
        s
    }
}

impl From<bool> for Value {
    fn from(v: bool) -> Value {
        Value::Bool(v)
    }
}
impl From<i32> for Value {
    fn from(v: i32) -> Value {
        Value::Int(v as i64)
    }
}
impl From<i64> for Value {
    fn from(v: i64) -> Value {
        Value::Int(v)
    }
}
impl From<&str> for Value {
    fn from(v: &str) -> Value {
        Value::Str(v.to_string())
    }
}
impl From<String> for Value {
    fn from(v: String) -> Value {
        Value::Str(v)
    }
}
impl From<Vec<Value>> for Value {
    fn from(v: Vec<Value>) -> Value {
        Value::Arr(v)
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_canonical())
    }
}

/// Appends the canonical bytes of `v` to `out` (canonical_state.md §2).
pub fn write(v: &Value, out: &mut String) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Int(i) => write_int(*i, out),
        Value::Str(s) => write_string(s, out),
        Value::Arr(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(x, out);
            }
            out.push(']');
        }
        Value::Obj(m) => {
            out.push('{');
            // BTreeMap<String, _> iterates in byte order of the keys (String's Ord), which is
            // what §2 rule 1 asks for.
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_string(k, out);
                out.push(':');
                write(x, out);
            }
            out.push('}');
        }
    }
}

/// §2 rule 5: `"` `\` LF CR TAB get short escapes; every other UTF-16 code unit below 0x20 or at
/// or above 0x7f is `\u` plus four lowercase hex digits; `/` is not escaped.
fn write_string(s: &str, out: &mut String) {
    use std::fmt::Write;
    out.push('"');
    // Nearly every string is plain: printable ASCII with no quote and no backslash.
    if s.bytes()
        .all(|b| matches!(b, 0x20..=0x7e) && b != b'"' && b != b'\\')
    {
        out.push_str(s);
        out.push('"');
        return;
    }
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || (c as u32) >= 0x7f => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    let _ = write!(out, "\\u{:04x}", unit);
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// A parse failure with the byte offset it was detected at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub offset: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "JSON parse error at byte {}: {}",
            self.offset, self.message
        )
    }
}

impl std::error::Error for ParseError {}

/// Parses one JSON value (surrounding whitespace allowed). Numbers must be integers that fit
/// in an `i64`; a fraction or exponent is an error (the canonical format has none). Duplicate
/// object keys are an error.
pub fn parse(s: &str) -> Result<Value, ParseError> {
    let mut p = Parser {
        s,
        b: s.as_bytes(),
        i: 0,
    };
    p.ws();
    let v = p.value(0)?;
    p.ws();
    if p.i != p.b.len() {
        return Err(p.err("trailing characters"));
    }
    Ok(v)
}

struct Parser<'a> {
    s: &'a str,
    b: &'a [u8],
    i: usize,
}

const MAX_DEPTH: usize = 256;

impl Parser<'_> {
    fn err(&self, m: &str) -> ParseError {
        ParseError {
            offset: self.i,
            message: m.to_string(),
        }
    }

    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn eat(&mut self, lit: &str) -> Result<(), ParseError> {
        if self.b[self.i..].starts_with(lit.as_bytes()) {
            self.i += lit.len();
            Ok(())
        } else {
            Err(self.err(&format!("expected {lit}")))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Value, ParseError> {
        if depth > MAX_DEPTH {
            return Err(self.err("nesting too deep"));
        }
        match self.peek() {
            None => Err(self.err("unexpected end")),
            Some(b'n') => self.eat("null").map(|_| Value::Null),
            Some(b't') => self.eat("true").map(|_| Value::Bool(true)),
            Some(b'f') => self.eat("false").map(|_| Value::Bool(false)),
            Some(b'"') => self.string().map(Value::Str),
            Some(b'[') => {
                self.i += 1;
                let mut a = Vec::new();
                self.ws();
                if self.peek() == Some(b']') {
                    self.i += 1;
                    return Ok(Value::Arr(a));
                }
                loop {
                    self.ws();
                    a.push(self.value(depth + 1)?);
                    self.ws();
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(Value::Arr(a));
                        }
                        _ => return Err(self.err("expected , or ]")),
                    }
                }
            }
            Some(b'{') => {
                self.i += 1;
                let mut m = BTreeMap::new();
                self.ws();
                if self.peek() == Some(b'}') {
                    self.i += 1;
                    return Ok(Value::Obj(m));
                }
                loop {
                    self.ws();
                    if self.peek() != Some(b'"') {
                        return Err(self.err("expected a key"));
                    }
                    let k = self.string()?;
                    self.ws();
                    if self.peek() != Some(b':') {
                        return Err(self.err("expected :"));
                    }
                    self.i += 1;
                    self.ws();
                    let v = self.value(depth + 1)?;
                    if m.insert(k.clone(), v).is_some() {
                        return Err(self.err(&format!("duplicate key {k:?}")));
                    }
                    self.ws();
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(Value::Obj(m));
                        }
                        _ => return Err(self.err("expected , or }")),
                    }
                }
            }
            Some(c) if c == b'-' || c.is_ascii_digit() => self.number(),
            Some(_) => Err(self.err("unexpected character")),
        }
    }

    fn number(&mut self) -> Result<Value, ParseError> {
        let start = self.i;
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        match self.peek() {
            Some(b'0') => self.i += 1,
            Some(c) if c.is_ascii_digit() => {
                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    self.i += 1;
                }
            }
            _ => return Err(self.err("bad number")),
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            return Err(self.err("non-integer number (the canonical format has none)"));
        }
        let text = std::str::from_utf8(&self.b[start..self.i]).map_err(|_| self.err("utf8"))?;
        text.parse::<i64>()
            .map(Value::Int)
            .map_err(|_| self.err("integer out of i64 range"))
    }

    fn hex4(&mut self) -> Result<u16, ParseError> {
        if self.i + 4 > self.b.len() {
            return Err(self.err("short \\u escape"));
        }
        let h = std::str::from_utf8(&self.b[self.i..self.i + 4]).map_err(|_| self.err("utf8"))?;
        let v = u16::from_str_radix(h, 16).map_err(|_| self.err("bad \\u escape"))?;
        self.i += 4;
        Ok(v)
    }

    fn string(&mut self) -> Result<String, ParseError> {
        // At the opening quote.
        self.i += 1;
        let mut out = String::new();
        loop {
            let Some(c) = self.peek() else {
                return Err(self.err("unterminated string"));
            };
            match c {
                b'"' => {
                    self.i += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.i += 1;
                    let Some(e) = self.peek() else {
                        return Err(self.err("unterminated escape"));
                    };
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hi = self.hex4()?;
                            let cp = if (0xd800..0xdc00).contains(&hi) {
                                if !self.b[self.i..].starts_with(b"\\u") {
                                    return Err(self.err("lone high surrogate"));
                                }
                                self.i += 2;
                                let lo = self.hex4()?;
                                if !(0xdc00..0xe000).contains(&lo) {
                                    return Err(self.err("bad low surrogate"));
                                }
                                0x10000 + (((hi as u32) - 0xd800) << 10) + ((lo as u32) - 0xdc00)
                            } else if (0xdc00..0xe000).contains(&hi) {
                                return Err(self.err("lone low surrogate"));
                            } else {
                                hi as u32
                            };
                            out.push(char::from_u32(cp).ok_or_else(|| self.err("bad code point"))?);
                        }
                        _ => return Err(self.err("bad escape")),
                    }
                }
                c if c < 0x20 => return Err(self.err("raw control character in string")),
                _ => {
                    // Copy one UTF-8 scalar (the input is a &str, so `i` is a char boundary
                    // here: every byte consumed so far ended a scalar).
                    let ch = self
                        .s
                        .get(self.i..)
                        .and_then(|r| r.chars().next())
                        .ok_or_else(|| self.err("utf8"))?;
                    out.push(ch);
                    self.i += ch.len_utf8();
                }
            }
        }
    }
}

/// FNV-1a-64 (offset basis 0xcbf29ce484222325, prime 0x100000001b3), the state hash of
/// canonical_state.md §3 and the `canonical_fields` digest of protocol.md §4.2.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// A hash as the protocol writes it: `"0x%016x"`.
pub fn hash_hex(h: u64) -> String {
    hex(h, 16)
}

/// `"0x"` and the low `digits` hex digits of `v`, lowercase: `format!("0x{v:0digits$x}")` for a
/// `v` that fits them.
fn hex(v: u64, digits: usize) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(2 + digits);
    s.push_str("0x");
    for k in (0..digits).rev() {
        s.push(char::from(HEX[((v >> (4 * k)) & 0xf) as usize]));
    }
    s
}

/// The decimal digits of `i`, as `{i}` formats them.
fn write_int(i: i64, out: &mut String) {
    let mut buf = [0u8; 20];
    let mut n = buf.len();
    let mut m = i.unsigned_abs();
    loop {
        n -= 1;
        buf[n] = b'0' + (m % 10) as u8;
        m /= 10;
        if m == 0 {
            break;
        }
    }
    if i < 0 {
        out.push('-');
    }
    for &b in &buf[n..] {
        out.push(char::from(b));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv_vectors() {
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn escapes() {
        let v = Value::Str("a\"b\\c\nd\re\tf\u{1}g\u{7f}h/é😀".into());
        assert_eq!(
            v.to_canonical(),
            "\"a\\\"b\\\\c\\nd\\re\\tf\\u0001g\\u007fh/\\u00e9\\ud83d\\ude00\""
        );
        assert_eq!(parse(&v.to_canonical()).unwrap(), v);
    }

    #[test]
    fn sorted_keys_and_ints() {
        let v = parse(r#" { "b" : [1, -2, 0], "a": {"z": null, "A": true} } "#).unwrap();
        assert_eq!(
            v.to_canonical(),
            r#"{"a":{"A":true,"z":null},"b":[1,-2,0]}"#
        );
        assert!(parse("1.0").is_err());
        assert!(parse("1e3").is_err());
        assert!(parse(r#"{"a":1,"a":2}"#).is_err());
        assert_eq!(parse("-9223372036854775808").unwrap(), Value::Int(i64::MIN));
    }

    #[test]
    fn floats_are_canonical_bit_strings() {
        assert_eq!(Value::f32(0.1).to_canonical(), "\"0x3dcccccd\"");
        assert_eq!(Value::f32(-0.0).to_canonical(), "\"0x80000000\"");
        assert_eq!(
            Value::f32(f32::from_bits(0xffc0_0000)).to_canonical(),
            "\"0x7fc00000\""
        );
    }
}
