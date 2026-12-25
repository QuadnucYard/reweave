; Typst entity selection for Reweave.

(let_binding
  name: (identifier) @name
  parameters: (parameters)
  value: (_) @body) @entity.callable

(let_binding
  name: (identifier) @name
  value: (_) @body) @entity.binding

(let_binding
  pattern: (identifier) @name
  value: (_) @body) @entity.binding

(let_binding
  name: (identifier) @name) @entity.binding

(let_binding
  pattern: (identifier) @name) @entity.binding

(module_import) @entity.import

(module_include) @entity.import

(heading) @entity.other

(set_rule
  target: (_) @name) @entity.other

(show_rule
  selector: (_) @name
  transform: (_) @body) @entity.other

(show_rule
  transform: (_) @body) @entity.other
