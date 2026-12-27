//! Protocol v1 deliberately accepts a small JSON subset. Never deserialize an arbitrary log.
use crate::error::{Result, err};
use std::collections::BTreeMap;
#[derive(Debug, PartialEq, Clone)]
pub enum J {
    Obj(BTreeMap<String, J>),
    Array(Vec<J>),
    Text(String),
    Num(u64),
    Bool(bool),
    Null,
}
impl J {
    pub fn field(&self, k: &str) -> Result<&Self> {
        if let Self::Obj(o) = self {
            o.get(k).ok_or("Missing protocol field".into())
        } else {
            err("Expected object")
        }
    }
    pub fn text(&self) -> Result<&str> {
        if let Self::Text(s) = self {
            Ok(s)
        } else {
            err("Expected string")
        }
    }
    pub fn num(&self) -> Result<u64> {
        if let Self::Num(n) = self {
            Ok(*n)
        } else {
            err("Expected unsigned integer")
        }
    }
    pub fn array(&self) -> Result<&[Self]> {
        if let Self::Array(v) = self {
            Ok(v)
        } else {
            err("Expected array")
        }
    }
    pub fn keys(&self, names: &[&str]) -> Result<()> {
        if let Self::Obj(o) = self
            && o.len() == names.len()
            && names.iter().all(|k| o.contains_key(*k))
        {
            Ok(())
        } else {
            err("Unexpected object schema")
        }
    }
}
struct Parser<'a>(&'a [u8]);
impl Parser<'_> {
    fn ws(&mut self) {
        while self
            .0
            .first()
            .is_some_and(|b| matches!(b, b' ' | b'\t' | b'\r'))
        {
            self.0 = &self.0[1..]
        }
    }
    fn eat(&mut self, t: &[u8]) -> bool {
        self.ws();
        if let Some(r) = self.0.strip_prefix(t) {
            self.0 = r;
            true
        } else {
            false
        }
    }
    fn string(&mut self) -> Result<String> {
        if !self.eat(b"\"") {
            return err("Expected string");
        }
        let n = self
            .0
            .iter()
            .position(|&b| b == b'"')
            .ok_or("Unterminated string")?;
        let s = &self.0[..n];
        if n > 128 || !s.iter().all(|b| (32..127).contains(b) && *b != b'\\') {
            return err("Invalid v1 ASCII string");
        }
        self.0 = &self.0[n + 1..];
        Ok(std::str::from_utf8(s)?.into())
    }
    fn value(&mut self, d: u8) -> Result<J> {
        if d > 4 {
            return err("Excess nesting");
        }
        if self.eat(b"{") {
            let mut o = BTreeMap::new();
            if !self.eat(b"}") {
                loop {
                    let k = self.string()?;
                    if !self.eat(b":") || o.len() >= 24 {
                        return err("Invalid object");
                    }
                    if o.insert(k, self.value(d + 1)?).is_some() {
                        return err("Duplicate key");
                    }
                    if self.eat(b"}") {
                        break;
                    }
                    if !self.eat(b",") {
                        return err("Expected comma");
                    }
                }
            }
            return Ok(J::Obj(o));
        }
        if self.eat(b"[") {
            let mut v = vec![];
            if !self.eat(b"]") {
                loop {
                    if v.len() >= 16 {
                        return err("Excess array length");
                    }
                    v.push(self.value(d + 1)?);
                    if self.eat(b"]") {
                        break;
                    }
                    if !self.eat(b",") {
                        return err("Expected comma");
                    }
                }
            }
            return Ok(J::Array(v));
        }
        if self.0.starts_with(b"\"") {
            return Ok(J::Text(self.string()?));
        }
        for (token, v) in [
            ("true", J::Bool(true)),
            ("false", J::Bool(false)),
            ("null", J::Null),
        ] {
            if self.eat(token.as_bytes()) {
                return Ok(v);
            }
        }
        let n = self.0.iter().take_while(|b| b.is_ascii_digit()).count();
        if n == 0 || n > 1 && self.0[0] == b'0' {
            return err("Invalid integer");
        }
        let v = std::str::from_utf8(&self.0[..n])?.parse()?;
        self.0 = &self.0[n..];
        Ok(J::Num(v))
    }
}
pub fn parse(b: &[u8]) -> Result<J> {
    if b.len() > 1024 {
        return err("Oversized protocol frame");
    }
    let mut p = Parser(b);
    let v = p.value(0)?;
    p.ws();
    if !p.0.is_empty() {
        return err("Trailing data");
    }
    Ok(v)
}
