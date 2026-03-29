use inkwell::builder::BuilderError;
use thiserror::Error;

use crate::{
    position::Position,
    token::{Kind, Token},
};

#[derive(Error, Debug, Clone, PartialEq)]
pub enum ParserError {
    #[error(
        "Encountered an unexpected character `{next}` after `{preceding}` in the input stream at {pos}",
        next = following.unwrap_or_default()
    )]
    UnexpectedCharacter {
        preceding: char,
        following: Option<char>,
        pos: Position,
    },
    #[error(
        "Encountered an unexpected token `{kind:?}` in the input stream at {pos} but expected one of {expected:?}",
        kind = given.kind
    )]
    UnexpectedToken {
        given: Token,
        expected: Vec<Kind>,
        pos: Position,
    },
    #[error("There\'s an identifier collision for `{identifier}`")]
    IdentifierCollision { identifier: String },
    #[error("Some error occured: {msg:?}")]
    General { msg: String },
    #[error("Some error occured at {pos}: {msg:?}")]
    Positional { msg: String, pos: Position },
    // #[error("This feature isn't implemented yet")]
    // Unimplemented,
}

#[derive(Error, Debug, PartialEq)]
pub enum CompilerError {
    #[error("There\'s an identifier collision for `{identifier}`")]
    IdentifierCollision { identifier: String },
    #[error("Couldn't find symbol `{identifier}`")]
    UnknownSymbol { identifier: String },
    #[error("Some error occured: {0:?}")]
    General(String),
    #[error("Some error occured at {pos}: {msg:?}")]
    Positional { msg: String, pos: Position },
    #[error("This feature isn't implemented yet: {0}")]
    NotImplemented(String),
    #[error("This feature isn't supported: {0}")]
    Unsupported(String),
    #[error("LLVM Builder failed with an error: {0}")]
    BuilderError(#[from] BuilderError),
    #[error("Tried to use indexed access on a basic type")]
    IndexAccessOnBasicType,
    #[error("Tried to use invalid type: {0}")]
    InvalidType(String),
    #[error("Tried to use incorrect type")]
    MismatchedType,
}
