use core::fmt;
use std::fmt::{Debug, Display};

use crate::position::Position;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Number {
    Integer(i64),
    Float(f64),
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Keyword {
    Begin,
    End,
    Const,
    Procedure,
    Forward,
    Function,
    If,
    Then,
    Else,
    Program,
    While,
    Break,
    Continue,
    Exit,
    Var,
    For,
    Do,
    Integer,
    Float,
    Boolean,
    True,
    False,
    String,
    Array,
    Of,
    // Keywords in for loop
    To,
    Downto,
}

impl Keyword {
    pub fn from_str(s: &String) -> Option<Self> {
        match s.as_ref() {
            "begin" => Some(Keyword::Begin),
            "end" => Some(Keyword::End),
            "const" => Some(Keyword::Const),
            "procedure" => Some(Keyword::Procedure),
            "forward" => Some(Keyword::Forward),
            "function" => Some(Keyword::Function),
            "if" => Some(Keyword::If),
            "then" => Some(Keyword::Then),
            "else" => Some(Keyword::Else),
            "program" => Some(Keyword::Program),
            "while" => Some(Keyword::While),
            "break" => Some(Keyword::Break),
            "continue" => Some(Keyword::Continue),
            "exit" => Some(Keyword::Exit),
            "var" => Some(Keyword::Var),
            "for" => Some(Keyword::For),
            "do" => Some(Keyword::Do),
            "integer" => Some(Keyword::Integer),
            "real" => Some(Keyword::Float),
            "bool" => Some(Keyword::Boolean),
            "true" => Some(Keyword::True),
            "false" => Some(Keyword::False),
            "string" => Some(Keyword::String),
            "array" => Some(Keyword::Array),
            "of" => Some(Keyword::Of),
            "to" => Some(Keyword::To),
            "downto" => Some(Keyword::Downto),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Operator {
    /// Compare/Assign
    /// =
    Eq,

    /// <> or !=
    Ne,
    /// <
    Lt,
    /// <=
    Le,
    /// >
    Gt,
    /// >=
    Ge,

    // Math
    /// +
    Plus,
    /// -
    Minus,
    /// *
    Mult,
    /// `div` or /
    Div,
    /// `mod`
    Mod,

    // Logic
    /// `not`
    Not,
    /// `and`
    And,
    /// `or`
    Or,
    /// `xor`
    Xor,

    // Misc
    /// https://wiki.freepascal.org/Becomes
    /// :=
    Becomes,
    /// =
    // Assign,

    // Technically not operators I think,
    // just convenient here
    /// .
    Period,
    /// ,
    Comma,
    /// ..
    Range,
    /// :
    Colon,
    /// ;
    Semicolon,

    // Type conversions
    /// int()
    Integer,
    /// float()
    Float,
    /// bool()
    Boolean,
    /// string()
    String,
}

impl Operator {
    pub fn from_str(s: &String) -> Option<Self> {
        match s.as_ref() {
            "div" => Some(Operator::Div),
            "mod" => Some(Operator::Mod),
            "not" => Some(Operator::Not),
            "and" => Some(Operator::And),
            "or" => Some(Operator::Or),
            "xor" => Some(Operator::Xor),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Bracket {
    /// (
    ParLeft,
    /// )
    ParRight,
    /// [
    SqLeft,
    /// ]
    SqRight,
}

impl Bracket {
    pub fn from_str(c: char) -> Option<Self> {
        match c {
            '(' => Some(Bracket::ParLeft),
            ')' => Some(Bracket::ParRight),
            '[' => Some(Bracket::SqLeft),
            ']' => Some(Bracket::SqRight),
            _ => None,
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, PartialEq, Clone)]
pub enum Kind {
    // Comment(String),
    Identifier(String),
    String(String),
    Number(Number),
    Keyword(Keyword),
    Operator(Operator),
    Bracket(Bracket),
    // End of file/input
    Eof,
}

// Kinda hacky workaround :D
impl Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let output: &String = match self {
            // Self::Comment(comment) => comment,
            Self::Identifier(identifier) => identifier,
            Self::String(string) => string,
            Self::Number(num) => {
                let converted = match num {
                    Number::Integer(int) => int.to_string(),
                    Number::Float(flt) => flt.to_string(),
                };
                return write!(f, "{}", converted);
            }
            Self::Keyword(keyword) => return keyword.fmt(f),
            Self::Operator(operator) => return operator.fmt(f),
            Self::Bracket(bracket) => return bracket.fmt(f),
            Self::Eof => &String::new(),
        };
        write!(f, "{}", output)
    }
}

impl From<Number> for Kind {
    fn from(value: Number) -> Self {
        Kind::Number(value)
    }
}

impl From<Keyword> for Kind {
    fn from(value: Keyword) -> Self {
        Kind::Keyword(value)
    }
}

impl From<Operator> for Kind {
    fn from(value: Operator) -> Self {
        Kind::Operator(value)
    }
}

impl From<Bracket> for Kind {
    fn from(value: Bracket) -> Self {
        Kind::Bracket(value)
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct Token {
    pub kind: Kind,
    pub pos: Position,
}

impl Token {
    pub fn new(kind: Kind, pos: Position) -> Self {
        Token { kind, pos }
    }

    pub fn with_range(kind: Kind, start: Position, end: Position) -> Self {
        Token::new(kind, Position::from(start, end))
    }
}

impl From<Kind> for Token {
    fn from(value: Kind) -> Self {
        Token {
            kind: value,
            pos: Position::default(),
        }
    }
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:\t{:?}", self.pos, self.kind)
    }
}
