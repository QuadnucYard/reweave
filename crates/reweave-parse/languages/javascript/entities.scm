; JavaScript and JSX entity selection for Reweave.

(function_declaration
  name: (identifier) @name
  body: (statement_block) @body) @entity.callable

(generator_function_declaration
  name: (identifier) @name
  body: (statement_block) @body) @entity.callable

(class_declaration
  name: (identifier) @name
  body: (class_body) @body) @entity.type

(method_definition
  name: (_) @name
  body: (statement_block) @body) @entity.callable

(field_definition
  property: (_) @name) @entity.member

(program
  (lexical_declaration
    (variable_declarator
      name: (identifier) @name
      value: (arrow_function
        body: (_) @body))) @entity.callable)

(program
  (lexical_declaration
    (variable_declarator
      name: (identifier) @name
      value: (function_expression
        body: (_) @body))) @entity.callable)

(program
  (lexical_declaration
    (variable_declarator
      name: (identifier) @name)) @entity.binding)

(program
  (variable_declaration
    (variable_declarator
      name: (identifier) @name)) @entity.binding)

(export_statement
  declaration: (lexical_declaration
    (variable_declarator
      name: (identifier) @name
      value: (arrow_function
        body: (_) @body))) @entity.callable)

(export_statement
  declaration: (lexical_declaration
    (variable_declarator
      name: (identifier) @name
      value: (function_expression
        body: (_) @body))) @entity.callable)

(export_statement
  declaration: (lexical_declaration
    (variable_declarator
      name: (identifier) @name)) @entity.binding)

(export_statement
  declaration: (variable_declaration
    (variable_declarator
      name: (identifier) @name)) @entity.binding)

(import_statement) @entity.import

(export_statement
  source: (string)) @entity.import
