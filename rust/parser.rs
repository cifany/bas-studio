use crate::ast::{Chain, Def, DefKind, Script, Segment};
use crate::error::{Error, Result};
use crate::lexer::{Lexer, Tok, Token};
use crate::value::{Attrs, Value};

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    defs: Vec<Def>,
    chains: Vec<Chain>,
}

impl Parser {
    pub fn parse(source: &str) -> Result<Script> {
        let mut lexer = Lexer::new(source);
        let mut tokens = Vec::new();
        loop {
            let t = lexer.next_token()?;
            let eof = matches!(t.kind, Tok::Eof);
            tokens.push(t);
            if eof {
                break;
            }
        }
        let mut p = Self {
            tokens,
            pos: 0,
            defs: Vec::new(),
            chains: Vec::new(),
        };
        p.parse_program()?;
        Ok(Script {
            defs: p.defs,
            chains: p.chains,
            source_bytes: source.len(),
        })
    }

    fn parse_program(&mut self) -> Result<()> {
        while !matches!(self.peek().kind, Tok::Eof) {
            if self.eat(&Tok::Semi) {
                continue;
            }
            let t = self.peek().clone();
            match &t.kind {
                Tok::Ident(s) if s == "def" => {
                    self.bump();
                    self.parse_def()?;
                }
                Tok::Ident(s) if s == "set" => {
                    self.bump();
                    self.parse_set(false)?;
                }
                Tok::Ident(s) if s == "then" => {
                    self.bump();
                    self.expect_ident_value("set")?;
                    self.parse_set(true)?;
                }
                Tok::Ident(s) if s == "let" || s == "apply" || s == "clone" => {
                    return Err(Error::new(
                        format!("`{s}` is part of the full BAS language but not supported by this engine yet"),
                        t.pos,
                    ));
                }
                _ => {
                    return Err(Error::new(
                        format!("expected `def` or `set`, found {}", t.kind.describe()),
                        t.pos,
                    ));
                }
            }
        }
        Ok(())
    }

    fn parse_def(&mut self) -> Result<()> {
        let kind_tok = self.bump();
        let kind_name = match &kind_tok.kind {
            Tok::Ident(s) => s.clone(),
            _ => {
                return Err(Error::new(
                    format!(
                        "expected object type after `def`, found {}",
                        kind_tok.kind.describe()
                    ),
                    kind_tok.pos,
                ));
            }
        };
        let Some(kind) = DefKind::parse(&kind_name) else {
            return Err(Error::new(
                format!("unknown def type `{kind_name}` (supported: text, path, button)"),
                kind_tok.pos,
            ));
        };
        let name = self.expect_ident("object name")?;
        if self.defs.iter().any(|d| d.name == name) {
            return Err(Error::new(
                format!("duplicate object `{name}`"),
                kind_tok.pos,
            ));
        }
        self.expect(Tok::LBrace, "`{` after object name")?;
        let attrs = self.parse_attrs()?;
        self.expect(Tok::RBrace, "`}` after object attributes")?;
        self.defs.push(Def { name, kind, attrs });
        Ok(())
    }

    fn parse_set(&mut self, then: bool) -> Result<()> {
        let target = self.expect_ident("set target")?;
        self.expect(Tok::LBrace, "`{` after set target")?;
        let attrs = self.parse_attrs()?;
        self.expect(Tok::RBrace, "`}` after set attributes")?;

        let dur_tok = self.bump();
        let duration_ms = match dur_tok.kind {
            Tok::Time(ms) => ms,
            Tok::Number(v) => v,
            _ => {
                return Err(Error::new(
                    format!(
                        "expected duration after set body (for example `4000ms`), found {}",
                        dur_tok.kind.describe()
                    ),
                    dur_tok.pos,
                ));
            }
        };
        if !duration_ms.is_finite() || duration_ms < 0.0 {
            return Err(Error::new(
                "duration must be a finite non-negative number",
                dur_tok.pos,
            ));
        }
        // Optional separators.
        while self.eat(&Tok::Semi) || self.eat(&Tok::Comma) {}

        if then {
            let Some(chain) = self.chains.iter_mut().rev().find(|c| c.target == target) else {
                return Err(Error::new(
                    format!("`then set {target}` has no preceding `set {target}`"),
                    dur_tok.pos,
                ));
            };
            chain.segments.push(Segment { attrs, duration_ms });
        } else {
            self.chains.push(Chain {
                target,
                segments: vec![Segment { attrs, duration_ms }],
            });
        }
        Ok(())
    }

    fn parse_attrs(&mut self) -> Result<Attrs> {
        let mut attrs = Attrs::new();
        loop {
            if matches!(self.peek().kind, Tok::RBrace | Tok::Eof) {
                return Ok(attrs);
            }
            if self.eat(&Tok::Comma) || self.eat(&Tok::Semi) {
                continue;
            }
            let key_tok = self.bump();
            let key = match &key_tok.kind {
                Tok::Ident(s) => s.clone(),
                Tok::Str(s) => s.clone(),
                _ => {
                    return Err(Error::new(
                        format!("expected attribute name, found {}", key_tok.kind.describe()),
                        key_tok.pos,
                    ));
                }
            };
            self.expect(Tok::Eq, "`=` after attribute name")?;
            let value = self.parse_value()?;
            attrs.insert(key, value);
            // Whitespace is enough between attributes; commas are optional.
            while self.eat(&Tok::Comma) || self.eat(&Tok::Semi) {}
        }
    }

    fn parse_value(&mut self) -> Result<Value> {
        let t = self.bump();
        match t.kind {
            Tok::Number(v) => Ok(Value::Number(v)),
            Tok::Percent(v) => Ok(Value::Percent(v)),
            Tok::Time(v) => Ok(Value::Time(v)),
            Tok::Hex(v) => Ok(Value::Hex(v)),
            Tok::Str(v) => Ok(Value::Str(v)),
            Tok::Ident(v) => match v.as_str() {
                "true" => Ok(Value::Bool(true)),
                "false" => Ok(Value::Bool(false)),
                _ => Ok(Value::Ident(v)),
            },
            Tok::LBracket => {
                let mut values = Vec::new();
                loop {
                    if self.eat(&Tok::RBracket) {
                        break;
                    }
                    if self.eat(&Tok::Comma) {
                        continue;
                    }
                    if matches!(self.peek().kind, Tok::Eof) {
                        return Err(Error::new("unterminated array", t.pos));
                    }
                    values.push(self.parse_value()?);
                }
                Ok(Value::Array(values))
            }
            Tok::LBrace => {
                let mut values = Vec::new();
                loop {
                    if self.eat(&Tok::RBrace) {
                        break;
                    }
                    if self.eat(&Tok::Comma) {
                        continue;
                    }
                    let key_tok = self.bump();
                    let key = match &key_tok.kind {
                        Tok::Ident(s) | Tok::Str(s) => s.clone(),
                        _ => {
                            return Err(Error::new(
                                format!("expected object key, found {}", key_tok.kind.describe()),
                                key_tok.pos,
                            ));
                        }
                    };
                    self.expect(Tok::Eq, "`=` in object value")?;
                    values.push((key, self.parse_value()?));
                    while self.eat(&Tok::Comma) || self.eat(&Tok::Semi) {}
                }
                Ok(Value::Object(values))
            }
            Tok::LParen => Err(Error::new(
                "parenthesized/variable values are not supported by this engine yet",
                t.pos,
            )),
            _ => Err(Error::new(
                format!("expected a value, found {}", t.kind.describe()),
                t.pos,
            )),
        }
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn bump(&mut self) -> Token {
        let t = self.tokens[self.pos.min(self.tokens.len() - 1)].clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        t
    }

    fn eat(&mut self, kind: &Tok) -> bool {
        if std::mem::discriminant(&self.peek().kind) == std::mem::discriminant(kind) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: Tok, what: &str) -> Result<()> {
        let t = self.bump();
        if std::mem::discriminant(&t.kind) == std::mem::discriminant(&kind) {
            Ok(())
        } else {
            Err(Error::new(
                format!("expected {what}, found {}", t.kind.describe()),
                t.pos,
            ))
        }
    }

    fn expect_ident(&mut self, what: &str) -> Result<String> {
        let t = self.bump();
        match t.kind {
            Tok::Ident(s) => Ok(s),
            other => Err(Error::new(
                format!("expected {what}, found {}", other.describe()),
                t.pos,
            )),
        }
    }

    fn expect_ident_value(&mut self, expected: &str) -> Result<()> {
        let t = self.bump();
        match &t.kind {
            Tok::Ident(s) if s == expected => Ok(()),
            other => Err(Error::new(
                format!("expected `{expected}`, found {}", other.describe()),
                t.pos,
            )),
        }
    }
}
