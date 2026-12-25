; Python entity selection for Reweave.

(function_definition
  name: (identifier) @name
  body: (block) @body) @entity.callable

(class_definition
  name: (identifier) @name
  body: (block) @body) @entity.type

(type_alias_statement
  left: (type
    (identifier) @name)
  right: (_) @body) @entity.type

(module
  (expression_statement
    (assignment
      left: (identifier) @name
      right: (_) @body)) @entity.binding)

(module
  (expression_statement
    (assignment
      left: (identifier) @name)) @entity.binding)

(class_definition
  body: (block
    (expression_statement
      (assignment
        left: (identifier) @name)) @entity.member))

(import_statement) @entity.import

(import_from_statement) @entity.import

(future_import_statement) @entity.import
