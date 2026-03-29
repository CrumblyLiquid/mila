use crate::{
    ast::{
        Assignable, Block, Declaration, Direction, Expression, Literal, Program, Range, Routine,
        RoutineType, Statement, Type,
    },
    token::Operator,
};

pub trait Printable {
    fn print(&self, indent: usize) -> String;
}

fn space(i: usize) -> String {
    " ".repeat(i * 4)
}

impl Printable for Range {
    fn print(&self, i: usize) -> String {
        format!("{}{}{}", self.start, Operator::Range.print(i), self.end)
    }
}

impl Printable for Type {
    fn print(&self, i: usize) -> String {
        match self {
            Type::Integer => format!("integer"),
            Type::Float => format!("real"),
            Type::Boolean => format!("bool"),
            Type::String => format!("string"),
            Type::Array(range, item_type) => {
                format!("array [{}] of {}", range.print(i), item_type.print(i))
            }
        }
    }
}

impl Printable for Program {
    fn print(&self, i: usize) -> String {
        format!("program {};\n\n{}.", self.name, self.block.print(i))
    }
}

impl Printable for Literal {
    fn print(&self, _: usize) -> String {
        match self {
            Literal::Integer(num) => format!("{num}"),
            Literal::Float(num) => format!("{num}"),
            Literal::Boolean(truth) => format!("{truth}"),
            Literal::String(val) => format!("\"{}\"", val),
        }
    }
}

impl Printable for RoutineType {
    fn print(&self, _: usize) -> String {
        match self {
            RoutineType::Function => String::from("function"),
            RoutineType::Procedure => String::from("procedure"),
        }
    }
}

impl Printable for Routine {
    fn print(&self, i: usize) -> String {
        let return_str = self
            .return_type
            .as_ref()
            .map_or(String::new(), |return_type| {
                format!(": {}", return_type.print(i))
            });

        let block_str = self.block.as_ref().map_or(format!(" forward;\n"), |block| {
            format!("\n{};\n", block.print(i))
        });

        let parameters_str = self
            .parameters
            .iter()
            .map(|(name, param)| format!("{}: {}", name, param.print(i)))
            .collect::<Vec<String>>()
            .join(", ");

        format!(
            "{}{} {}({}){};{}",
            space(i),
            self.routine_type.print(i),
            self.name,
            parameters_str,
            return_str,
            block_str
        )
    }
}

impl Printable for Block {
    fn print(&self, i: usize) -> String {
        if self.declaration_index.is_empty() && self.statements.len() == 1 {
            return self.statements[0].print(i + 1);
        }

        let mut repr = String::new();
        for declaration in &self.declaration_index {
            match declaration {
                Declaration::Variable(names) => {
                    repr.push_str(&space(i));
                    repr.push_str("var\n");
                    for name in names {
                        let variable = self
                            .variables
                            .get(name)
                            .expect("Variable in declaration index but not in HashMap");
                        repr.push_str(&space(i + 1));
                        repr.push_str(&format!("{}: {};\n", name, variable.print(0)));
                    }
                }
                Declaration::Constant(names) => {
                    repr.push_str(&space(i));
                    repr.push_str("const\n");
                    for name in names {
                        let literal = self
                            .constants
                            .get(name)
                            .expect("Constant in declaration index but not in HashMap");
                        repr.push_str(&space(i + 1));
                        repr.push_str(&format!("{} = {};\n", name, literal.print(0)));
                    }
                }
                Declaration::ForwardRoutine(name) => {
                    let routine = self
                        .forward_routines
                        .get(name)
                        .expect("Forward declared routine in declaration index but not in HashMap");

                    repr.push_str(&routine.print(i));
                }
                Declaration::FullRoutine(name) => {
                    let routine = self
                        .routines
                        .get(name)
                        .expect("Forward declared routine in declaration index but not in HashMap");

                    repr.push_str(&routine.print(i));
                }
            }
            repr.push_str("\n");
        }

        repr.push_str(&space(i));
        repr.push_str("begin\n");

        for statement in &self.statements {
            repr.push_str(&statement.print(i + 1));
            repr.push(';');
            repr.push('\n');

            // Newline after complex statements
            if matches!(
                statement,
                Statement::If {
                    then_part: _,
                    else_part: _,
                } | Statement::For {
                    init: _,
                    direction: _,
                    limit: _,
                    block: _,
                } | Statement::While(_)
            ) {
                repr.push('\n');
            }
        }

        repr.push_str(&space(i));
        repr.push_str("end");
        repr
    }
}

impl Printable for Assignable {
    fn print(&self, i: usize) -> String {
        match &self.postfix {
            Some(expr) => format!("{}[{}]", self.identifier, expr.print(i)),
            None => self.identifier.clone(),
        }
    }
}

impl Printable for Direction {
    fn print(&self, _: usize) -> String {
        match self {
            Self::To => String::from("to"),
            Self::Downto => String::from("downto"),
        }
    }
}

impl Printable for Vec<Expression> {
    fn print(&self, i: usize) -> String {
        self.iter()
            .map(|arg| arg.print(i))
            .collect::<Vec<String>>()
            .join(", ")
    }
}

impl Printable for Statement {
    fn print(&self, i: usize) -> String {
        match self {
            Self::Block(block) => block.print(i),
            Self::Expression(expr) => expr.print(0),
            Self::If {
                then_part,
                else_part,
            } => {
                let then_str = format!(
                    "{}if {} then\n{}",
                    space(i),
                    then_part.condition.print(i),
                    then_part.block.print(i)
                );

                let else_str = else_part.as_ref().map_or(String::new(), |part| {
                    format!("\n{}else\n{}", space(i), part.print(i))
                });

                format!("{}{}", then_str, else_str)
            }
            Self::While(cond) => {
                format!(
                    "{}while {} do\n{}",
                    space(i),
                    cond.condition.print(i),
                    cond.block.print(i)
                )
            }
            Self::For {
                init,
                direction,
                limit,
                block,
            } => {
                format!(
                    "{}for {} {} {} do\n{}",
                    space(i),
                    init.print(0),
                    direction.print(i),
                    limit.print(i),
                    block.print(i)
                )
            }
            Self::Break => format!("{}break", space(i)),
            Self::Continue => format!("{}continue", space(i)),
            Self::Exit { return_expression } => {
                format!(
                    "{}exit{}",
                    space(i),
                    return_expression
                        .as_ref()
                        .map_or(String::new(), |expr| format!(" {}", expr.print(i)))
                )
            }
        }
    }
}

impl Printable for Operator {
    fn print(&self, _: usize) -> String {
        String::from(match self {
            Operator::Eq => "=",
            Operator::Ne => "<>",
            Operator::Lt => "<",
            Operator::Le => "<=",
            Operator::Gt => ">",
            Operator::Ge => ">=",
            Operator::Plus => "+",
            Operator::Minus => "-",
            Operator::Mult => "*",
            Operator::Div => "/",
            Operator::Mod => "mod",
            Operator::Not => "not",
            Operator::And => "and",
            Operator::Or => "or",
            Operator::Xor => "xor",
            Operator::Becomes => ":=",
            Operator::Period => ".",
            Operator::Comma => ",",
            Operator::Range => "..",
            Operator::Colon => ":",
            Operator::Semicolon => ";",
            Operator::Integer => "integer",
            Operator::Float => "real",
            Operator::Boolean => "bool",
            Operator::String => "string",
        })
    }
}

impl Printable for Expression {
    fn print(&self, i: usize) -> String {
        match self {
            Expression::Literal(lit) => lit.print(i),
            Expression::Variable(ass) => ass.print(i),
            Expression::Unary { op, expr } => {
                format!("{}({})", op.print(i), expr.print(i))
            }
            Expression::Binary { op, lhs, rhs } => {
                format!("({}){}({})", lhs.print(i), op.print(i), rhs.print(i))
            }
            Expression::Call { name, params } => {
                format!("{}({})", name, params.print(i))
            }
        }
    }
}
