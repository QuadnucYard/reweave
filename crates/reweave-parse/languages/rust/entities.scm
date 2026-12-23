; Rust entity selection for Reweave.
;
; Capture semantics:
;   @entity.<category>  the review-worthy node (required, one per pattern)
;   @name               declared name within the node
;   @body               body region, used for matching features
;   @owner              syntactic owner hint (for example an impl target)
;
; Extent expansion (doc comments, attributes, trailing comments) is applied by
; the profile interpreter, not by this query.

(function_item
  name: (identifier) @name
  body: (block) @body) @entity.callable

(struct_item
  name: (type_identifier) @name
  body: (field_declaration_list) @body) @entity.type

(enum_item
  name: (type_identifier) @name
  body: (enum_variant_list) @body) @entity.type

(trait_item
  name: (type_identifier) @name
  body: (declaration_list) @body) @entity.type

(union_item
  name: (type_identifier) @name
  body: (field_declaration_list) @body) @entity.type

(type_item
  name: (type_identifier) @name) @entity.type

(associated_type
  name: (type_identifier) @name) @entity.type

(impl_item
  type: (_) @owner
  body: (declaration_list) @body) @entity.container

(mod_item
  name: (identifier) @name
  body: (declaration_list) @body) @entity.container

(mod_item
  name: (identifier) @name) @entity.container

(enum_variant
  name: (identifier) @name) @entity.member

(field_declaration
  name: (field_identifier) @name) @entity.member

(const_item
  name: (identifier) @name) @entity.binding

(static_item
  name: (identifier) @name) @entity.binding

(use_declaration) @entity.import

(macro_definition
  name: (identifier) @name) @entity.macro

(function_signature_item
  name: (identifier) @name) @entity.callable

(struct_item
  name: (type_identifier) @name) @entity.type

(enum_variant
  name: (identifier) @name
  body: (field_declaration_list) @body) @entity.member
