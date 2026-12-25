//! JavaScript and JSX extraction checks.

use super::*;

#[test]
fn javascript_and_jsx_extraction_is_lossless_and_wraps_exports() {
    let source = "\
import { a } from \"react\";
import { b } from \"react\";
import \"./styles.css\";

/** Greeting helper. */
export function greet(name) {
  const local = name.trim();
  return `hello\n    ${local}`;
}

export const arrow = (x) => x + 1;

export class Widget {
  count = 0;
  render() {
    return <div>{this.count}</div>;
  }
}

export { greet as default } from \"./other.js\";
";
    let forest = forest_for_path("src/widget.jsx", source);
    assert!(
        forest.diagnostics().is_empty(),
        "{:?}",
        forest.diagnostics()
    );

    let greet = named(&forest, "greet");
    let greet_entity = forest.entity(greet);
    assert_eq!(greet_entity.category, EntityCategory::Callable);
    assert_eq!(greet_entity.syntax_kind.as_ref(), "function_declaration");
    let greet_full = forest.source_text(FileId(0), greet_entity.extent.full);
    assert!(greet_full.starts_with("/** Greeting helper. */\nexport function greet"));

    let arrow = named(&forest, "arrow");
    assert_eq!(forest.entity(arrow).category, EntityCategory::Callable);
    assert!(
        forest
            .source_text(FileId(0), forest.entity(arrow).extent.full)
            .starts_with("export const arrow")
    );

    assert!(
        !forest
            .entities()
            .iter()
            .any(|e| e.name.as_deref() == Some("local"))
    );

    let widget = named(&forest, "Widget");
    assert_eq!(forest.entity(widget).category, EntityCategory::Type);
    assert_eq!(forest.parent(named(&forest, "render")), Some(widget));
    assert_eq!(forest.parent(named(&forest, "count")), Some(widget));

    let imports: Vec<_> = forest
        .entities()
        .iter()
        .filter(|e| e.category == EntityCategory::Import)
        .collect();
    assert_eq!(imports.len(), 3, "{imports:#?}");
    assert_eq!(imports[0].name.as_deref(), Some("react"));
    assert_eq!(imports[1].name.as_deref(), Some("./styles.css"));
    assert_eq!(imports[2].name.as_deref(), Some("./other.js"));
}

#[test]
fn adjacent_import_and_reexport_from_same_source_stay_distinct() {
    let source = "import { a } from \"./x\";\nexport { a } from \"./x\";\n";
    let forest = forest_for_path("src/reexport.js", source);
    let imports: Vec<_> = forest
        .entities()
        .iter()
        .filter(|e| e.category == EntityCategory::Import)
        .collect();
    assert_eq!(imports.len(), 2, "{imports:#?}");
    assert_eq!(imports[0].name.as_deref(), Some("./x"));
    assert_eq!(imports[1].name.as_deref(), Some("./x"));
}
