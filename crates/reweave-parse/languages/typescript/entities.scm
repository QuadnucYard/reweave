; TypeScript entity selection for Reweave.

(function_declaration
  name: (identifier) @name
  body: (statement_block) @body) @entity.callable

(generator_function_declaration
  name: (identifier) @name
  body: (statement_block) @body) @entity.callable

(function_signature
  name: (identifier) @name) @entity.callable

(class_declaration
  name: (type_identifier) @name
  body: (class_body) @body) @entity.type

(abstract_class_declaration
  name: (type_identifier) @name
  body: (class_body) @body) @entity.type

(interface_declaration
  name: (type_identifier) @name
  body: (interface_body) @body) @entity.type

(type_alias_declaration
  name: (type_identifier) @name
  value: (_) @body) @entity.type

(enum_declaration
  name: (identifier) @name
  body: (enum_body) @body) @entity.type

(enum_assignment
  name: (property_identifier) @name) @entity.member

(enum_body
  name: (property_identifier) @name @entity.member)

(internal_module
  name: (_) @name
  body: (statement_block) @body) @entity.container

(module
  name: (_) @name
  body: (statement_block) @body) @entity.container

(method_definition
  name: (_) @name
  body: (statement_block) @body) @entity.callable

(method_signature
  name: (_) @name) @entity.callable

(abstract_method_signature
  name: (_) @name) @entity.callable

(public_field_definition
  name: (_) @name) @entity.member

(property_signature
  name: (_) @name) @entity.member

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
