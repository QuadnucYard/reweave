//! Typst extraction checks.

use super::*;

#[test]
fn typst_extraction_wraps_code_prefix_and_groups_imports() {
    let source = "\
#import \"utils.typ\": foo
#import \"utils.typ\": bar
#include \"chapter1.typ\"

#set text(size: 11pt)
#show heading: set text(weight: \"bold\")

= Introduction

/// Greet a reader.
#let greet(name) = [
  Hello, #name!
]

#let version = \"1.0\"

```rust
fn main() {
    println!(\"hi\");
}
```
";
    let forest = forest_for_path("paper/main.typ", source);
    assert!(
        forest.diagnostics().is_empty(),
        "{:?}",
        forest.diagnostics()
    );

    let greet = named(&forest, "greet");
    let greet_entity = forest.entity(greet);
    assert_eq!(greet_entity.category, EntityCategory::Callable);
    assert_eq!(greet_entity.syntax_kind.as_ref(), "let_binding");
    let greet_full = forest.source_text(FileId(0), greet_entity.extent.full);
    assert!(greet_full.starts_with("/// Greet a reader.\n#let greet"));

    let version = named(&forest, "version");
    assert_eq!(forest.entity(version).category, EntityCategory::Binding);
    assert!(
        forest
            .source_text(FileId(0), forest.entity(version).extent.full)
            .starts_with("#let version")
    );

    let imports: Vec<_> = forest
        .entities()
        .iter()
        .filter(|e| e.category == EntityCategory::Import)
        .collect();
    assert_eq!(imports.len(), 2, "{imports:#?}");
    assert_eq!(imports[0].name.as_deref(), Some("utils.typ"));
    assert_eq!(imports[1].name.as_deref(), Some("chapter1.typ"));

    assert!(
        forest
            .tokens(FileId(0))
            .iter()
            .any(|t| t.class == TokenClass::Literal
                && forest.source_text(FileId(0), t.range).contains("println!"))
    );
}

#[test]
fn block_comment_does_not_attach_as_typst_doc_comment() {
    let source = "/** Ordinary block comment. */\n#let item = 1\n";
    let forest = forest_for_path("paper/note.typ", source);
    let item = named(&forest, "item");
    let full = forest.source_text(FileId(0), forest.entity(item).extent.full);
    assert_eq!(full, "#let item = 1");
}

#[test]
fn adjacent_import_and_include_of_same_path_stay_distinct() {
    let source = "#import \"shared.typ\": helper\n#include \"shared.typ\"\n";
    let forest = forest_for_path("paper/deps.typ", source);
    let imports: Vec<_> = forest
        .entities()
        .iter()
        .filter(|e| e.category == EntityCategory::Import)
        .collect();
    assert_eq!(imports.len(), 2, "{imports:#?}");
    assert_eq!(imports[0].name.as_deref(), Some("shared.typ"));
    assert_eq!(imports[1].name.as_deref(), Some("shared.typ"));
}
