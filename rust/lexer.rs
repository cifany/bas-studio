use crate::error::{Error, Pos, Result};

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    Str(String),
    Number(f64),
    Percent(f64),
    Time(f64),
    Hex(u32),
    LBrace,
    RBrace,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Eq,
    Comma,
    Semi,
    Eof,
}

impl Tok {
    pub fn describe(&self) -> String {
        match self {
            Tok::Ident(s) => format!("identifier `{s}`"),
            Tok::Str(_) => "string".into(),
            Tok::Number(v) => format!("number `{v}`"),
            Tok::Percent(v) => format!("percentage `{v}%`"),
            Tok::Time(v) => format!("time `{v}ms`"),
            Tok::Hex(v) => format!("hex `0x{v:x}`"),
            Tok::LBrace => "`{`".into(),
            Tok::RBrace => "`}`".into(),
            Tok::LParen => "`(`".into(),
            Tok::RParen => "`)`".into(),
            Tok::LBracket => "`[`".into(),
            Tok::RBracket => "`]`".into(),
            Tok::Eq => "`=`".into(),
            Tok::Comma => "`,`".into(),
            Tok::Semi => "`;`".into(),
            Tok::Eof => "end of file".into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: Tok,
    pub pos: Pos,
}

pub struct Lexer<'a> {
    src: &'a str,
    i: usize,
    line: u32,
    col: u32,
}

impl<'a> Lexer<'a> {
    pub fn new(src: &'a str) -> Self {
        Self {
            src,
            i: 0,
            line: 1,
            col: 1,
        }
    }

    fn pos(&self) -> Pos {
        Pos {
            line: self.line,
            col: self.col,
            offset: self.i,
        }
    }

    fn peek(&self) -> Option<char> {
        self.src[self.i..].chars().next()
    }

    fn peek2(&self) -> Option<char> {
        let mut it = self.src[self.i..].chars();
        it.next()?;
        it.next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.i += c.len_utf8();
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    fn skip_ws(&mut self) -> Result<()> {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() || c == '\u{feff}' => {
                    self.bump();
                }
                Some('#') => {
                    while let Some(c) = self.peek() {
                        self.bump();
                        if c == '\n' {
                            break;
                        }
                    }
                }
                Some('/') if self.peek2() == Some('/') => {
                    while let Some(c) = self.peek() {
                        self.bump();
                        if c == '\n' {
                            break;
                        }
                    }
                }
                Some('/') if self.peek2() == Some('*') => {
                    let start = self.pos();
                    self.bump();
                    self.bump();
                    let mut closed = false;
                    while let Some(c) = self.bump() {
                        if c == '*' && self.peek() == Some('/') {
                            self.bump();
                            closed = true;
                            break;
                        }
                    }
                    if !closed {
                        return Err(Error::new("unterminated block comment", start));
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    pub fn next_token(&mut self) -> Result<Token> {
        self.skip_ws()?;
        let pos = self.pos();
        let Some(c) = self.peek() else {
            return Ok(Token {
                kind: Tok::Eof,
                pos,
            });
        };

        let single = match c {
            '{' => Some(Tok::LBrace),
            '}' => Some(Tok::RBrace),
            '(' => Some(Tok::LParen),
            ')' => Some(Tok::RParen),
            '[' => Some(Tok::LBracket),
            ']' => Some(Tok::RBracket),
            '=' => Some(Tok::Eq),
            ',' => Some(Tok::Comma),
            ';' => Some(Tok::Semi),
            _ => None,
        };
        if let Some(kind) = single {
            self.bump();
            return Ok(Token { kind, pos });
        }

        if c == '"' || c == '\'' {
            return self.string(pos, c);
        }

        if c.is_ascii_digit()
            || (c == '.' && self.peek2().is_some_and(|x| x.is_ascii_digit()))
            || ((c == '-' || c == '+')
                && self.peek2().is_some_and(|x| x.is_ascii_digit() || x == '.'))
        {
            return self.number(pos);
        }

        if is_ident_start(c) {
            let mut s = String::new();
            while let Some(ch) = self.peek() {
                if is_ident_continue(ch) {
                    s.push(ch);
                    self.bump();
                } else {
                    break;
                }
            }
            return Ok(Token {
                kind: Tok::Ident(s),
                pos,
            });
        }

        Err(Error::new(format!("unexpected character `{c}`"), pos))
    }

    fn string(&mut self, start: Pos, quote: char) -> Result<Token> {
        self.bump();
        let mut out = String::new();
        loop {
            let p = self.pos();
            let Some(c) = self.bump() else {
                return Err(Error::new("unterminated string", start));
            };
            if c == quote {
                return Ok(Token {
                    kind: Tok::Str(out),
                    pos: start,
                });
            }
            if c != '\\' {
                out.push(c);
                continue;
            }
            let Some(e) = self.bump() else {
                return Err(Error::new("unterminated string escape", p));
            };
            match e {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '0' => out.push('\0'),
                '\\' => out.push('\\'),
                '\'' => out.push('\''),
                '"' => out.push('"'),
                'x' => {
                    let mut v = 0u32;
                    for _ in 0..2 {
                        let Some(h) = self.bump() else {
                            return Err(Error::new("short \\x escape", p));
                        };
                        let Some(d) = h.to_digit(16) else {
                            return Err(Error::new("bad \\x escape", p));
                        };
                        v = v * 16 + d;
                    }
                    out.push(char::from_u32(v).unwrap_or('\u{FFFD}'));
                }
                'u' => {
                    let mut v = 0u32;
                    for _ in 0..4 {
                        let Some(h) = self.bump() else {
                            return Err(Error::new("short \\u escape", p));
                        };
                        let Some(d) = h.to_digit(16) else {
                            return Err(Error::new("bad \\u escape", p));
                        };
                        v = v * 16 + d;
                    }
                    out.push(char::from_u32(v).unwrap_or('\u{FFFD}'));
                }
                '\n' => {}
                other => out.push(other),
            }
        }
    }

    fn number(&mut self, start: Pos) -> Result<Token> {
        let begin = self.i;
        if matches!(self.peek(), Some('+') | Some('-')) {
            self.bump();
        }

        // Hex literal.
        if self.peek() == Some('0') && matches!(self.peek2(), Some('x') | Some('X')) {
            self.bump();
            self.bump();
            let hstart = self.i;
            while self.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
                self.bump();
            }
            if self.i == hstart {
                return Err(Error::new("hex literal has no digits", start));
            }
            let text = &self.src[hstart..self.i];
            let v = u32::from_str_radix(text, 16)
                .map_err(|_| Error::new("hex literal is too large", start))?;
            return Ok(Token {
                kind: Tok::Hex(v),
                pos: start,
            });
        }

        let mut has_digit = false;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.bump();
            has_digit = true;
        }
        if self.peek() == Some('.') {
            self.bump();
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.bump();
                has_digit = true;
            }
        }
        if !has_digit {
            return Err(Error::new("malformed number", start));
        }
        if matches!(self.peek(), Some('e') | Some('E')) {
            let save_i = self.i;
            let save_line = self.line;
            let save_col = self.col;
            self.bump();
            if matches!(self.peek(), Some('+') | Some('-')) {
                self.bump();
            }
            let estart = self.i;
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.bump();
            }
            if self.i == estart {
                self.i = save_i;
                self.line = save_line;
                self.col = save_col;
            }
        }

        let text = &self.src[begin..self.i];
        let value: f64 = text
            .parse()
            .map_err(|_| Error::new(format!("invalid number `{text}`"), start))?;

        // Unit suffixes. `s` and `ms` are time; `%` is percentage.
        if self.peek() == Some('%') {
            self.bump();
            return Ok(Token {
                kind: Tok::Percent(value),
                pos: start,
            });
        }
        if self.peek() == Some('m') && self.peek2() == Some('s') {
            self.bump();
            self.bump();
            return Ok(Token {
                kind: Tok::Time(value),
                pos: start,
            });
        }
        if self.peek() == Some('s') && !self.peek2().is_some_and(is_ident_continue) {
            self.bump();
            return Ok(Token {
                kind: Tok::Time(value * 1000.0),
                pos: start,
            });
        }
        Ok(Token {
            kind: Tok::Number(value),
            pos: start,
        })
    }
}

fn is_ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_ident_continue(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}
