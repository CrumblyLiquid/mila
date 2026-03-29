use crate::base::Base;
use crate::error::*;
use crate::position::Position;
use crate::token::*;
use std::iter::Peekable;
use std::vec::IntoIter;

pub struct Lexer {
    source: Peekable<IntoIter<char>>,
    pub pos: Position,
}

impl Lexer {
    #[allow(dead_code)]
    pub fn new(source: Peekable<IntoIter<char>>) -> Self {
        Self {
            source,
            pos: Position::default(),
        }
    }

    pub fn from_str(input: String) -> Self {
        let source = input.chars().collect::<Vec<char>>().into_iter().peekable();
        Self {
            source,
            pos: Position::default(),
        }
    }

    fn peek(&mut self) -> Option<char> {
        self.source.peek().copied()
    }

    fn next(&mut self) -> Option<char> {
        let next = self.source.next();
        self.pos.advance(next);
        next
    }

    fn general_error(&self, message: &str) -> ParserError {
        ParserError::Positional {
            msg: message.to_string(),
            pos: self.pos,
        }
    }

    fn unexpected_char(&self, preceding: char, following: Option<char>) -> ParserError {
        ParserError::UnexpectedCharacter {
            preceding,
            following,
            pos: self.pos,
        }
    }

    fn skip_whitespace(&mut self) {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() => self.next(),
                _ => break,
            };
        }
    }

    pub fn next_token(&mut self) -> Result<Token, ParserError> {
        self.skip_whitespace();

        if self.peek().is_none() {
            return Ok(Token::new(Kind::Eof, self.pos));
        }

        // Same order as https://gitlab.fit.cvut.cz/-/snippets/402
        // Hopefully the order here doesn't matter

        // Comments are disabled as I would have to implement them into the
        // AST and really I don't want to do that
        // if let Some(token) = self.match_comment()? {
        //     return Ok(token);
        // }

        if let Some(token) = self.match_bracket()? {
            return Ok(token);
        }

        if let Some(token) = self.match_operator()? {
            return Ok(token);
        }

        if let Some(token) = self.match_word()? {
            return Ok(token);
        }

        if let Some(token) = self.match_number()? {
            return Ok(token);
        }

        if let Some(token) = self.match_string()? {
            return Ok(token);
        }

        Err(self.general_error("Failed to load any token"))
    }

    fn match_bracket(&mut self) -> Result<Option<Token>, ParserError> {
        match self.peek() {
            Some(first_char) => match Bracket::from_str(first_char) {
                Some(bracket) => {
                    self.next();
                    Ok(Some(Token::new(Kind::Bracket(bracket), self.pos)))
                }
                _ => Ok(None),
            },
            None => Ok(None),
        }
    }

    fn match_operator(&mut self) -> Result<Option<Token>, ParserError> {
        let first = match self.peek() {
            Some(first) => first,
            None => return Ok(None),
        };

        let start = self.pos;
        let operator = match first {
            '=' => {
                self.next();
                match self.peek() {
                    _ => Some(Operator::Eq),
                }
            }
            ':' => {
                self.next();
                match self.peek() {
                    Some('=') => {
                        self.next();
                        Some(Operator::Becomes)
                    }
                    _ => Some(Operator::Colon),
                }
            }
            '<' => {
                self.next();
                match self.peek() {
                    Some('=') => {
                        self.next();
                        Some(Operator::Le)
                    }
                    Some('>') => {
                        self.next();
                        Some(Operator::Ne)
                    }
                    _ => Some(Operator::Lt),
                }
            }
            '>' => {
                self.next();
                match self.peek() {
                    Some('=') => {
                        self.next();
                        Some(Operator::Ge)
                    }
                    _ => Some(Operator::Gt),
                }
            }
            '+' => {
                self.next();
                Some(Operator::Plus)
            }
            '-' => {
                self.next();
                Some(Operator::Minus)
            }
            '*' => {
                self.next();
                Some(Operator::Mult)
            }
            '/' => {
                self.next();
                Some(Operator::Div)
            }
            '.' => {
                self.next();
                match self.peek() {
                    Some('.') => {
                        self.next();
                        Some(Operator::Range)
                    }
                    _ => Some(Operator::Period),
                }
            }
            ',' => {
                self.next();
                Some(Operator::Comma)
            }
            ';' => {
                self.next();
                Some(Operator::Semicolon)
            }
            _ => None,
        };

        let end = self.pos;

        match operator {
            Some(operator) => Ok(Some(Token::new(
                Kind::Operator(operator),
                Position::from(start, end),
            ))),
            None => Ok(None),
        }
    }

    fn match_word(&mut self) -> Result<Option<Token>, ParserError> {
        let start = self.pos;

        let mut str = String::new();
        match self.peek() {
            Some(c) if c.is_alphabetic() || c == '_' => {
                self.next();
                str.push(c);
            }
            _ => return Ok(None),
        };

        loop {
            match self.peek() {
                Some(c) if c.is_alphabetic() || c.is_numeric() || c == '_' => {
                    self.next();
                    str.push(c);
                }
                _ => break,
            };
        }

        let end = self.pos;

        let kind = match Keyword::from_str(&str) {
            Some(keyword) => Kind::Keyword(keyword),
            None => match Operator::from_str(&str) {
                Some(operator) => Kind::Operator(operator),
                None => Kind::Identifier(str),
            },
        };

        Ok(Some(Token::with_range(kind, start, end)))
    }

    /// Loads a number with a specified base
    fn load_number(&mut self, base: &Base) -> Result<(i64, i64), ParserError> {
        let mut sum: i64 = 0;
        let mut len: i64 = 0;

        while let Some(d) = self.peek() {
            if !base.valid_digit(d) {
                break;
            }
            self.next();

            sum *= base.radix() as i64;
            sum += base.value(d);
            len += 1;
        }

        // Error out if we fail to load
        // even the first digit
        if len == 0 {
            return Err(self.general_error("The number has zero length"));
        }

        Ok((sum, len))
    }

    fn match_number(&mut self) -> Result<Option<Token>, ParserError> {
        let start = self.pos;
        let base = match self.peek() {
            // https://wiki.freepascal.org/Binary_numeral_system
            Some('%') => Base::Bin,
            Some('&') => Base::Oct,
            Some('0'..='9') => Base::Dec,
            Some('$') => Base::Hex,
            _ => return Ok(None),
        };

        // Advance the iterator to skip
        // the base prefix
        if base != Base::Dec {
            self.next();
        }

        let (first, _) = self.load_number(&base)?;

        match self.peek() {
            // If there's a following dot, it's a floating point number
            // so we have to load the second part
            Some('.') => {
                self.next();

                let (second, second_len) = self.load_number(&base)?;
                let decimal = (second as f64) / (base.radix() as f64).powi(second_len as i32);

                Ok(Some(Token::with_range(
                    Number::Float((first as f64) + decimal).into(),
                    start,
                    self.pos,
                )))
            }
            _ => Ok(Some(Token::with_range(
                Number::Integer(first).into(),
                start,
                self.pos,
            ))),
        }
    }

    fn match_string(&mut self) -> Result<Option<Token>, ParserError> {
        let start = self.pos;
        match self.peek() {
            Some('\'') => self.next(),
            _ => return Ok(None),
        };

        let mut str = String::new();

        loop {
            match self.peek() {
                // Escaping
                Some('\\') => {
                    self.next();
                    let escaped = match self.peek() {
                        Some('\'') => '\'',
                        Some('\\') => '\\',
                        Some('n') => '\n',
                        Some('t') => '\t',
                        Some('r') => '\r',
                        // Invalid escape
                        e => return Err(self.unexpected_char('\\', e)),
                    };
                    self.next();
                    str.push(escaped);
                }
                // String end
                Some('\'') => {
                    self.next();
                    break;
                }
                // String content
                Some(c) => {
                    self.next();
                    str.push(c)
                }
                // Unclosed string
                None => return Err(self.general_error("Unclosed string (the input ended)")),
            };
        }

        let end = self.pos;

        Ok(Some(Token::with_range(Kind::String(str), start, end)))
    }

    // fn match_comment(&mut self) -> Result<Option<Token>, Error> {
    //     let start = self.pos;
    //     match self.peek() {
    //         Some('{') => self.match_curly_comment(start),
    //         _ => Ok(None),
    //     }
    // }
    //
    // fn match_curly_comment(&mut self, start: Position) -> Result<Option<Token>, Error> {
    //     let mut str = String::new();
    //
    //     loop {
    //         match self.peek() {
    //             // Escaping
    //             Some('}') => {
    //                 self.next();
    //                 break;
    //             }
    //             // String content
    //             Some(c) => {
    //                 self.next();
    //                 str.push(c)
    //             }
    //             // Unclosed comment
    //             None => return Err(self.general_error("Unclosed comment (the input ended)")),
    //         };
    //     }
    //
    //     let end = self.pos;
    //
    //     Ok(Some(Token::with_range(Kind::Comment(str), start, end)))
    // }
}

impl Iterator for Lexer {
    type Item = Result<Token, ParserError>;

    fn next(&mut self) -> Option<Self::Item> {
        Some(self.next_token())
    }
}
