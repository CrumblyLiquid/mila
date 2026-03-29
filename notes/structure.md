# -- General --

Program -> Heading Block :dot:

Heading -> :program: :identifier: :semicolon:

# -- Identifiers --

Variable_name -> :identifier:

Routine_name -> :identifier:

Variable_list -> Variable_name Variable_list_rest

Variable_list_rest -> :comma: Variable_list
Variable_list_rest ->

# -- Scoping --

Block -> Block_declarations Compound_statement

Body -> Block
Body -> Generic_statement :semicolon:

# -- Types --

Complex_type -> Basic_type
Complex_type -> Array_type

Basic_type -> :integer:
Basic_type -> :float:
Basic_type -> :boolean:
Basic_type -> :string:

Array_type -> :array: :lsqrbr: Range :lsqrbr: :of: Basic_type

Range -> Integer_literal :range: Integer_literal

Integer_literal -> :plus: :integer:
Integer_literal -> :minus: :integer:
Integer_literal -> :integer:

Literal -> Number_literal
Literal -> :string_val:
Literal -> Boolean_literal

Boolean_literal -> :true:
Boolean_literal -> :false:

Number_literal -> :plus: :number:
Number_literal -> :minus: :number:
Number_literal -> :number:

# -- Block_declarations --

Block_declarations -> Variable_declarations Block_declarations
Block_declarations -> Constant_declarations Block_declarations
Block_declarations -> Routine_declaration Block_declarations
Block_declarations ->

Variable_declarations -> :var: Inner_variable_declaration

Inner_variable_declaration -> Variable_list :colon: Complex_type :semicolon: Inner_variable_declaration
Inner_variable_declaration ->

Constant_declarations -> :const: Inner_constant_declaration

Inner_constant_declaration -> Variable_name :assign: Literal :semicolon: Inner_constant_declaration
Inner_constant_declaration ->

Routine_declaration -> Procedure_declaration
Routine_declaration -> Function_declaration

Procedure_declaration -> :procedure: Routine_middle_declaration Routine_end_declaration

Function_declaration -> :function: Routine_middle_declaration :colon: Complex_type Routine_end_declaration

Routine_middle_declaration -> Variable_name :lrndbrk: Routine_declaration_parameter_list :rrndbrk:

### https://www.pilotlogic.com/sitejoom/index.php/wiki/106-wiki/pascal-basics/chapter-3/135-pascal-procedures
Routine_declaration_parameter_list -> Variable_list :colon: Complex_type Routine_declaration_parameter_list_rest

Routine_declaration_parameter_list_rest -> :semicolon: Routine_parameter_list
Routine_declaration_parameter_list_rest ->

Routine_end_declaration -> :forward:
Routine_end_declaration -> Block

# -- Statements --

Statement -> Simple_statement
Statement -> Complex_statement
Statement -> Block

Compound_statement -> :begin: Statement_sequence :end:

Statement_sequence -> Statement Statement_sequence_rest

Statement_sequence_rest -> :semicolon: Statement_sequence_rest_sem
Statement_sequence_rest ->

Statement_sequence_rest_sem -> Statement_sequence
Statement_sequence_rest_sem ->

Generic_statement -> Simple_statement
Generic_statement -> Complex_statement

## - Simple -

# Simple_statement -> :identifier: Simple_statement_rest
Simple_statement -> Expression
Simple_statement -> :break:
Simple_statement -> :continue:
Simple_statement -> :exit: Return_expression

Return_expression -> Expression
Return_expression ->

Simple_statement_rest -> Assignable Becomes_statement_rest
Simple_statement_rest -> Routine_statement

### Support array[index] := expr
Assignable -> :lsqrbrk: Expression :rsqrbrk:
Assignable ->

Becomes_statement_rest -> :becomes: Expression

Routine_statement -> Routine_parameter_list

Routine_parameter_list -> :lrndbrk: Param_list :rrndbrk:

Param_list -> Parameter :comma: Param_list
Param_list ->

Parameter -> Expression

## - Complex -

Complex_statement -> If_statement
Complex_statement -> For_statement
Complex_statement -> While_statement

If_statement -> :if: Expression :then: Body

# If_statement -> :if: Expression :then: Body If_statement_rest

# If_statement_rest -> :else: Body
# If_statement_rest ->

While_statement -> :while: Expression :do: Body

For_statement -> :for: Expression Direction Expression :do: Body

Direction -> :to:
Direction -> :downto:

# -- Expressions --

Expression -> L5

L5 -> L4 ::=: L5

L4 -> L3 L4_rest

L4_rest -> :=: L3 L4_rest
L4_rest -> :<>: L3 L4_rest
L4_rest -> :<=: L3 L4_rest
L4_rest -> :>=: L3 L4_rest
L4_rest -> :<: L3 L4_rest
L4_rest -> :>: L3 L4_rest
L4_rest ->

L3 -> L2 L3_rest

L3_rest -> :+: L2 L3_rest
L3_rest -> :-: L2 L3_rest
L3_rest -> :or: L2 L3_rest
L3_rest -> :xor: L2 L3_rest
L3_rest ->

L2 -> L1 L2_rest

L2_rest -> :*: L1 L2_rest
L2_rest -> :/: L1 L2_rest
L2_rest -> :div: L1 L2_rest
L2_rest -> :mod: L1 L2_rest
L2_rest -> :and: L1 L2_rest
L2_rest ->

L1 -> :not: L1
L1 -> :+: L1
L1 -> :-: L1
L1 -> Complex_type :lrndbrk: Expression :rrndbrk:
L1 -> L0

L0 -> Literal
L0 -> Variable_name Lv
L0 -> :lrndbrk: Expression :rrndbrk:

Lv -> Assignable
Lv -> Routine_parameter_list

