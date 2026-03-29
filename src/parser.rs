use std::collections::HashMap;

use crate::{
    ast::{
        Assignable, Block, Conditional, Declaration, Direction, Expression, Literal, Program,
        Range, Routine, RoutineType, Statement, Type,
    },
    error::ParserError,
    lexer::Lexer,
    token::{Bracket, Keyword, Kind, Number, Operator, Token},
};

pub struct Parser {
    lexer: Lexer,
    stored: Option<Result<Token, ParserError>>,
}

impl Parser {
    #[allow(dead_code)]
    pub fn from(lexer: Lexer) -> Self {
        Self {
            lexer,
            stored: None,
        }
    }

    pub fn from_str(content: String) -> Self {
        let lexer = Lexer::from_str(content);

        Self {
            lexer,
            stored: None,
        }
    }

    fn next(&mut self) -> Result<Token, ParserError> {
        if self.stored.is_some() {
            self.stored.take().unwrap()
        } else {
            self.lexer.next_token()
        }
    }

    fn peek(&mut self) -> Result<Token, ParserError> {
        if self.stored.is_none() {
            self.stored = Some(self.lexer.next_token());
        }

        self.stored.clone().unwrap()
    }

    // match is a reserved keyword in rust
    fn assert(&mut self, expected_kind: Kind) -> Result<Token, ParserError> {
        let given_token = self.next()?;
        if expected_kind != given_token.kind {
            Err(self.invalid_token(vec![expected_kind], given_token))
        } else {
            Ok(given_token)
        }
    }

    fn assert_operator(&mut self, expected: Operator) -> Result<Token, ParserError> {
        self.assert(Kind::Operator(expected))
    }

    fn assert_keyword(&mut self, expected: Keyword) -> Result<Token, ParserError> {
        self.assert(Kind::Keyword(expected))
    }

    fn assert_bracket(&mut self, expected: Bracket) -> Result<Token, ParserError> {
        self.assert(Kind::Bracket(expected))
    }

    fn assert_semicolon(&mut self) -> Result<Token, ParserError> {
        self.assert_operator(Operator::Semicolon)
    }

    fn assert_identifier(&mut self) -> Result<String, ParserError> {
        let token = self.next()?;
        match token.kind {
            Kind::Identifier(identifier) => Ok(identifier),
            _ => Err(self.invalid_token(vec![Kind::Identifier(String::new())], token)),
        }
    }

    fn assert_string(&mut self) -> Result<String, ParserError> {
        let token = self.next()?;
        match token.kind {
            Kind::String(str) => Ok(str),
            _ => Err(self.invalid_token(vec![Kind::String(String::new())], token)),
        }
    }

    fn assert_number(&mut self) -> Result<Literal, ParserError> {
        let given_token = self.next()?;
        match given_token.kind {
            Kind::Number(Number::Integer(num)) => Ok(Literal::Integer(num)),
            Kind::Number(Number::Float(num)) => Ok(Literal::Float(num)),
            _ => Err(self.invalid_token(
                vec![
                    Kind::Number(Number::Integer(0)),
                    Kind::Number(Number::Float(0.0)),
                ],
                given_token,
            )),
        }
    }

    fn assert_integer(&mut self) -> Result<i64, ParserError> {
        let given_token = self.next()?;
        match given_token.kind {
            Kind::Number(Number::Integer(num)) => Ok(num),
            _ => Err(self.invalid_token(vec![Kind::Number(Number::Integer(0))], given_token)),
        }
    }

    #[allow(dead_code)]
    fn assert_float(&mut self) -> Result<f64, ParserError> {
        let given_token = self.next()?;
        match given_token.kind {
            Kind::Number(Number::Float(num)) => Ok(num),
            _ => Err(self.invalid_token(vec![Kind::Number(Number::Float(0.0))], given_token)),
        }
    }

    fn invalid_token(&self, expected_kind: Vec<Kind>, given_token: Token) -> ParserError {
        ParserError::UnexpectedToken {
            pos: self.lexer.pos,
            given: given_token,
            expected: expected_kind,
        }
    }

    fn invalid_token_from_lexer(&mut self, expected: Vec<Kind>) -> ParserError {
        let token = self.next().unwrap();
        self.invalid_token(expected, token)
    }

    fn identifier_collision(&self, identifier: String) -> ParserError {
        ParserError::IdentifierCollision { identifier }
    }

    fn generic_error(&self, message: String) -> ParserError {
        ParserError::Positional {
            msg: message,
            pos: self.lexer.pos,
        }
    }

    #[allow(dead_code)]
    fn unimplemented(&self) -> ParserError {
        ParserError::Positional {
            pos: self.lexer.pos,
            msg: String::from("Unimplemented!"),
        }
    }

    pub fn parse(&mut self) -> Result<Program, ParserError> {
        self.program()
    }

    /// Program -> Heading Block :dot:
    fn program(&mut self) -> Result<Program, ParserError> {
        let program_identifier = self.heading()?;
        let block = self.block(true)?;
        self.assert_operator(Operator::Period)?;

        Ok(Program {
            name: program_identifier,
            block,
        })
    }

    /// Heading -> :program: :identifier: :semicolon:
    fn heading(&mut self) -> Result<String, ParserError> {
        self.assert_keyword(Keyword::Program)?;
        let program_identifier = self.assert_identifier()?;
        self.assert_semicolon()?;

        Ok(program_identifier)
    }

    /// Block -> Block_declarations Compound_statement
    fn block(&mut self, global: bool) -> Result<Block, ParserError> {
        let mut block = self.block_declarations(global)?;
        let compound = self.compound_statement()?;
        block.statements = compound;
        block.block = true;
        block.global = global;

        Ok(block)
    }

    /// Block_declarations -> Variable_declarations Block_declarations
    /// Block_declarations -> Constant_declarations Block_declarations
    /// Block_declarations -> Routine_declaration Block_declarations
    /// Block_declarations ->
    fn block_declarations(&mut self, global: bool) -> Result<Block, ParserError> {
        let mut block = Block::default();

        loop {
            match self.peek()?.kind {
                // Block_declarations -> Variable_declarations Block_declarations
                Kind::Keyword(Keyword::Var) => {
                    // Variable_declarations
                    let new_variables = self.variable_declarations()?;
                    let mut names = Vec::new();

                    for (name, variable) in new_variables {
                        if block.variables.contains_key(&name) {
                            return Err(self.identifier_collision(name));
                        } else {
                            block.variables.insert(name.clone(), variable);
                            names.push(name);
                        }
                    }
                    block.declaration_index.push(Declaration::Variable(names));
                }
                // Block_declarations -> Constant_declarations Block_declarations
                Kind::Keyword(Keyword::Const) => {
                    // Constant_declarations
                    let new_constants = self.constant_declarations()?;
                    let mut names = Vec::new();

                    for (name, constant) in new_constants {
                        if block.constants.contains_key(&name) {
                            return Err(self.identifier_collision(name));
                        } else {
                            block.constants.insert(name.clone(), constant);
                            names.push(name);
                        }
                    }

                    block.declaration_index.push(Declaration::Constant(names));
                }
                // Block_declarations -> Routine_declaration Block_declarations
                Kind::Keyword(Keyword::Procedure) | Kind::Keyword(Keyword::Function) => {
                    if !global {
                        return Err(ParserError::General {
                            msg: format!("Local routine declarations are not supported"),
                        });
                    }
                    // Routine_declaration
                    let (routine_name, routine) = self.routine_declaration()?;

                    let forward_routine: bool = routine.block.is_none();

                    if forward_routine {
                        // Forward routine already declared
                        if block.forward_routines.contains_key(&routine_name) {
                            return Err(self.identifier_collision(routine_name));
                        // Full routine already declared
                        } else if block.routines.contains_key(&routine_name) {
                            return Err(self.identifier_collision(routine_name));
                        } else {
                            block.forward_routines.insert(routine_name.clone(), routine);
                            block
                                .declaration_index
                                .push(Declaration::ForwardRoutine(routine_name));
                        }
                    } else {
                        // Full routine already declared
                        if block.routines.contains_key(&routine_name) {
                            return Err(self.identifier_collision(routine_name));
                        } else {
                            // Routine compatibility is checked in the compiler part
                            block.routines.insert(routine_name.clone(), routine);
                            block
                                .declaration_index
                                .push(Declaration::FullRoutine(routine_name));
                        }
                    }
                }
                // Block_declarations ->
                _ => break,
            }
        }

        Ok(block)
    }

    /// Variable_declarations -> :var: Inner_variable_declaration
    ///
    /// Inner_variable_declaration -> Variable_list :colon: Type :semicolon: Inner_variable_declaration
    /// Inner_variable_declaration ->
    fn variable_declarations(&mut self) -> Result<HashMap<String, Type>, ParserError> {
        self.assert_keyword(Keyword::Var)?;

        let mut variables: HashMap<String, Type> = HashMap::new();

        while let Kind::Identifier(_) = self.peek()?.kind {
            // Variable_list
            let names = self.variable_list()?;
            // :colon:
            self.assert_operator(Operator::Colon)?;
            // Type
            let complex_type = self.complex_type()?;
            // :semicolon:
            self.assert_semicolon()?;

            for name in names {
                variables.insert(name, complex_type.clone());
            }
        }

        Ok(variables)
    }

    /// Variable_list -> Variable_name Variable_list_rest
    ///
    /// Variable_list_rest -> :comma: Variable_list
    /// Variable_list_rest ->
    fn variable_list(&mut self) -> Result<Vec<String>, ParserError> {
        let mut names: Vec<String> = Vec::new();
        loop {
            let name = self.assert_identifier()?;
            names.push(name);

            if self.peek()?.kind == Operator::Colon.into() {
                break;
            }

            self.assert_operator(Operator::Comma)?;
        }

        Ok(names)
    }

    /// Constant_declarations -> :const: Inner_constant_declaration
    ///
    /// Inner_constant_declaration -> Variable_name :assign: Literal :semicolon: Inner_constant_declaration
    /// Inner_constant_declaration ->
    fn constant_declarations(&mut self) -> Result<HashMap<String, Literal>, ParserError> {
        self.assert_keyword(Keyword::Const)?;

        let mut constants: HashMap<String, Literal> = HashMap::new();

        while let Kind::Identifier(_) = self.peek()?.kind {
            // :identifier:
            let identifier = self.assert_identifier()?;
            // :=:
            self.assert_operator(Operator::Eq)?;
            // Literal
            let literal = self.literal()?;
            // :semicolon:
            self.assert_semicolon()?;

            constants.insert(identifier, literal);
        }

        Ok(constants)
    }

    /// Routine_declaration -> Procedure_declaration
    /// Routine_declaration -> Function_declaration
    fn routine_declaration(&mut self) -> Result<(String, Routine), ParserError> {
        match self.peek()?.kind {
            Kind::Keyword(Keyword::Procedure) => {
                self.assert_keyword(Keyword::Procedure)?;
                let (name, parameters) = self.routine_middle_declaration()?;
                self.assert_semicolon()?;
                let block = self.routine_end_declaration()?;
                Ok((
                    name.clone(),
                    Routine {
                        name,
                        routine_type: RoutineType::Procedure,
                        parameters,
                        return_type: None,
                        block,
                    },
                ))
            }
            Kind::Keyword(Keyword::Function) => {
                self.assert_keyword(Keyword::Function)?;
                let (name, parameters) = self.routine_middle_declaration()?;
                self.assert_operator(Operator::Colon)?;
                let return_type = self.complex_type()?;
                self.assert_semicolon()?;
                let block = self.routine_end_declaration()?;
                Ok((
                    name.clone(),
                    Routine {
                        name,
                        routine_type: RoutineType::Function,
                        parameters,
                        return_type: Some(return_type),
                        block,
                    },
                ))
            }
            _ => Err(self.invalid_token_from_lexer(vec![
                Kind::Keyword(Keyword::Procedure),
                Kind::Keyword(Keyword::Function),
            ])),
        }
    }

    fn routine_middle_declaration(&mut self) -> Result<(String, Vec<(String, Type)>), ParserError> {
        let identifier = self.assert_identifier()?;
        let parameters = self.routine_declaration_parameter_list()?;
        Ok((identifier, parameters))
    }

    fn routine_declaration_parameter_list(&mut self) -> Result<Vec<(String, Type)>, ParserError> {
        let mut parameters: Vec<(String, Type)> = Vec::new();
        self.assert_bracket(Bracket::ParLeft)?;

        loop {
            if self.peek()?.kind == Bracket::ParRight.into() {
                break;
            }

            let identifier = self.assert_identifier()?;
            self.assert_operator(Operator::Colon)?;
            let parameter_type = self.complex_type()?;
            parameters.push((identifier, parameter_type));

            if self.peek()?.kind == Bracket::ParRight.into() {
                break;
            }

            self.assert_semicolon()?;
        }

        self.assert_bracket(Bracket::ParRight)?;
        Ok(parameters)
    }

    fn routine_end_declaration(&mut self) -> Result<Option<Block>, ParserError> {
        match self.peek()?.kind {
            Kind::Keyword(Keyword::Forward) => {
                self.assert_keyword(Keyword::Forward)?;
                self.assert_semicolon()?;
                Ok(None)
            }
            Kind::Keyword(Keyword::Begin)
            | Kind::Keyword(Keyword::Var)
            | Kind::Keyword(Keyword::Const)
            | Kind::Keyword(Keyword::Procedure)
            | Kind::Keyword(Keyword::Function) => {
                let block = self.block(false)?;
                self.assert_semicolon()?;
                Ok(Some(block))
            }
            _ => Err(self.invalid_token_from_lexer(vec![
                Kind::Keyword(Keyword::Forward),
                Kind::Keyword(Keyword::Begin),
                Kind::Keyword(Keyword::Var),
                Kind::Keyword(Keyword::Const),
                Kind::Keyword(Keyword::Procedure),
                Kind::Keyword(Keyword::Function),
            ])),
        }
    }

    fn body(&mut self) -> Result<Block, ParserError> {
        match self.peek()?.kind {
            // Body -> Generic_statement
            Kind::Keyword(Keyword::Break)
            | Kind::Keyword(Keyword::Continue)
            | Kind::Keyword(Keyword::Exit)
            | Kind::Keyword(Keyword::If)
            | Kind::Keyword(Keyword::For)
            | Kind::Keyword(Keyword::While)
            | Kind::Operator(Operator::Not)
            | Kind::Operator(Operator::Plus)
            | Kind::Operator(Operator::Minus)
            | Kind::Operator(Operator::Integer)
            | Kind::Operator(Operator::Float)
            | Kind::Operator(Operator::Boolean)
            | Kind::Keyword(Keyword::Integer)
            | Kind::Keyword(Keyword::Float)
            | Kind::Keyword(Keyword::Boolean)
            | Kind::Keyword(Keyword::String)
            | Kind::Keyword(Keyword::Array)
            | Kind::Bracket(Bracket::ParLeft)
            | Kind::Identifier(_)
            | Kind::Number(_)
            | Kind::String(_)
            | Kind::Keyword(Keyword::True)
            | Kind::Keyword(Keyword::False) => {
                let statement = self.generic_statement()?;
                Ok(Block {
                    statements: vec![statement],
                    block: false,
                    ..Default::default()
                })
            }
            Kind::Keyword(Keyword::Begin)
            | Kind::Keyword(Keyword::Var)
            | Kind::Keyword(Keyword::Const)
            | Kind::Keyword(Keyword::Procedure)
            | Kind::Keyword(Keyword::Function) => self.block(false),
            // Error
            _ => Err(self.invalid_token_from_lexer(vec![
                // Block
                Kind::Identifier(String::new()),
                Kind::Keyword(Keyword::Begin),
                Kind::Keyword(Keyword::Var),
                Kind::Keyword(Keyword::Const),
                Kind::Keyword(Keyword::Procedure),
                Kind::Keyword(Keyword::Function),
                // Generic statement
                Kind::Keyword(Keyword::Break),
                Kind::Keyword(Keyword::Continue),
                Kind::Keyword(Keyword::Exit),
                Kind::Keyword(Keyword::If),
                Kind::Keyword(Keyword::For),
                Kind::Keyword(Keyword::While),
                Kind::Operator(Operator::Not),
                Kind::Operator(Operator::Plus),
                Kind::Operator(Operator::Minus),
                Kind::Operator(Operator::Integer),
                Kind::Operator(Operator::Float),
                Kind::Operator(Operator::Boolean),
                Kind::Keyword(Keyword::Integer),
                Kind::Keyword(Keyword::Float),
                Kind::Keyword(Keyword::Boolean),
                Kind::Keyword(Keyword::String),
                Kind::Keyword(Keyword::Array),
                Kind::Bracket(Bracket::ParLeft),
                Kind::Identifier(String::new()),
                Kind::Number(Number::Integer(0)),
                Kind::String(String::new()),
                Kind::Keyword(Keyword::True),
                Kind::Keyword(Keyword::False),
            ])),
        }
    }

    /// Generic_statement -> Simple_statement
    /// Generic_statement -> Complex_statement
    /// Generic_statement -> Statement
    fn statement(&mut self) -> Result<Statement, ParserError> {
        match self.peek()?.kind {
            // Generic_statement -> Statement
            // Generic_statement -> Complex_statement
            Kind::Keyword(Keyword::Begin)
            | Kind::Keyword(Keyword::Var)
            | Kind::Keyword(Keyword::Const)
            | Kind::Keyword(Keyword::Procedure)
            | Kind::Keyword(Keyword::Function) => Ok(Statement::Block(self.block(false)?)),
            // Generic_statement -> Simple_statement
            Kind::Keyword(Keyword::Break)
            | Kind::Keyword(Keyword::Continue)
            | Kind::Keyword(Keyword::Exit)
            | Kind::Operator(Operator::Not)
            | Kind::Operator(Operator::Plus)
            | Kind::Operator(Operator::Minus)
            | Kind::Operator(Operator::Integer)
            | Kind::Operator(Operator::Float)
            | Kind::Operator(Operator::Boolean)
            | Kind::Keyword(Keyword::Integer)
            | Kind::Keyword(Keyword::Float)
            | Kind::Keyword(Keyword::Boolean)
            | Kind::Keyword(Keyword::String)
            | Kind::Keyword(Keyword::Array)
            | Kind::Bracket(Bracket::ParLeft)
            | Kind::Identifier(_)
            | Kind::Number(_)
            | Kind::String(_)
            | Kind::Keyword(Keyword::True)
            | Kind::Keyword(Keyword::False) => self.simple_statement(),

            // Generic_statement -> Complex_statement
            Kind::Keyword(Keyword::If)
            | Kind::Keyword(Keyword::For)
            | Kind::Keyword(Keyword::While) => self.complex_statement(),
            // Error
            _ => Err(self.invalid_token_from_lexer(vec![
                Kind::Identifier(String::new()),
                Kind::Keyword(Keyword::If),
                Kind::Keyword(Keyword::For),
                Kind::Keyword(Keyword::While),
                Kind::Keyword(Keyword::Break),
                Kind::Keyword(Keyword::Continue),
                Kind::Keyword(Keyword::Exit),
                Kind::Operator(Operator::Not),
                Kind::Operator(Operator::Plus),
                Kind::Operator(Operator::Minus),
                Kind::Operator(Operator::Integer),
                Kind::Operator(Operator::Float),
                Kind::Operator(Operator::Boolean),
                Kind::Keyword(Keyword::Integer),
                Kind::Keyword(Keyword::Float),
                Kind::Keyword(Keyword::Boolean),
                Kind::Keyword(Keyword::String),
                Kind::Keyword(Keyword::Array),
                Kind::Bracket(Bracket::ParLeft),
                Kind::Identifier(String::new()),
                Kind::Number(Number::Integer(0)),
                Kind::String(String::new()),
                Kind::Keyword(Keyword::True),
                Kind::Keyword(Keyword::False),
            ])),
        }
    }
    /// Compound_statement -> :begin: Statement_sequence :end:
    fn compound_statement(&mut self) -> Result<Vec<Statement>, ParserError> {
        let mut statements = Vec::new();

        self.assert_keyword(Keyword::Begin)?;

        // Statement_sequence -> Generic_statement Statement_sequence_rest
        //
        // Statement_sequence_rest -> :semicolon: Statement_sequence_rest_sem
        // Statement_sequence_rest ->
        //
        // Statement_sequence_rest_sem -> Statement_sequence
        // Statement_sequence_rest_sem ->
        loop {
            if self.peek()?.kind == Keyword::End.into() {
                break;
            }

            let statement = self.statement()?;
            statements.push(statement);

            if self.peek()?.kind == Keyword::End.into() {
                break;
            }

            self.assert_semicolon()?;
        }
        self.assert_keyword(Keyword::End)?;

        Ok(statements)
    }

    /// Generic_statement -> Simple_statement
    /// Generic_statement -> Complex_statement
    fn generic_statement(&mut self) -> Result<Statement, ParserError> {
        match self.peek()?.kind {
            // Generic_statement -> Simple_statement
            Kind::Keyword(Keyword::Break)
            | Kind::Keyword(Keyword::Continue)
            | Kind::Keyword(Keyword::Exit)
            | Kind::Operator(Operator::Not)
            | Kind::Operator(Operator::Plus)
            | Kind::Operator(Operator::Minus)
            | Kind::Operator(Operator::Integer)
            | Kind::Operator(Operator::Float)
            | Kind::Operator(Operator::Boolean)
            | Kind::Keyword(Keyword::Integer)
            | Kind::Keyword(Keyword::Float)
            | Kind::Keyword(Keyword::Boolean)
            | Kind::Keyword(Keyword::String)
            | Kind::Keyword(Keyword::Array)
            | Kind::Bracket(Bracket::ParLeft)
            | Kind::Identifier(_)
            | Kind::Number(_)
            | Kind::String(_)
            | Kind::Keyword(Keyword::True)
            | Kind::Keyword(Keyword::False) => self.simple_statement(),

            // Generic_statement -> Complex_statement
            Kind::Keyword(Keyword::If)
            | Kind::Keyword(Keyword::For)
            | Kind::Keyword(Keyword::While) => self.complex_statement(),
            // Error
            _ => Err(self.invalid_token_from_lexer(vec![
                Kind::Identifier(String::new()),
                Kind::Keyword(Keyword::If),
                Kind::Keyword(Keyword::For),
                Kind::Keyword(Keyword::While),
                Kind::Keyword(Keyword::Break),
                Kind::Keyword(Keyword::Continue),
                Kind::Keyword(Keyword::Exit),
                Kind::Operator(Operator::Not),
                Kind::Operator(Operator::Plus),
                Kind::Operator(Operator::Minus),
                Kind::Operator(Operator::Integer),
                Kind::Operator(Operator::Float),
                Kind::Operator(Operator::Boolean),
                Kind::Keyword(Keyword::Integer),
                Kind::Keyword(Keyword::Float),
                Kind::Keyword(Keyword::Boolean),
                Kind::Keyword(Keyword::String),
                Kind::Keyword(Keyword::Array),
                Kind::Bracket(Bracket::ParLeft),
                Kind::Identifier(String::new()),
                Kind::Number(Number::Integer(0)),
                Kind::String(String::new()),
                Kind::Keyword(Keyword::True),
                Kind::Keyword(Keyword::False),
            ])),
        }
    }

    /// Simple_statement -> Expression
    /// Simple_statement -> :break:
    /// Simple_statement -> :continue:
    /// Simple_statement -> :exit: Return_expression
    ///
    /// Return_expression -> Expression
    /// Return_expression ->
    fn simple_statement(&mut self) -> Result<Statement, ParserError> {
        match self.peek()?.kind {
            // Simple_statement -> :break:
            Kind::Keyword(Keyword::Break) => {
                self.assert_keyword(Keyword::Break)?;
                Ok(Statement::Break)
            }
            // Simple_statement -> :continue:
            Kind::Keyword(Keyword::Continue) => {
                self.assert_keyword(Keyword::Break)?;
                Ok(Statement::Continue)
            }
            // Simple_statement -> :exit: Return_expression
            Kind::Keyword(Keyword::Exit) => {
                self.assert_keyword(Keyword::Exit)?;

                // Return_expression -> Expression
                // Return_expression ->
                let return_expression = match self.peek()?.kind {
                    Kind::Operator(Operator::Semicolon) | Kind::Keyword(Keyword::End) => None,
                    _ => Some(self.expression()?),
                };

                Ok(Statement::Exit {
                    return_expression: return_expression,
                })
            }
            // Simple_statement -> Expression
            _ => Ok(Statement::Expression(self.expression()?)),
        }
    }

    /// Routine_parameter_list -> :lrndbrk: Param_list :rrndbrk:
    fn routine_parameter_list(&mut self) -> Result<Vec<Expression>, ParserError> {
        let mut arguments: Vec<Expression> = Vec::new();
        self.assert_bracket(Bracket::ParLeft)?;

        loop {
            if self.peek()?.kind == Bracket::ParRight.into() {
                break;
            }

            let arg = self.expression()?;
            arguments.push(arg);

            if self.peek()?.kind == Bracket::ParRight.into() {
                break;
            }

            self.assert_operator(Operator::Comma)?;
        }

        self.assert_bracket(Bracket::ParRight)?;
        Ok(arguments)
    }

    fn complex_statement(&mut self) -> Result<Statement, ParserError> {
        match self.peek()?.kind {
            Kind::Keyword(Keyword::If) => self.if_statement(),
            Kind::Keyword(Keyword::For) => self.for_statement(),
            Kind::Keyword(Keyword::While) => self.while_statement(),
            _ => Err(self.invalid_token_from_lexer(vec![
                Kind::Keyword(Keyword::If),
                Kind::Keyword(Keyword::For),
                Kind::Keyword(Keyword::While),
            ])),
        }
    }

    fn if_statement(&mut self) -> Result<Statement, ParserError> {
        self.assert_keyword(Keyword::If)?;
        let condition = self.expression()?;
        self.assert_keyword(Keyword::Then)?;
        let block = self.body()?;
        let else_part = match self.peek()?.kind {
            Kind::Keyword(Keyword::Else) => {
                self.assert_keyword(Keyword::Else)?;
                Some(Box::new(self.body()?))
            }
            _ => None,
        };
        Ok(Statement::If {
            then_part: Conditional {
                condition,
                block: Box::new(block),
            },
            else_part,
        })
    }

    fn for_statement(&mut self) -> Result<Statement, ParserError> {
        self.assert_keyword(Keyword::For)?;
        let init = self.expression()?;
        let direction = self.direction()?;
        let limit = self.expression()?;
        self.assert_keyword(Keyword::Do)?;
        let block = self.body()?;

        Ok(Statement::For {
            init: init,
            direction,
            limit,
            block: Box::new(block),
        })
    }

    fn direction(&mut self) -> Result<Direction, ParserError> {
        match self.peek()?.kind {
            Kind::Keyword(Keyword::To) => {
                self.assert_keyword(Keyword::To)?;
                Ok(Direction::To)
            }
            Kind::Keyword(Keyword::Downto) => {
                self.assert_keyword(Keyword::Downto)?;
                Ok(Direction::Downto)
            }
            _ => Err(self.invalid_token_from_lexer(vec![
                Kind::Keyword(Keyword::To),
                Kind::Keyword(Keyword::Downto),
            ])),
        }
    }

    fn while_statement(&mut self) -> Result<Statement, ParserError> {
        self.assert_keyword(Keyword::While)?;
        let condition = self.expression()?;
        self.assert_keyword(Keyword::Do)?;
        let block = self.body()?;
        Ok(Statement::While(Conditional {
            condition,
            block: Box::new(block),
        }))
    }

    // ====== Types ====== //

    /// Complex_type -> Basic_type
    /// Complex_type -> Array_type
    fn complex_type(&mut self) -> Result<Type, ParserError> {
        match self.peek()?.kind {
            // Complex_type -> Basic_type
            Kind::Keyword(Keyword::Integer)
            | Kind::Keyword(Keyword::Float)
            | Kind::Keyword(Keyword::Boolean)
            | Kind::Keyword(Keyword::String) => self.basic_type(),
            // Complex_type -> Array_type
            Kind::Keyword(Keyword::Array) => self.array_type(),
            // Error
            _ => Err(self.invalid_token_from_lexer(vec![
                Kind::Keyword(Keyword::Integer),
                Kind::Keyword(Keyword::Float),
                Kind::Keyword(Keyword::Boolean),
                Kind::Keyword(Keyword::String),
                Kind::Keyword(Keyword::Array),
            ])),
        }
    }

    /// Basic_type -> :integer:
    /// Basic_type -> :float:
    /// Basic_type -> :boolean:
    /// Basic_type -> :string:
    fn basic_type(&mut self) -> Result<Type, ParserError> {
        match self.peek()?.kind {
            // Basic_type -> :integer:
            Kind::Keyword(Keyword::Integer) => {
                self.assert_keyword(Keyword::Integer)?;
                Ok(Type::Integer)
            }
            // Basic_type -> :float:
            Kind::Keyword(Keyword::Float) => {
                self.assert_keyword(Keyword::Float)?;
                Ok(Type::Float)
            }
            // Basic_type -> :boolean:
            Kind::Keyword(Keyword::Boolean) => {
                self.assert_keyword(Keyword::Boolean)?;
                Ok(Type::Boolean)
            }
            // Basic_type -> :string:
            Kind::Keyword(Keyword::String) => {
                self.assert_keyword(Keyword::String)?;
                Ok(Type::String)
            }
            // Error
            _ => Err(self.invalid_token_from_lexer(vec![
                Kind::Keyword(Keyword::Integer),
                Kind::Keyword(Keyword::Float),
                Kind::Keyword(Keyword::Boolean),
                Kind::Keyword(Keyword::String),
            ])),
        }
    }

    /// Array_type -> :array: :lsqrbr: Range :lsqrbr: :of: Basic_type
    fn array_type(&mut self) -> Result<Type, ParserError> {
        // :array:
        self.assert_keyword(Keyword::Array)?;
        // :lsqrbr:
        self.assert_bracket(Bracket::SqLeft)?;
        // Range
        let range = self.range()?;
        // :lsqrbr:
        self.assert_bracket(Bracket::SqRight)?;
        // :of:
        self.assert_keyword(Keyword::Of)?;
        // Basic_type
        let basic_type = self.basic_type()?;
        Ok(Type::Array(range, Box::new(basic_type)))
    }

    /// Range -> Integer_literal :range: Integer_literal
    fn range(&mut self) -> Result<Range, ParserError> {
        let start = self.integer_literal()?;
        self.assert_operator(Operator::Range)?;
        let end = self.integer_literal()?;
        Ok(Range { start, end })
    }

    /// Integer_literal -> :plus: :integer:
    /// Integer_literal -> :minus: :integer:
    /// Integer_literal -> :integer:
    fn integer_literal(&mut self) -> Result<i64, ParserError> {
        let negative = match self.peek()?.kind {
            Kind::Operator(Operator::Plus) => {
                self.assert_operator(Operator::Plus)?;
                1
            }
            Kind::Operator(Operator::Minus) => {
                self.assert_operator(Operator::Minus)?;
                -1
            }
            _ => 1,
        };

        Ok(self.assert_integer()? * negative)
    }

    fn literal(&mut self) -> Result<Literal, ParserError> {
        match self.peek()?.kind {
            // Literal -> :string_val:
            Kind::String(_) => {
                let str = self.assert_string()?;
                Ok(Literal::String(str))
            }
            Kind::Keyword(kw) if kw == Keyword::True || kw == Keyword::False => {
                self.next()?;
                Ok(match kw {
                    Keyword::True => Literal::Boolean(true),
                    Keyword::False => Literal::Boolean(false),
                    _ => panic!(
                        "Asserted only Keyword::True or Keyword::False but given another keyword"
                    ),
                })
            }
            // Literal -> Number
            Kind::Operator(Operator::Plus) | Kind::Operator(Operator::Minus) | Kind::Number(_) => {
                Ok(self.number_literal()?)
            }
            _ => Err(self.invalid_token_from_lexer(vec![
                Kind::String(String::new()),
                Kind::Keyword(Keyword::True),
                Kind::Keyword(Keyword::False),
                Kind::Operator(Operator::Plus),
                Kind::Operator(Operator::Minus),
                Kind::Number(Number::Integer(0)),
            ])),
        }
    }

    /// Number_literal -> :plus: :number:
    /// Number_literal -> :minus: :number:
    /// Number_literal -> :number:
    fn number_literal(&mut self) -> Result<Literal, ParserError> {
        let negative = match self.peek()?.kind {
            Kind::Operator(Operator::Plus) => {
                self.next()?;
                1
            }
            Kind::Operator(Operator::Minus) => {
                self.next()?;
                -1
            }
            _ => 1,
        };

        let mut number = self.assert_number()?;
        match &mut number {
            Literal::Integer(num) => *num *= negative,
            Literal::Float(num) => *num *= negative as f64,
            _ => panic!("Successfully assert number but given something else"),
        };

        Ok(number)
    }

    // ====== Expressions ======= //

    fn assignable(&mut self, identifier: String) -> Result<Assignable, ParserError> {
        // Assignable -> :lsqrbrk: Expression :rsqrbrk:
        // Assignable ->
        let postfix = match self.peek()?.kind {
            // Assignable -> :lsqrbrk: Expression :rsqrbrk:
            Kind::Bracket(Bracket::SqLeft) => {
                self.assert_bracket(Bracket::SqLeft)?;
                let expression = self.expression()?;
                self.assert_bracket(Bracket::SqRight)?;
                Some(Box::new(expression))
            }
            // Assignable ->
            _ => None,
        };

        Ok(Assignable {
            identifier,
            postfix,
        })
    }

    /// Expression -> L5
    fn expression(&mut self) -> Result<Expression, ParserError> {
        self.l5()
    }

    // L5 -> L4 ::=: L5
    fn l5(&mut self) -> Result<Expression, ParserError> {
        let lhs = self.l4()?;

        let operator = match self.peek()?.kind {
            Kind::Operator(op) if matches!(op, Operator::Becomes) => {
                self.next()?;
                Some(op)
            }
            _ => None,
        };

        match operator {
            Some(op) => {
                let rhs = self.l5()?;
                Ok(Expression::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                })
            }
            None => Ok(lhs),
        }
    }

    /// L4 -> L3 L4_rest
    ///
    /// L4_rest -> :=: L3 L4_rest
    /// L4_rest -> :<>: L3 L4_rest
    /// L4_rest -> :<=: L3 L4_rest
    /// L4_rest -> :>=: L3 L4_rest
    /// L4_rest -> :<: L3 L4_rest
    /// L4_rest -> :>: L3 L4_rest
    /// L4_rest ->
    fn l4(&mut self) -> Result<Expression, ParserError> {
        let mut lhs = self.l3()?;

        loop {
            let operator = match self.peek()?.kind {
                Kind::Operator(op)
                    if matches!(
                        op,
                        Operator::Eq
                            | Operator::Ne
                            | Operator::Le
                            | Operator::Ge
                            | Operator::Lt
                            | Operator::Gt
                    ) =>
                {
                    self.next()?;
                    Some(op)
                }
                _ => None,
            };

            match operator {
                Some(op) => {
                    let rhs = self.l3()?;

                    lhs = Expression::Binary {
                        op,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    };
                }
                // L4_rest ->
                None => break,
            };
        }

        Ok(lhs)
    }

    /// L3 -> L2 L3_rest
    ///
    /// L3_rest -> :+: L2 L3_rest
    /// L3_rest -> :-: L2 L3_rest
    /// L3_rest -> :or: L2 L3_rest
    /// L3_rest -> :xor: L2 L3_rest
    /// L3_rest ->
    fn l3(&mut self) -> Result<Expression, ParserError> {
        let mut lhs = self.l2()?;

        loop {
            let operator = match self.peek()?.kind {
                Kind::Operator(op)
                    if matches!(
                        op,
                        Operator::Plus
                            | Operator::Minus
                            | Operator::And
                            | Operator::Or
                            | Operator::Xor
                    ) =>
                {
                    self.next()?;
                    Some(op)
                }
                _ => None,
            };

            match operator {
                Some(op) => {
                    let rhs = self.l2()?;

                    lhs = Expression::Binary {
                        op,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    };
                }
                // L4_rest ->
                None => break,
            };
        }

        Ok(lhs)
    }

    /// L2 -> L1 L2_rest
    ///
    /// L2_rest -> :*: L1 L2_rest
    /// L2_rest -> :/: L1 L2_rest
    /// L2_rest -> :div: L1 L2_rest
    /// L2_rest -> :mod: L1 L2_rest
    /// L2_rest -> :and: L1 L2_rest
    /// L2_rest ->
    fn l2(&mut self) -> Result<Expression, ParserError> {
        let mut lhs = self.l1()?;

        loop {
            let operator = match self.peek()?.kind {
                Kind::Operator(op)
                    if matches!(
                        op,
                        Operator::Mult | Operator::Div | Operator::Mod | Operator::And
                    ) =>
                {
                    self.next()?;
                    Some(op)
                }
                _ => None,
            };

            match operator {
                Some(op) => {
                    let rhs = self.l1()?;

                    lhs = Expression::Binary {
                        op,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    };
                }
                // L4_rest ->
                None => break,
            };
        }

        Ok(lhs)
    }

    /// L1 -> :not: L1
    /// L1 -> :+: L1
    /// L1 -> :-: L1
    /// L1 -> Complex_type :lrndbrk: L4 :rrndbrk:
    /// L1 -> L0
    fn l1(&mut self) -> Result<Expression, ParserError> {
        match self.peek()?.kind {
            // L1 -> :not: L1
            // L1 -> :+: L1
            // L1 -> :-: L1
            Kind::Operator(op)
                if matches!(op, Operator::Not | Operator::Plus | Operator::Minus) =>
            {
                self.next()?;
                let rhs = self.l1()?;
                Ok(Expression::Unary {
                    op: op,
                    expr: Box::new(rhs),
                })
            }
            // L1 -> Complex_type :lrndbrk: L4 :rrndbrk:
            Kind::Keyword(word)
                if matches!(
                    word,
                    Keyword::Integer
                        | Keyword::Float
                        | Keyword::Boolean
                        | Keyword::String
                        | Keyword::Array
                ) =>
            {
                let complex_type = self.complex_type()?;
                let operator = match complex_type {
                    Type::Integer => Operator::Integer,
                    Type::Float => Operator::Float,
                    Type::Boolean => Operator::Boolean,
                    Type::String => Operator::String,
                    _ => {
                        return Err(self.generic_error(String::from(
                            "The array type doesn't support conversions",
                        )));
                    }
                };

                self.assert_bracket(Bracket::ParLeft)?;
                let expression = self.expression()?;
                self.assert_bracket(Bracket::ParRight)?;

                Ok(Expression::Unary {
                    op: operator,
                    expr: Box::new(expression),
                })
            }
            // L1 -> L0
            _ => self.l0(),
        }
    }

    /// L0 -> Literal
    /// L0 -> Variable_name Lv
    /// L0 -> :lrndbrk: L4 :rrndbrk:
    fn l0(&mut self) -> Result<Expression, ParserError> {
        match self.peek()?.kind {
            // L0 -> Literal
            Kind::String(_)
            | Kind::Keyword(Keyword::True)
            | Kind::Keyword(Keyword::False)
            | Kind::Operator(Operator::Plus)
            | Kind::Operator(Operator::Minus)
            | Kind::Number(_) => Ok(Expression::Literal(self.literal()?)),
            // L0 -> Variable_name Lv
            Kind::Identifier(_) => {
                let identifier = self.assert_identifier()?;
                match self.peek()?.kind {
                    Kind::Bracket(Bracket::ParLeft) => {
                        let parameters = self.routine_parameter_list()?;
                        Ok(Expression::Call {
                            name: identifier,
                            params: parameters,
                        })
                    }
                    _ => {
                        let assignable = self.assignable(identifier)?;
                        Ok(Expression::Variable(assignable))
                    }
                }
            }
            // L0 -> :lrndbrk: L4 :rrndbrk:
            Kind::Bracket(Bracket::ParLeft) => {
                self.assert_bracket(Bracket::ParLeft)?;
                let expr = self.expression()?;
                self.assert_bracket(Bracket::ParRight)?;
                Ok(expr)
            }
            // Error
            _ => {
                let token = self.next().unwrap();
                Err(self.invalid_token(
                    vec![
                        Kind::String(String::new()),
                        Kind::Operator(Operator::Plus),
                        Kind::Operator(Operator::Minus),
                        Kind::Number(Number::Integer(0)),
                        Kind::Identifier(String::new()),
                    ],
                    token,
                ))
            }
        }
    }
}
