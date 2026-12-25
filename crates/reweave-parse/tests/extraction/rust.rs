//! Rust extraction and ownership checks.

use super::*;

fn forest_for(source: &str) -> SourceForest {
    forest_for_path("src/parser.rs", source)
}

const SOURCE: &str = r#"//! module documentation
//! second line

use crate::Token;

/// Parses an expression.
#[inline]
pub fn parse_expr(&self) -> Expr {
    self.parse_primary()
}

// detached TODO comment

fn recover() {}

struct Parser {
    tokens: Vec<Token>,
}

enum Type {
    Named(Name),
    Tuple(Vec<Type>),
}

impl Parser {
    fn helper(&self) {}
}

mod inner {
    fn nested() {}
}
"#;

#[test]
fn body_comments_are_emitted_as_full_comment_tokens() {
    let forest = forest_for("fn sample() {\n    // Body note.\n    let value = 1;\n}\n");
    let file = FileId(0);
    let bytes = &forest.file(file).bytes;
    let comments: Vec<&str> = forest
        .tokens(file)
        .iter()
        .filter(|token| token.class == TokenClass::Comment)
        .map(|token| std::str::from_utf8(&bytes[token.range.as_usize()]).unwrap())
        .collect();
    assert_eq!(comments, vec!["// Body note."]);
}

#[test]
fn inner_doc_comments_do_not_attach_to_the_following_item() {
    let source = "//! Module documentation.\n//! Second line.\n\npub use crate::Thing;\n";
    let forest = forest_for(source);
    let import = forest
        .entities()
        .iter()
        .find(|entity| entity.category == EntityCategory::Import)
        .expect("import entity");
    assert!(
        import.extent.full.start >= import.extent.core.start,
        "{:?}",
        import.extent
    );
    assert_ne!(
        import.extent.full,
        forest.entity(forest.root(FileId(0))).extent.full,
    );
}

#[test]
fn extraction_is_lossless_and_respects_boundaries() {
    let forest = forest_for(SOURCE);
    assert!(
        forest.diagnostics().is_empty(),
        "{:?}",
        forest.diagnostics()
    );

    let parse_expr = named(&forest, "parse_expr");
    let full = forest.entity(parse_expr).extent.full;
    let text = forest.source_text(FileId(0), full);
    assert!(
        text.starts_with("/// Parses an expression.\n#[inline]"),
        "{text}"
    );
    assert_eq!(forest.entity(parse_expr).role, MatchRole::Global);

    let recover = named(&forest, "recover");
    let text = forest.source_text(FileId(0), forest.entity(recover).extent.full);
    assert_eq!(text, "fn recover() {}");
    assert!(!text.contains("TODO"));

    let parser = named(&forest, "Parser");
    assert_eq!(forest.entity(parser).category, EntityCategory::Type);
    let tokens = named(&forest, "tokens");
    assert_eq!(forest.entity(tokens).role, MatchRole::ParentLocal);
    assert_eq!(forest.parent(tokens), Some(parser));

    let ty = named(&forest, "Type");
    let variants: Vec<&str> = forest
        .children(ty)
        .filter_map(|child| forest.entity_name(child))
        .collect();
    assert_eq!(variants, ["Named", "Tuple"]);

    let inner = named(&forest, "inner");
    let nested = named(&forest, "nested");
    assert_eq!(forest.parent(nested), Some(inner));
    assert!(forest.is_ancestor(inner, nested));

    let helper = named(&forest, "helper");
    let impls: Vec<EntityId> = forest
        .entities()
        .iter()
        .enumerate()
        .filter_map(|(index, entity)| {
            (entity.category == EntityCategory::Container
                && entity.owner.as_deref() == Some("Parser"))
            .then_some(EntityId(index as u32))
        })
        .collect();
    assert_eq!(impls.len(), 1);
    assert_eq!(forest.parent(helper), Some(impls[0]));
    assert_eq!(forest.entity(helper).role, MatchRole::Global);
}

#[test]
fn associated_items_are_parent_local() {
    let source = r#"
type Top = u8;

impl Thing {
    type Item = u8;
    const LIMIT: usize = 1;
}

trait Behavior {
    type Output;
}
"#;
    let forest = forest_for(source);
    let top = named(&forest, "Top");
    let item = named(&forest, "Item");
    let limit = named(&forest, "LIMIT");
    let output = named(&forest, "Output");
    assert_eq!(forest.entity(top).role, MatchRole::Global);
    assert_eq!(forest.entity(item).role, MatchRole::ParentLocal);
    assert_eq!(forest.entity(limit).role, MatchRole::ParentLocal);
    assert_eq!(forest.entity(output).role, MatchRole::ParentLocal);
}

#[test]
fn consecutive_imports_form_one_group() {
    let source = "use a::b;\nuse a::c;\nuse b::d;\n\nfn f() {}\n";
    let forest = forest_for(source);
    let imports: Vec<_> = forest
        .entities()
        .iter()
        .filter(|entity| entity.category == EntityCategory::Import)
        .collect();
    assert_eq!(imports.len(), 2, "{imports:#?}");
    assert_eq!(imports[0].syntax_kind.as_ref(), "imports");
    assert_eq!(imports[0].name.as_deref(), Some("a"));
    assert_eq!(imports[1].name.as_deref(), Some("b"));
    let text = forest.source_text(FileId(0), imports[0].extent.full);
    assert_eq!(text.trim_end(), "use a::b;\nuse a::c;");

    let separated = "use a::b;\n\nfn f() {}\n\nuse c::d;\n";
    let forest = forest_for(separated);
    let imports = forest
        .entities()
        .iter()
        .filter(|entity| entity.category == EntityCategory::Import)
        .count();
    assert_eq!(imports, 2);
}

#[test]
fn variant_fields_trait_signatures_and_tuple_structs_have_distinct_extents() {
    let text = "struct Code(u32);\nenum E { Value { x: Code } }\ntrait T { fn read(&self); }\n";
    let forest = forest_for(text);
    assert_eq!(
        forest.parent(named(&forest, "x")),
        Some(named(&forest, "Value"))
    );
    assert_eq!(
        forest.parent(named(&forest, "read")),
        Some(named(&forest, "T"))
    );
    assert_eq!(
        forest.entity_source(named(&forest, "Code")),
        b"struct Code(u32);"
    );
}

#[test]
fn empty_block_comment_does_not_attach_as_doc_comment() {
    let source = "/**/\nfn sample() {}\n";
    let forest = forest_for(source);
    let sample = named(&forest, "sample");
    assert_eq!(forest.entity_source(sample), b"fn sample() {}");
}
