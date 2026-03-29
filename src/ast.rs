use std::collections::HashMap;

use crate::token::Operator;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range {
    pub start: i64,
    pub end: i64,
}

impl Range {
    pub fn len(&self) -> u32 {
        (self.end - self.start + 1) as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    Integer,
    Float,
    Boolean,
    String,
    Array(Range, Box<Type>),
}

#[derive(Debug, Clone)]
pub struct Program {
    pub name: String,
    pub block: Block,
}

/// Constant value
///
/// (type can be inferred)
#[derive(Debug, Clone)]
pub enum Literal {
    Integer(i64),
    Float(f64),
    Boolean(bool),
    String(String),
    // Arrays not supported
}

impl From<&Literal> for Type {
    fn from(value: &Literal) -> Self {
        match value {
            Literal::Integer(_) => Type::Integer,
            Literal::Float(_) => Type::Float,
            Literal::Boolean(_) => Type::Boolean,
            Literal::String(_) => Type::String,
        }
    }
}

impl From<Literal> for Type {
    fn from(value: Literal) -> Self {
        (&value).into()
    }
}

impl From<Literal> for Expression {
    fn from(value: Literal) -> Self {
        Expression::Literal(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RoutineType {
    Procedure,
    Function,
}

#[derive(Debug, Clone)]
pub struct Routine {
    pub name: String,
    pub routine_type: RoutineType,
    pub parameters: Vec<(String, Type)>,
    /// Will be None for procedures
    /// since they can't return a value
    pub return_type: Option<Type>,
    /// Will be None for forward declarations
    pub block: Option<Block>,
}

#[derive(Debug, Clone)]
pub enum Declaration {
    Variable(Vec<String>),
    Constant(Vec<String>),
    ForwardRoutine(String),
    FullRoutine(String),
}

#[derive(Debug, Default, Clone)]
pub struct Block {
    // Formatter stuff
    pub declaration_index: Vec<Declaration>,
    pub block: bool,
    pub global: bool,

    // Compiler stuff
    pub variables: HashMap<String, Type>,
    pub constants: HashMap<String, Literal>,
    pub forward_routines: HashMap<String, Routine>,
    pub routines: HashMap<String, Routine>,
    pub statements: Vec<Statement>,
}

impl From<Vec<Statement>> for Block {
    fn from(value: Vec<Statement>) -> Self {
        Block {
            statements: value,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone)]
pub struct Assignable {
    pub identifier: String,
    pub postfix: Option<Box<Expression>>,
}

#[derive(Debug, Clone)]
pub struct Conditional {
    pub condition: Expression,
    pub block: Box<Block>,
}

#[derive(Debug, Clone)]
pub enum Direction {
    To,
    Downto,
}

#[derive(Debug, Clone)]
pub enum Statement {
    Block(Block),
    Expression(Expression),
    If {
        then_part: Conditional,
        else_part: Option<Box<Block>>,
    },
    While(Conditional),
    For {
        init: Expression,
        direction: Direction,
        limit: Expression,
        block: Box<Block>,
    },
    Break,
    Continue,
    Exit {
        return_expression: Option<Expression>,
    },
}

#[derive(Debug, Clone)]
pub enum Expression {
    Literal(Literal),
    Variable(Assignable),
    Unary {
        op: Operator,
        expr: Box<Expression>,
    },
    Binary {
        op: Operator,
        lhs: Box<Expression>,
        rhs: Box<Expression>,
    },
    Call {
        name: String,
        params: Vec<Expression>,
    },
}
