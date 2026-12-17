use serde::Serialize;
use std::fmt;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ParseError {
    /// UTF-16 code units, suitable for textarea.setSelectionRange.
    pub offset: usize,
    pub line: usize,
    pub column: usize,
    pub message: String,
}
impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "第 {} 行第 {} 列，{}",
            self.line, self.column, self.message
        )
    }
}
impl std::error::Error for ParseError {}

pub(crate) type Failure = (usize, String);
pub(crate) type Parsed<T> = Result<T, Failure>;

impl ParseError {
    pub(crate) fn at(source: &str, (byte, message): Failure) -> Self {
        let prefix = &source[..byte];
        let mut line = 1;
        let mut column = 1;
        let mut cr = false;
        for ch in prefix.chars() {
            match ch {
                '\n' if cr => (),
                '\n' | '\r' => {
                    line += 1;
                    column = 1;
                }
                _ => column += 1,
            }
            cr = ch == '\r';
        }
        Self {
            offset: prefix.encode_utf16().count(),
            line,
            column,
            message,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Token<'a> {
    pub at: usize,
    pub text: &'a str,
}

pub(crate) fn tokens(source: &str) -> Parsed<Vec<Token<'_>>> {
    let mut out = vec![];
    let mut it = source.char_indices().peekable();
    while let Some((at, c)) = it.next() {
        match c {
            c if c.is_whitespace() => continue,
            '"' => loop {
                match it.next() {
                    Some((_, '"')) => break,
                    Some((i, '\\')) => match it.next() {
                        Some((_, '"' | '\\')) => (),
                        _ => return Err((i, "只可转义双引号或反斜杠".into())),
                    },
                    None => return Err((at, "文字缺少结束引号".into())),
                    _ => (),
                }
            },
            '|' => {
                it.next_if(|(_, c)| matches!(c, '|' | ']' | ':'));
            }
            ':' => {
                if it.next_if(|(_, c)| *c == '|').is_none() {
                    return Err((at, "结束反复应写 :|".into()));
                }
                if it.next_if(|(_, c)| *c == 'x').is_some() {
                    while it.next_if(|(_, c)| c.is_ascii_digit()).is_some() {}
                }
                it.next_if(|(_, c)| *c == ':');
            }
            '~' | '[' | ']' | '{' | '}' | '<' | '>' | '(' | ')' | ',' | '=' => (),
            _ => {
                while it
                    .next_if(|(_, c)| !c.is_whitespace() && !"\"!|:~[]{}<>(),=".contains(*c))
                    .is_some()
                {}
            }
        }
        let end = it.peek().map_or(source.len(), |(i, _)| *i);
        out.push(Token {
            at,
            text: &source[at..end],
        });
    }
    out.push(Token {
        at: source.len(),
        text: "",
    });
    Ok(out)
}

/// Compare lexical spellings, never the freshly assigned model IDs.
pub fn equivalent(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    match (tokens(a), tokens(b)) {
        (Ok(x), Ok(y)) => x.iter().map(|t| t.text).eq(y.iter().map(|t| t.text)),
        _ => false,
    }
}

pub(crate) struct Reader<'a> {
    tokens: Vec<Token<'a>>,
    index: usize,
}
impl<'a> Reader<'a> {
    pub fn new(source: &'a str) -> Parsed<Self> {
        Ok(Self {
            tokens: tokens(source)?,
            index: 0,
        })
    }
    pub fn peek(&self) -> Token<'a> {
        self.tokens[self.index]
    }
    pub fn next(&mut self) -> Parsed<Token<'a>> {
        let token = self.peek();
        if token.text.is_empty() {
            return Err((token.at, "谱码提前结束".into()));
        }
        self.index += 1;
        Ok(token)
    }
    pub fn eat(&mut self, text: &str) -> bool {
        if self.peek().text != text {
            return false;
        }
        self.index += 1;
        true
    }
    pub fn expect(&mut self, text: &str) -> Parsed<()> {
        if self.eat(text) {
            Ok(())
        } else {
            Err((self.peek().at, format!("应写 {text}")))
        }
    }
    pub fn arguments(&mut self) -> Parsed<Vec<String>> {
        let mut args = vec![];
        if !self.eat("(") {
            return Ok(args);
        }
        loop {
            let t = self.next()?;
            let mut value = t.text.to_string();
            if !value.starts_with('"') && self.eat("=") {
                value.push('=');
                value.push_str(self.next()?.text);
            }
            args.push(value);
            if !self.eat(",") {
                break;
            }
        }
        self.expect(")")?;
        Ok(args)
    }
}
