use std::collections::HashMap;

use inkwell::{
    AddressSpace, Either, FloatPredicate, IntPredicate,
    basic_block::BasicBlock,
    builder::Builder,
    context::Context,
    module::{Linkage, Module},
    types::{BasicMetadataTypeEnum, BasicType, BasicTypeEnum, FunctionType},
    values::{
        BasicMetadataValueEnum, BasicValue, BasicValueEnum, FunctionValue, IntValue, PointerValue,
    },
};

use crate::{
    ast::{
        Assignable, Block, Conditional, Declaration, Direction, Expression, Literal, Program,
        Routine, RoutineType, Statement, Type,
    },
    error::CompilerError,
    print::Printable,
    token::Operator,
};

#[derive(Debug, Clone)]
pub struct Value<'ir> {
    value: BasicValueEnum<'ir>,
    mila_type: Type,
}

impl<'ir> Value<'ir> {
    pub fn from(value: BasicValueEnum<'ir>, mila_type: Type) -> Self {
        Self { value, mila_type }
    }

    pub fn dereference<'ctx: 'ir>(mut self, ctx: &Ctx<'ctx, 'ir>) -> Result<Self, CompilerError> {
        if self.value.is_pointer_value() {
            // eprintln!("Dereferencing {:?}", self);
            self.value = ctx
                .builder
                .build_load(
                    self.mila_type.llvm_type(ctx),
                    self.value.into_pointer_value(),
                    "dereference",
                )?
                .as_basic_value_enum();
        }

        Ok(self)
    }

    pub fn cast_to<'ctx: 'ir>(
        &self,
        ctx: &Ctx<'ctx, 'ir>,
        target: &Type,
    ) -> Result<Self, CompilerError> {
        // eprintln!("Cast {:?} to {:?}", self.mila_type, target);
        if self.mila_type == *target {
            return Ok(self.clone());
        };

        Ok(match self.mila_type {
            Type::Integer => match target {
                Type::Integer => self.clone(),
                Type::Float => {
                    // eprintln!("Int to float conversion");
                    let converted = ctx
                        .builder
                        .build_signed_int_to_float(
                            self.value.into_int_value(),
                            Type::Float.llvm_type(ctx).into_float_type(),
                            "int_to_float",
                        )?
                        .as_basic_value_enum();

                    Value::from(converted, Type::Float)
                }
                Type::Boolean => {
                    let llvm_value = ctx
                        .builder
                        .build_int_compare(
                            IntPredicate::SGT,
                            self.value.into_int_value(),
                            ctx.context.i64_type().const_zero(),
                            "int_to_bool",
                        )?
                        .as_basic_value_enum();

                    Value::from(llvm_value, Type::Boolean)
                }
                _ => {
                    return Err(CompilerError::Unsupported(format!(
                        "Can't convert {:?} to {:?}",
                        self.mila_type, target
                    )));
                }
            },
            Type::Float => match target {
                Type::Integer => {
                    let converted = ctx
                        .builder
                        .build_float_to_signed_int(
                            self.value.into_float_value(),
                            Type::Integer.llvm_type(ctx).into_int_type(),
                            "float_to_int",
                        )?
                        .as_basic_value_enum();

                    Value::from(converted, Type::Integer)
                }
                Type::Float => self.clone(),
                Type::Boolean => {
                    let llvm_value = ctx
                        .builder
                        .build_float_compare(
                            FloatPredicate::OGT,
                            self.value.into_float_value(),
                            ctx.context.f64_type().const_zero(),
                            "float_to_bool",
                        )?
                        .as_basic_value_enum();

                    Value::from(llvm_value, Type::Boolean)
                }
                _ => {
                    return Err(CompilerError::Unsupported(format!(
                        "Can't convert {:?} to {:?}",
                        self.mila_type, target
                    )));
                }
            },
            Type::Boolean => {
                match target {
                    // Bool -> Integer/Float conversion doesn't really make sense
                    // Type::Integer => Value::from(self.value, Type::Integer),
                    // Type::Float => {
                    //     let llvm_value = ctx
                    //         .builder
                    //         .build_unsigned_int_to_float(
                    //             self.value.into_int_value(),
                    //             Type::Float.llvm_type(ctx).into_float_type(),
                    //             "bool_to_float",
                    //         )?
                    //         .as_basic_value_enum();
                    //     Value::from(llvm_value, Type::Float)
                    // }
                    Type::Boolean => self.clone(),
                    _ => {
                        return Err(CompilerError::Unsupported(format!(
                            "Can't convert {:?} to {:?}",
                            self.mila_type, target
                        )));
                    }
                }
            }
            Type::String => match target {
                Type::String => self.clone(),
                _ => {
                    return Err(CompilerError::Unsupported(format!(
                        "Can't convert {:?} to {:?}",
                        self.mila_type, target
                    )));
                }
            },
            Type::Array(_, _) => match target {
                Type::String => self.clone(),
                _ => {
                    return Err(CompilerError::Unsupported(format!(
                        "Can't convert {:?} to {:?}",
                        self.mila_type, target
                    )));
                }
            },
        })
    }

    /// Try to implicity cast to the correct type
    pub fn cast_to_same<'ctx: 'ir>(
        &self,
        ctx: &Ctx<'ctx, 'ir>,
        other: Value<'ir>,
    ) -> Result<(Value<'ir>, Value<'ir>), CompilerError> {
        Ok(
            if self.mila_type == Type::Integer || other.mila_type == Type::Integer {
                (
                    self.cast_to(ctx, &Type::Integer)?,
                    other.cast_to(ctx, &Type::Integer)?,
                )
            } else if self.mila_type == Type::Float || other.mila_type == Type::Float {
                (
                    self.cast_to(ctx, &Type::Float)?,
                    other.cast_to(ctx, &Type::Float)?,
                )
            } else {
                return Err(CompilerError::General(format!(
                    "At least one of the operands should be either an Integer of Float but they are {:?} and {:?}",
                    self.mila_type, other.mila_type
                )));
            },
        )
    }
}

// type Value<'ir> = (BasicValueEnum<'ir>, Type);

impl Type {
    pub fn llvm_type<'ctx: 'ir, 'ir>(&self, ctx: &Ctx<'ctx, 'ir>) -> BasicTypeEnum<'ir> {
        match self {
            Type::Integer => ctx.context.i64_type().into(),
            Type::Float => ctx.context.f64_type().into(),
            Type::Boolean => ctx.context.bool_type().into(),
            Type::String => ctx.context.ptr_type(AddressSpace::default()).into(),
            Type::Array(range, item_type) => {
                let llvm_item_type = item_type.llvm_type(ctx);
                llvm_item_type.array_type(range.len()).into()
            }
        }
    }
}

impl ToString for Type {
    fn to_string(&self) -> String {
        match self {
            Type::Integer => format!("int"),
            Type::Float => format!("real"),
            Type::Boolean => format!("bool"),
            Type::String => format!("str"),
            Type::Array(_, _) => format!("array"),
        }
    }
}

impl<'ir> TryFrom<&Operator> for Type {
    type Error = CompilerError;

    fn try_from(value: &Operator) -> Result<Self, Self::Error> {
        match value {
            Operator::Integer => Ok(Self::Integer),
            Operator::Float => Ok(Self::Float),
            Operator::Boolean => Ok(Self::Boolean),
            Operator::String => Ok(Self::String),
            _ => Err(CompilerError::Unsupported(format!(
                "Can't convert {:?} to Type",
                value
            ))),
        }
    }
}

impl<'ir> TryFrom<&Operator> for IntPredicate {
    type Error = CompilerError;

    fn try_from(value: &Operator) -> Result<Self, Self::Error> {
        match value {
            Operator::Eq => Ok(Self::EQ),
            Operator::Ne => Ok(Self::NE),
            Operator::Lt => Ok(Self::SLT),
            Operator::Le => Ok(Self::SLE),
            Operator::Gt => Ok(Self::SGT),
            Operator::Ge => Ok(Self::SGE),
            _ => Err(CompilerError::Unsupported(format!(
                "Can't convert {:?} to IntPredicate",
                value
            ))),
        }
    }
}

impl<'ir> TryFrom<&Operator> for FloatPredicate {
    type Error = CompilerError;

    fn try_from(value: &Operator) -> Result<Self, Self::Error> {
        match value {
            Operator::Eq => Ok(Self::OEQ),
            Operator::Ne => Ok(Self::ONE),
            Operator::Lt => Ok(Self::OLT),
            Operator::Le => Ok(Self::OLE),
            Operator::Gt => Ok(Self::OGT),
            Operator::Ge => Ok(Self::OGE),
            _ => Err(CompilerError::Unsupported(format!(
                "Can't convert {:?} to FloatPredicate",
                value
            ))),
        }
    }
}

impl<'ir> TryFrom<BasicTypeEnum<'ir>> for Type {
    type Error = CompilerError;

    fn try_from(value: BasicTypeEnum<'ir>) -> Result<Self, Self::Error> {
        match value {
            BasicTypeEnum::IntType(_) => Ok(Self::Integer),
            BasicTypeEnum::FloatType(_) => Ok(Self::Float),
            _ => Err(CompilerError::Unsupported(format!(
                "Can't convert {} to Type",
                value
            ))),
        }
    }
}

/* === Scope === */

#[derive(Default, Debug)]
struct Scope<'ir> {
    // (idk how else to write this lol)
    /// Includes both variables and constants
    symbols: HashMap<String, Symbol<'ir>>,
    functions: HashMap<String, Function<'ir>>,

    current_function: Option<FunctionValue<'ir>>,
    current_return: Option<BasicBlock<'ir>>,
    loop_blocks: Option<(BasicBlock<'ir>, BasicBlock<'ir>)>,
}

impl<'ir> Scope<'ir> {
    pub fn get_symbol(&self, name: &String) -> Option<&Symbol<'ir>> {
        self.symbols.get(name)
    }

    pub fn get_function(&self, name: &str) -> Option<&Function<'ir>> {
        self.functions.get(name)
    }
}

#[derive(Debug, Clone)]
struct Symbol<'ir> {
    name: String,
    var_type: Type,
    constant: bool,
    ptr: PointerValue<'ir>,
}

// Function in the LLVM sense (not Pascal sense)
#[derive(Debug, Clone)]
struct Function<'ctx> {
    name: String,
    routine_type: RoutineType,
    parameters: Vec<(String, Type)>,
    return_type: Option<Type>,
    ptr: FunctionValue<'ctx>,
}

impl<'ctx> Function<'ctx> {
    fn from_routine(routine: &Routine, ptr: FunctionValue<'ctx>) -> Self {
        Function {
            name: routine.name.clone(),
            routine_type: routine.routine_type.clone(),
            parameters: routine.parameters.clone(),
            return_type: routine.return_type.clone(),
            ptr: ptr,
        }
    }
}

/* === Context === */

type GenResult<'ir> = Result<Value<'ir>, CompilerError>;

pub struct Ctx<'ctx: 'ir, 'ir> {
    context: &'ctx Context,
    module: Module<'ir>,
    builder: Builder<'ir>,

    scopes: Vec<Scope<'ir>>,
}

impl<'ctx: 'ir, 'ir> Ctx<'ctx, 'ir> {
    fn push_scope(
        &mut self,
        current_function: Option<FunctionValue<'ir>>,
        current_return: Option<BasicBlock<'ir>>,
        loop_blocks: Option<(BasicBlock<'ir>, BasicBlock<'ir>)>,
    ) {
        // eprintln!("Adding scope");
        self.scopes.push(Scope {
            current_function,
            current_return,
            loop_blocks,
            ..Default::default()
        });
    }

    fn pop_scope(&mut self) {
        // eprintln!("Removing scope");
        self.scopes.pop();
    }

    fn last_scope(&self) -> &Scope<'ir> {
        self.scopes
            .last()
            .expect("No scope exists but there should be at least one (the global scope)")
    }

    fn add_symbol(&mut self, symbol: Symbol<'ir>) {
        self.scopes
            .last_mut()
            .expect("There should be at least one scope in any given context (the global one)")
            .symbols
            .insert(symbol.name.clone(), symbol);
    }

    fn get_symbol(&self, name: &String) -> Result<&Symbol<'ir>, CompilerError> {
        for scope in self.scopes.iter().rev() {
            if let Some(symb) = scope.get_symbol(name) {
                return Ok(symb);
            }
        }

        Err(CompilerError::UnknownSymbol {
            identifier: name.clone(),
        })
    }

    fn add_function(&mut self, function: Function<'ir>) {
        self.scopes
            .last_mut()
            .expect("There should be at least one scope in any given context (the global one)")
            .functions
            .insert(function.name.clone(), function);
    }

    fn get_function(&self, name: &str) -> Result<Function<'ir>, CompilerError> {
        for scope in self.scopes.iter().rev() {
            if let Some(symb) = scope.get_function(name) {
                return Ok(symb.clone());
            }
        }

        Err(CompilerError::UnknownSymbol {
            identifier: name.to_string(),
        })
    }

    fn get_current_function(&self) -> FunctionValue<'ir> {
        for scope in self.scopes.iter().rev() {
            if let Some(fun) = scope.current_function {
                return fun;
            }
        }

        panic!("No function defined in any scope!")
    }

    fn get_current_return(&self) -> BasicBlock<'ir> {
        for scope in self.scopes.iter().rev() {
            if let Some(fun) = scope.current_return {
                return fun;
            }
        }

        panic!("No return BasicBlock defined in any scope!")
    }

    fn get_return_symbol(&self) -> Result<&Symbol<'ir>, CompilerError> {
        let function = self.get_current_function();

        match function.get_type().get_return_type() {
            Some(_) => Ok(self
                .get_symbol(&function.get_name().to_string_lossy().to_string())
                .expect("Function return variable not found")),
            None => {
                return Err(CompilerError::General(format!(
                    "Tried to access return variable for a procedure (which doesn't have a return variable)"
                )));
            }
        }
    }

    fn get_current_loop_blocks(&self) -> Result<(BasicBlock<'ir>, BasicBlock<'ir>), CompilerError> {
        for scope in self.scopes.iter().rev() {
            // Break should resolve only to the current function
            if scope.current_function.is_some() {
                break;
            }

            if let Some(block_pair) = scope.loop_blocks {
                return Ok(block_pair);
            }
        }

        Err(CompilerError::General(format!(
            "There isn't any loop at this time"
        )))
    }

    fn create_writeln(&mut self) {
        for printable_type in [Type::Integer, Type::Float, Type::Boolean, Type::String] {
            let suffix = printable_type.to_string();

            let fn_type = self
                .context
                .void_type()
                .fn_type(&[printable_type.llvm_type(self).into()], false);

            for name in ["write", "writeln"] {
                let function_name = format!("{}_{}", name, suffix);
                let function =
                    self.module
                        .add_function(&function_name, fn_type, Some(Linkage::External));

                self.add_function(Function {
                    name: function_name,
                    routine_type: RoutineType::Procedure,
                    parameters: vec![("x".to_string(), printable_type.clone())],
                    return_type: None,
                    ptr: function,
                });
            }
        }
    }

    fn create_readln(&mut self) {
        for printable_type in [Type::Integer, Type::Float] {
            let suffix = printable_type.to_string();

            let fn_type = self.context.void_type().fn_type(
                &[self.context.ptr_type(AddressSpace::default()).into()],
                false,
            );

            let function_name = format!("readln_{}", suffix);
            let function =
                self.module
                    .add_function(&function_name, fn_type, Some(Linkage::External));

            self.add_function(Function {
                name: function_name,
                routine_type: RoutineType::Procedure,
                parameters: vec![("x".to_string(), printable_type.clone())],
                return_type: None,
                ptr: function,
            });
        }
    }

    // Adds the required built-in functions
    fn setup_global_functions(&mut self) {
        // eprintln!("Setting up global functions");
        self.push_scope(None, None, None);

        self.create_writeln();
        self.create_readln();
    }
}

impl Program {
    pub fn compile(&self) -> Result<String, CompilerError> {
        // eprintln!("Compiling");
        let context = Context::create();
        let module = context.create_module("main");
        let builder = context.create_builder();

        let mut ctx = Ctx {
            context: &context,
            module,
            builder,
            scopes: Vec::new(),
        };

        ctx.setup_global_functions();

        let main_routine = Routine {
            name: "main".to_string(),
            routine_type: RoutineType::Function,
            parameters: Vec::new(),
            return_type: Some(Type::Integer),
            // Not ideal but whatever
            block: Some(self.block.clone()),
        };

        main_routine.compile(&mut ctx, None)?;

        Ok(ctx.module.print_to_string().to_string())
    }
}

impl Routine {
    fn fn_type<'ctx: 'ir, 'ir>(&self, ctx: &Ctx<'ctx, 'ir>) -> FunctionType<'ir> {
        let llvm_param_types: Vec<BasicMetadataTypeEnum<'ir>> = self
            .parameters
            .iter()
            .map(|(_, param_type)| param_type.llvm_type(ctx).into())
            .collect();

        match &self.return_type {
            Some(return_type) => return_type
                .llvm_type(ctx)
                .fn_type(llvm_param_types.as_slice(), false),
            None => ctx
                .context
                .void_type()
                .fn_type(llvm_param_types.as_slice(), false),
        }
    }

    fn compile<'ctx: 'ir, 'ir>(
        &self,
        ctx: &mut Ctx<'ctx, 'ir>,
        forward_routine: Option<Function<'ir>>,
    ) -> Result<FunctionValue<'ir>, CompilerError> {
        // Function declaration already exists
        let function = if let Some(forward_routine) = forward_routine {
            forward_routine.ptr
        } else {
            // Create a FunctionValue and add it to the module
            let function = ctx.module.add_function(&self.name, self.fn_type(ctx), None);

            // Add function to the current scope
            ctx.add_function(Function::from_routine(self, function));
            function
        };

        if let Some(block) = &self.block {
            // Entry block
            let entry_bb = ctx.context.append_basic_block(function, "entry");
            // Return block
            let return_bb = ctx.context.append_basic_block(function, "exit");
            ctx.builder.position_at_end(entry_bb);

            // Create the function scope
            ctx.push_scope(Some(function), Some(return_bb), None);

            // Return variable
            if let Some(return_type) = &self.return_type {
                let var = ctx.builder.build_alloca(
                    function
                        .get_type()
                        .get_return_type()
                        .expect("Function should have a Some() return type but doesn't"),
                    &self.name,
                )?;

                ctx.add_symbol(Symbol {
                    name: self.name.clone(),
                    var_type: return_type.clone(),
                    constant: false,
                    ptr: var,
                });
            }

            // Parameters
            for ((name, mila_type), llvm_value) in
                self.parameters.iter().zip(function.get_param_iter())
            {
                let var = ctx.builder.build_alloca(llvm_value.get_type(), name)?;
                ctx.builder.build_store(var, llvm_value)?;
                ctx.add_symbol(Symbol {
                    name: name.clone(),
                    var_type: mila_type.clone(),
                    constant: false,
                    ptr: var,
                });
            }

            // Declarations + function body
            block.compile(ctx)?;

            // End the entry block or whatever was inserted after it
            // with a jump to return block
            ctx.builder.build_unconditional_branch(return_bb)?;

            ctx.builder.position_at_end(return_bb);
            // Return zero by default
            if let Some(return_type) = function.get_type().get_return_type() {
                let symbol = ctx.get_return_symbol()?;
                let return_value =
                    ctx.builder
                        .build_load(return_type, symbol.ptr, "return_dereference")?;

                ctx.builder.build_return(Some(&return_value))?;
            // Void return
            } else {
                ctx.builder.build_return(None)?;
            }

            ctx.pop_scope();
        }

        Ok(function)
    }
}

impl Block {
    fn compile<'ctx: 'ir, 'ir>(&self, ctx: &mut Ctx<'ctx, 'ir>) -> Result<(), CompilerError> {
        // eprintln!("Block");

        self.compile_declarations(ctx)?;
        self.compile_body(ctx)?;

        Ok(())
    }

    fn create_variable<'ctx: 'ir, 'ir>(
        &self,
        ctx: &Ctx<'ctx, 'ir>,
        name: &str,
        llvm_type: BasicTypeEnum<'ir>,
        llvm_value: Option<BasicValueEnum<'ir>>,
        global: bool,
    ) -> Result<PointerValue<'ir>, CompilerError> {
        let ptr = if global {
            // eprintln!("Global variable");
            // Create a global variable
            let space = ctx
                .module
                .add_global(llvm_type, Some(AddressSpace::default()), &name);

            if let Some(value) = llvm_value {
                space.set_initializer(&value);
                space.set_constant(true);
            } else {
                space.set_initializer(&llvm_type.const_zero());
            }

            space.set_linkage(Linkage::Internal);

            space.as_pointer_value()
        } else {
            // eprintln!("Local variable");
            // Create a local variable on the stack
            let var = ctx.builder.build_alloca(llvm_type, name)?;
            if let Some(value) = llvm_value {
                // Store the constant value there
                ctx.builder.build_store(var, value)?;
            }
            var
        };

        Ok(ptr)
    }

    fn compile_declarations<'ctx: 'ir, 'ir>(
        &self,
        ctx: &mut Ctx<'ctx, 'ir>,
    ) -> Result<(), CompilerError> {
        // eprintln!("Block - declarations");
        for declaration in &self.declaration_index {
            match declaration {
                Declaration::Variable(variables) => {
                    for name in variables {
                        let var = self
                            .variables
                            .get(name)
                            .expect("Variable in declaration index not found in HashMap");

                        let ptr =
                            self.create_variable(ctx, name, var.llvm_type(ctx), None, self.global)?;

                        let variable = Symbol {
                            name: name.clone(),
                            var_type: var.clone(),
                            constant: false,
                            ptr,
                        };

                        ctx.add_symbol(variable);
                    }
                }
                Declaration::Constant(constants) => {
                    for name in constants {
                        let constant = self
                            .constants
                            .get(name)
                            .expect("Variable in declaration index not found in HashMap");

                        let llvm_type = constant.llvm_type(ctx);
                        // Is a results since creating a string can
                        // fail
                        let llvm_value = constant.llvm_value(ctx)?;

                        let ptr = self.create_variable(
                            ctx,
                            name,
                            llvm_type,
                            Some(llvm_value),
                            self.global,
                        )?;

                        let variable = Symbol {
                            name: name.clone(),
                            var_type: constant.clone().into(),
                            constant: true,
                            ptr,
                        };
                        ctx.add_symbol(variable);
                    }
                }
                Declaration::ForwardRoutine(name) => {
                    if !self.global {
                        return Err(CompilerError::NotImplemented(format!(
                            "Can't declare routines for non-global blocks!"
                        )));
                    }

                    let scope = ctx.last_scope();
                    if scope.functions.contains_key(name) {
                        return Err(CompilerError::General(format!(
                            "Routine {} was already declared!",
                            name
                        )));
                    }

                    let forward_routine = self
                        .forward_routines
                        .get(name)
                        .expect("Function in declaration index but not found in HashMap");

                    // Remember where we left off when declaring the routine
                    let current_bb = ctx.builder.get_insert_block().expect("No insert block");
                    forward_routine.compile(ctx, None)?;
                    ctx.builder.position_at_end(current_bb);
                }
                Declaration::FullRoutine(name) => {
                    if !self.global {
                        return Err(CompilerError::NotImplemented(format!(
                            "Can't declare routines for non-global blocks!"
                        )));
                    }

                    let forward_routine = ctx.get_function(name).ok();

                    let routine = self
                        .routines
                        .get(name)
                        .expect("Function in declaration index but not found in HashMap");

                    // Check if the declaration is the same
                    if let Some(forward_routine) = &forward_routine {
                        if forward_routine.return_type != routine.return_type
                            || forward_routine.routine_type != routine.routine_type
                            || forward_routine.parameters != routine.parameters
                        {
                            return Err(CompilerError::General(format!(
                                "Declaration for {} doesn't match its forward declaration",
                                name
                            )));
                        }
                    }

                    // Remember where we left off when declaring the routine
                    let current_bb = ctx.builder.get_insert_block().expect("No insert block");
                    routine.compile(ctx, forward_routine)?;
                    ctx.builder.position_at_end(current_bb);
                }
            }
        }

        Ok(())
    }

    fn compile_body<'ctx: 'ir, 'ir>(&self, ctx: &mut Ctx<'ctx, 'ir>) -> Result<(), CompilerError> {
        // eprintln!("Body - statements");
        for statement in &self.statements {
            statement.compile(ctx)?;
        }

        Ok(())
    }
}

impl Conditional {
    fn compile_conditional<'ctx: 'ir, 'ir>(
        &self,
        ctx: &mut Ctx<'ctx, 'ir>,
    ) -> Result<IntValue<'ir>, CompilerError> {
        Ok(self
            .condition
            .compile(ctx)?
            .dereference(ctx)?
            .cast_to(ctx, &Type::Boolean)?
            .value
            .into_int_value())
    }

    fn compile_block<'ctx: 'ir, 'ir>(&self, ctx: &mut Ctx<'ctx, 'ir>) -> Result<(), CompilerError> {
        self.block.compile(ctx)
    }
}

impl Statement {
    fn compile<'ctx: 'ir, 'ir>(&self, ctx: &mut Ctx<'ctx, 'ir>) -> Result<(), CompilerError> {
        let insert_block = ctx
            .builder
            .get_insert_block()
            .expect("Position isn't set to any BasicBlock");

        match self {
            Self::Block(block) => {
                // eprintln!("Statement - Block");
                block.compile(ctx)?;
            }
            Self::Expression(expr) => {
                // eprintln!("Statement - Expression");
                expr.compile(ctx)?;
            }
            Self::If {
                then_part,
                else_part,
            } => {
                // eprintln!("Statement - If");

                let cond_bb = ctx
                    .context
                    .insert_basic_block_after(insert_block, "if_cond");
                let then_bb = ctx.context.insert_basic_block_after(cond_bb, "if_then");
                let else_bb = ctx.context.insert_basic_block_after(then_bb, "if_else");
                let rest_bb = ctx.context.insert_basic_block_after(else_bb, "if_rest");

                // Jump from the last BB to this one
                ctx.builder.build_unconditional_branch(cond_bb)?;
                // Condition
                ctx.builder.position_at_end(cond_bb);
                let condition = then_part.compile_conditional(ctx)?;
                // Jump to then or else
                ctx.builder
                    .build_conditional_branch(condition, then_bb, else_bb)?;

                // Then block
                ctx.builder.position_at_end(then_bb);
                then_part.compile_block(ctx)?;
                // Jump around else (jump to rest)
                ctx.builder.build_unconditional_branch(rest_bb)?;

                // Else block
                ctx.builder.position_at_end(else_bb);
                if let Some(else_block) = else_part {
                    else_block.compile(ctx)?;
                }
                ctx.builder.build_unconditional_branch(rest_bb)?;

                // Set position to the rest block
                ctx.builder.position_at_end(rest_bb);
            }
            Self::While(cond) => {
                // eprintln!("Statement - While");
                // Condition block - conditional test
                let cond_bb = ctx
                    .context
                    .insert_basic_block_after(insert_block, "while_cond");
                // Do block - body of the loop
                let do_bb = ctx.context.insert_basic_block_after(cond_bb, "while_do");
                // Done block - end of the loop
                let rest_bb = ctx.context.insert_basic_block_after(do_bb, "while_rest");

                // Jump from the last BB to this one
                ctx.builder.build_unconditional_branch(cond_bb)?;
                // Condition
                ctx.builder.position_at_end(cond_bb);
                let condition_result = cond.compile_conditional(ctx)?;
                ctx.builder
                    .build_conditional_branch(condition_result, do_bb, rest_bb)?;

                // Do block
                ctx.builder.position_at_end(do_bb);
                ctx.push_scope(None, None, Some((cond_bb, rest_bb)));
                cond.compile_block(ctx)?;
                ctx.builder.build_unconditional_branch(cond_bb)?;
                ctx.pop_scope();

                // Done block (just to jump to the end)
                ctx.builder.position_at_end(rest_bb);
            }
            Self::For {
                init,
                direction,
                limit,
                block,
            } => {
                // eprintln!("Statement - For");

                let assignment = match init {
                    Expression::Binary { op, lhs, .. } => match op {
                        Operator::Becomes => lhs,
                        _ => {
                            return Err(CompilerError::General(format!(
                                "No variable specified in the initial for-loop expression"
                            )));
                        }
                    },
                    Expression::Variable(_) => init,
                    _ => {
                        return Err(CompilerError::General(format!(
                            "No variable specified in the initial for-loop expression"
                        )));
                    }
                }
                .clone();

                let init_bb = ctx
                    .context
                    .insert_basic_block_after(insert_block, "for_init");
                let cond_bb = ctx
                    .context
                    .insert_basic_block_after(init_bb, "for_condition");
                let loop_bb = ctx.context.insert_basic_block_after(cond_bb, "for_loop");
                let increment_bb = ctx
                    .context
                    .insert_basic_block_after(loop_bb, "for_increment");
                let rest_bb = ctx
                    .context
                    .insert_basic_block_after(increment_bb, "for_rest");

                ctx.builder.build_unconditional_branch(init_bb)?;
                // Initialization
                ctx.builder.position_at_end(init_bb);
                init.compile(ctx)?;
                ctx.builder.build_unconditional_branch(cond_bb)?;

                // Condition
                ctx.builder.position_at_end(cond_bb);
                let compare_operator = match direction {
                    Direction::To => Operator::Le,
                    Direction::Downto => Operator::Ge,
                };
                let condition_expr = Expression::Binary {
                    op: compare_operator,
                    lhs: Box::new(assignment.clone()),
                    rhs: Box::new(limit.clone()),
                };

                let condition_result = condition_expr.compile(ctx)?.value.into_int_value();
                ctx.builder
                    .build_conditional_branch(condition_result, loop_bb, rest_bb)?;

                // Loop
                ctx.builder.position_at_end(loop_bb);
                ctx.push_scope(None, None, Some((cond_bb, rest_bb)));
                block.compile(ctx)?;
                ctx.pop_scope();
                ctx.builder.build_unconditional_branch(increment_bb)?;

                // Increment
                ctx.builder.position_at_end(increment_bb);
                let increment_operator = match direction {
                    Direction::To => Operator::Plus,
                    Direction::Downto => Operator::Minus,
                };
                let plus_one_expr = Expression::Binary {
                    op: increment_operator,
                    lhs: Box::new(assignment.clone()),
                    rhs: Box::new(Literal::Integer(1).into()),
                };
                let increment_expr = Expression::Binary {
                    op: Operator::Becomes,
                    lhs: Box::new(assignment),
                    rhs: Box::new(plus_one_expr),
                };
                increment_expr.compile(ctx)?;
                ctx.builder.build_unconditional_branch(cond_bb)?;

                ctx.builder.position_at_end(rest_bb);
            }
            Self::Break => {
                // eprintln!("Statement - Break");
                let (_, end) = ctx.get_current_loop_blocks()?;
                ctx.builder.build_unconditional_branch(end)?;
            }
            Self::Continue => {
                // eprintln!("Statement - Continue");
                let (start, _) = ctx.get_current_loop_blocks()?;
                ctx.builder.build_unconditional_branch(start)?;
            }
            Self::Exit { return_expression } => {
                // eprintln!("Statement - Exit");
                let return_bb = ctx.get_current_return();

                if let Some(return_expression) = return_expression {
                    let return_symbol = ctx.get_return_symbol()?;
                    let set_return_expr = Expression::Binary {
                        op: Operator::Becomes,
                        lhs: Box::new(Expression::Variable(Assignable {
                            identifier: return_symbol.name.clone(),
                            postfix: None,
                        })),
                        rhs: Box::new(return_expression.clone()),
                    };

                    set_return_expr.compile(ctx)?;
                }

                ctx.builder.build_unconditional_branch(return_bb)?;
            }
        };

        Ok(())
    }
}

impl Expression {
    fn compile<'ctx: 'ir, 'ir>(&self, ctx: &Ctx<'ctx, 'ir>) -> GenResult<'ir> {
        Ok(match self {
            Self::Literal(lit) => {
                // eprintln!("Expression - Literal {:?}", lit);
                lit.compile(ctx)?
            }
            Self::Variable(var) => {
                // eprintln!("Expression - Variable {:?}", var);
                var.compile(ctx)?
            }
            Self::Call { name, params } => {
                // eprintln!("Expression - Call {}", name);

                let (function_name, value_params): (String, Vec<Value<'ir>>) = match name.as_str() {
                    "write" | "writeln" | "print" | "println" => {
                        if params.len() != 1 {
                            return Err(CompilerError::General(format!(
                                "{} accepts only one parameter!",
                                name
                            )));
                        }

                        let first_param = params.first().unwrap().compile(ctx)?.dereference(ctx)?;
                        let param_type = first_param.mila_type.to_string();

                        // Alias print to write
                        let name = match name.as_str() {
                            "print" => "write",
                            "println" => "writeln",
                            name => name,
                        };

                        let real_name = format!("{}_{}", name, param_type);

                        (real_name, vec![first_param])
                    }
                    "readln" => {
                        if params.len() != 1 {
                            return Err(CompilerError::General(format!(
                                "{} accepts only one parameter!",
                                name
                            )));
                        }

                        let first_param = params.first().unwrap().compile(ctx)?;

                        let param_type = first_param.mila_type.to_string();
                        let real_name = format!("{}_{}", name, param_type);

                        (real_name, vec![first_param])
                    }
                    "inc" | "dec" => {
                        if params.len() != 1 {
                            return Err(CompilerError::General(format!(
                                "{} accepts only one parameter!",
                                name
                            )));
                        }

                        let constant: i64 = match name.as_str() {
                            "inc" => 1,
                            "dec" => -1,
                            _ => 1,
                        };

                        let first_param = params.first().unwrap().compile(ctx)?;
                        let first_deref = first_param.clone().dereference(ctx)?;

                        let result = match first_deref.mila_type {
                            Type::Integer => ctx
                                .builder
                                .build_int_add(
                                    first_deref.value.into_int_value(),
                                    ctx.context.i64_type().const_int(constant as u64, true),
                                    "inc/dec",
                                )?
                                .as_basic_value_enum(),
                            Type::Float => ctx
                                .builder
                                .build_float_add(
                                    first_deref.value.into_float_value(),
                                    ctx.context.f64_type().const_float(constant as f64),
                                    "inc/dec",
                                )?
                                .as_basic_value_enum(),
                            _ => {
                                return Err(CompilerError::Unsupported(format!(
                                    "Can't increment/decrement variable of type {:?}",
                                    first_deref.mila_type
                                )));
                            }
                        };

                        ctx.builder
                            .build_store(first_param.value.into_pointer_value(), result)?;

                        return Ok(Value::from(result, first_deref.mila_type));
                    }
                    _ => {
                        let mut value_params: Vec<Value<'ir>> = Vec::new();
                        for param in params {
                            let value = param.compile(ctx)?.dereference(ctx)?;
                            // eprintln!("Call param {}", value.value.get_type().to_string());
                            value_params.push(value);
                        }

                        (name.to_string(), value_params)
                    }
                };

                let function = ctx.get_function(&function_name)?;

                // Check correct number of parameters
                if function.parameters.len() != value_params.len() {
                    return Err(CompilerError::General(format!(
                        "Invalid number of parameters passed into routine {}()",
                        name
                    )));
                }

                // Try to cast parameters to their correct types
                let mut converted_params: Vec<Value<'ir>> = Vec::new();
                for (value_param, function_param) in value_params.iter().zip(&function.parameters) {
                    let converted = value_param.cast_to(ctx, &function_param.1)?;
                    converted_params.push(converted);
                }

                // Check if parameter types are correct
                for (llvm_param, function_param) in
                    converted_params.iter().zip(function.ptr.get_param_iter())
                {
                    if llvm_param.value.get_type() != function_param.get_type() {
                        return Err(CompilerError::General(format!(
                            "Invalid parameter type passed into {} (passed: {}, should be: {})",
                            self.print(0),
                            llvm_param.value.get_type().to_string(),
                            function_param.get_type().to_string()
                        )));
                    }
                }

                let llvm_meta_params = converted_params
                    .into_iter()
                    .map(|param| {
                        BasicMetadataValueEnum::try_from(param.value).map_err(|_| {
                            CompilerError::General(format!("Couldn't convert parameters"))
                        })
                    })
                    .collect::<Result<Vec<_>, CompilerError>>()?;

                let call = ctx.builder.build_call(
                    function.ptr,
                    llvm_meta_params.as_slice(),
                    "expr_call",
                )?;

                let call_llvm = call.try_as_basic_value();
                match call_llvm {
                    Either::Left(llvm_value) => Value::from(
                        llvm_value,
                        function
                            .return_type
                            .clone()
                            .expect("Function should have a return type"),
                    ),
                    Either::Right(_) => Value::from(
                        ctx.context.i64_type().const_zero().as_basic_value_enum(),
                        Type::Integer,
                    ),
                }
            }
            Self::Unary { op, expr } => {
                // eprintln!("Expression - Unary {:?}", op);
                let value = expr.compile(ctx)?.dereference(ctx)?;

                match op {
                    Operator::Integer | Operator::Float | Operator::Boolean | Operator::String => {
                        let target: Type = op.try_into()?;
                        let targeted = value.cast_to(ctx, &target)?;
                        targeted
                    }
                    Operator::Not => {
                        let int_value = value.cast_to(ctx, &Type::Integer)?;
                        let llvm_value = ctx
                            .builder
                            .build_not(int_value.value.into_int_value(), "not")?
                            .as_basic_value_enum();

                        Value::from(llvm_value, Type::Boolean)
                    }
                    Operator::Plus => expr.compile(ctx)?,
                    Operator::Minus => {
                        let llvm_value = match value.value.get_type() {
                            BasicTypeEnum::IntType(_) => ctx
                                .builder
                                .build_int_sub(
                                    ctx.context.i64_type().const_zero(),
                                    value.value.into_int_value(),
                                    "minus",
                                )?
                                .as_basic_value_enum(),
                            BasicTypeEnum::FloatType(_) => ctx
                                .builder
                                .build_float_neg(value.value.into_float_value(), "minus")?
                                .as_basic_value_enum(),
                            llvm_type => {
                                return Err(CompilerError::Unsupported(format!(
                                    "Can't use the unary minus operator on {:?}",
                                    llvm_type
                                )));
                            }
                        };
                        Value::from(llvm_value, value.mila_type)
                    }
                    _ => {
                        return Err(CompilerError::NotImplemented(format!(
                            "Unary operation for {:?} is not implemented",
                            op
                        )));
                    }
                }
            }
            Self::Binary { op, lhs, rhs } => {
                // eprintln!("Expression - Binary {:?}", op);
                let left = lhs.compile(ctx)?;
                let right = rhs.compile(ctx)?;

                if *op == Operator::Becomes {
                    let variable = lhs.extract_variable()?;
                    let symbol = ctx.get_symbol(&variable.identifier)?;

                    // Check if we can assign into this variable
                    if symbol.constant {
                        return Err(CompilerError::General(format!(
                            "Can't modify constant variable {}!",
                            lhs.print(0)
                        )));
                    }

                    if !left.value.is_pointer_value() {
                        return Err(CompilerError::General(format!(
                            "Left side of assignment is not a pointer but {}",
                            left.value.get_type().to_string()
                        )));
                    }

                    // Cast to the correct type if possible
                    let right = if left.mila_type != right.mila_type {
                        right.cast_to(ctx, &left.mila_type)?
                    } else {
                        right
                    };

                    let left_ptr = left.value.into_pointer_value();

                    let right = right.dereference(ctx)?;
                    ctx.builder.build_store(left_ptr, right.value)?;
                    // Assignment value result
                    return Ok(right);
                }

                let left = left.dereference(ctx)?;
                let right = right.dereference(ctx)?;

                match op {
                    Operator::Plus
                    | Operator::Minus
                    | Operator::Mult
                    | Operator::Div
                    | Operator::Mod => {
                        let (left, right) = left.cast_to_same(ctx, right)?;

                        let result = match left.value.get_type() {
                            BasicTypeEnum::IntType(_) => {
                                let l = left.value.into_int_value();
                                let r = right.value.into_int_value();

                                match op {
                                    Operator::Plus => ctx.builder.build_int_add(l, r, "op_add")?,
                                    Operator::Minus => {
                                        ctx.builder.build_int_sub(l, r, "op_minus")?
                                    }
                                    Operator::Mult => ctx.builder.build_int_mul(l, r, "op_mult")?,
                                    Operator::Div => {
                                        ctx.builder.build_int_signed_div(l, r, "op_div")?
                                    }
                                    Operator::Mod => {
                                        ctx.builder.build_int_signed_rem(l, r, "op_div")?
                                    }
                                    _ => panic!("Operator matched but then not?"),
                                }
                                .as_basic_value_enum()
                            }
                            BasicTypeEnum::FloatType(_) => {
                                let l = left.value.into_float_value();
                                let r = right.value.into_float_value();

                                match op {
                                    Operator::Plus => {
                                        ctx.builder.build_float_add(l, r, "op_add")?
                                    }
                                    Operator::Minus => {
                                        ctx.builder.build_float_sub(l, r, "op_minus")?
                                    }
                                    Operator::Mult => {
                                        ctx.builder.build_float_mul(l, r, "op_mult")?
                                    }
                                    Operator::Div => ctx.builder.build_float_div(l, r, "op_div")?,
                                    Operator::Mod => ctx.builder.build_float_rem(l, r, "op_div")?,
                                    _ => panic!("Operator matched but then not?"),
                                }
                                .as_basic_value_enum()
                            }
                            llvm_type => {
                                return Err(CompilerError::NotImplemented(format!(
                                    "Type {} is not supported for operator {:?}",
                                    llvm_type, op
                                )));
                            }
                        };

                        Value::from(result, left.mila_type)
                    }
                    Operator::And | Operator::Or | Operator::Xor => {
                        // Cast to boolean if possible
                        let left = left.cast_to(ctx, &Type::Boolean)?;
                        let right = right.cast_to(ctx, &Type::Boolean)?;

                        let l = left.value.into_int_value();
                        let r = right.value.into_int_value();

                        let result = match op {
                            Operator::And => ctx.builder.build_and(l, r, "op_and")?,
                            Operator::Or => ctx.builder.build_or(l, r, "op_or")?,
                            Operator::Xor => ctx.builder.build_xor(l, r, "op_xor")?,
                            _ => panic!("Operator matched but then not?"),
                        }
                        .as_basic_value_enum();

                        Value::from(result, Type::Boolean)
                    }
                    Operator::Eq
                    | Operator::Ne
                    | Operator::Lt
                    | Operator::Le
                    | Operator::Gt
                    | Operator::Ge => {
                        let (left, right) = left.cast_to_same(ctx, right)?;

                        let result = match left.value.get_type() {
                            BasicTypeEnum::IntType(_) => {
                                let l = left.value.into_int_value();
                                let r = right.value.into_int_value();

                                ctx.builder
                                    .build_int_compare(op.try_into()?, l, r, "int_cmp")?
                                    .as_basic_value_enum()
                            }
                            BasicTypeEnum::FloatType(_) => {
                                let l = left.value.into_float_value();
                                let r = right.value.into_float_value();

                                ctx.builder
                                    .build_float_compare(op.try_into()?, l, r, "float_cmp")?
                                    .as_basic_value_enum()
                            }
                            llvm_type => {
                                return Err(CompilerError::NotImplemented(format!(
                                    "Type {} is not supported for operator {:?}",
                                    llvm_type, op
                                )));
                            }
                        };

                        Value::from(result, Type::Boolean)
                    }
                    _ => {
                        // eprintln!("Tried to use {:#?}", op);
                        return Err(CompilerError::NotImplemented(format!(
                            "Binary operation for {:?} is not implemented",
                            op
                        )));
                    }
                }
            }
        })
    }

    pub fn extract_variable(&self) -> Result<Assignable, CompilerError> {
        Ok(match self {
            Expression::Binary { op, lhs, .. } => match op {
                Operator::Becomes => lhs.extract_variable()?,
                _ => {
                    return Err(CompilerError::General(format!(
                        "No variable specified in {}",
                        self.print(0)
                    )));
                }
            },
            Expression::Variable(ass) => ass.clone(),
            _ => {
                return Err(CompilerError::General(format!(
                    "No variable specified in {}",
                    self.print(0)
                )));
            }
        })
    }
}

impl Literal {
    fn compile<'ctx: 'ir, 'ir>(&self, ctx: &Ctx<'ctx, 'ir>) -> GenResult<'ir> {
        let value = match self {
            Literal::Integer(int) => {
                let lit = ctx.context.i64_type().const_int(*int as u64, true);
                lit.set_name("literal_integer");
                lit.into()
            }
            Literal::Float(flt) => {
                let lit = ctx.context.f64_type().const_float(*flt);
                lit.set_name("literal_float");
                lit.into()
            }
            Literal::Boolean(bool) => {
                let lit = match bool {
                    true => ctx.context.bool_type().const_all_ones(),
                    false => ctx.context.bool_type().const_zero(),
                };
                lit.set_name("literal_boolean");
                lit.into()
            }
            Literal::String(str) => {
                let global = ctx.builder.build_global_string_ptr(str, "glob_string")?;

                // Local variable that references the global one
                // otherwise we get segfault
                let literal = ctx.builder.build_alloca(
                    ctx.context.ptr_type(AddressSpace::default()),
                    "literal_string",
                )?;

                ctx.builder.build_store(literal, global)?;

                literal.as_basic_value_enum()
            }
        };

        Ok(Value::from(value, self.into()))
    }

    pub fn llvm_value<'ctx: 'ir, 'ir>(
        &self,
        ctx: &Ctx<'ctx, 'ir>,
    ) -> Result<BasicValueEnum<'ir>, CompilerError> {
        Ok(match self {
            Literal::Integer(int) => {
                let lit = ctx.context.i64_type().const_int(*int as u64, true);
                lit.set_name("literal_integer");
                lit.as_basic_value_enum()
            }
            Literal::Float(flt) => {
                let lit = ctx.context.f64_type().const_float(*flt);
                lit.set_name("literal_float");
                lit.as_basic_value_enum()
            }
            Literal::Boolean(bool) => {
                let lit = match bool {
                    true => ctx.context.bool_type().const_all_ones(),
                    false => ctx.context.bool_type().const_zero(),
                };
                lit.set_name("literal_boolean");
                lit.as_basic_value_enum()
            }
            Literal::String(str) => ctx
                .builder
                .build_global_string_ptr(str, "literal_string")?
                .as_basic_value_enum(),
        })
    }

    pub fn llvm_type<'ctx: 'ir, 'ir>(&self, ctx: &Ctx<'ctx, 'ir>) -> BasicTypeEnum<'ctx> {
        match self {
            Literal::Integer(_) => ctx.context.i64_type().into(),
            Literal::Float(_) => ctx.context.f64_type().into(),
            Literal::Boolean(_) => ctx.context.bool_type().into(),
            Literal::String(_) => ctx.context.ptr_type(AddressSpace::default()).into(),
        }
    }
}

impl Assignable {
    fn compile<'ctx: 'ir, 'ir>(&self, ctx: &Ctx<'ctx, 'ir>) -> GenResult<'ir> {
        // eprintln!("Assignable {:?}", self);
        let symb: &Symbol<'ir> = ctx.get_symbol(&self.identifier)?;

        Ok(match self.postfix.as_ref() {
            Some(index_expr) => match &symb.var_type {
                Type::Array(range, item_type) => {
                    // eprintln!("Assignable - Array {:?}", symb.var_type);
                    // let llvm_item_type = item_type.llvm_type(ctx);

                    let index = index_expr
                        .compile(ctx)?
                        .dereference(ctx)?
                        .cast_to(ctx, &Type::Integer)?;

                    let llvm_index: IntValue<'ir> = index.value.try_into().or(Err(
                        CompilerError::InvalidType(index.value.get_type().to_string()),
                    ))?;

                    let offset = ctx.context.i64_type().const_int(-range.start as u64, true);

                    let absolute_index =
                        ctx.builder
                            .build_int_add(llvm_index, offset, "absolute_index")?;

                    // I want to die
                    // https://llvm.org/docs/GetElementPtr.html
                    let ptr = unsafe {
                        ctx.builder.build_gep(
                            symb.var_type.llvm_type(ctx),
                            symb.ptr,
                            // This is very weird
                            // https://llvm.org/docs/GetElementPtr.html#id5
                            &[absolute_index.get_type().const_zero(), absolute_index],
                            "gep",
                        )?
                    };

                    Value::from(ptr.as_basic_value_enum(), *item_type.clone())
                }
                _ => return Err(CompilerError::IndexAccessOnBasicType),
            },
            None => Value::from(symb.ptr.as_basic_value_enum(), symb.var_type.clone()),
        })
    }
}
