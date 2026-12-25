//! Python extraction checks.

use super::*;

#[test]
fn python_extraction_wraps_decorators_and_groups_imports() {
    let source = "\
import os
import os.path
from pathlib import Path
from .utils import helper

# Module note
LIMIT = 10

@cache
def compute(x: int) -> int:
    \"\"\"Compute value.
    keep indent
    \"\"\"
    temp = x + LIMIT
    return temp  # trailing

@dataclass
class Point:
    x: int = 0
    def norm(self) -> int:
        return self.x
";
    let forest = forest_for_path("src/compute.py", source);
    assert!(
        forest.diagnostics().is_empty(),
        "{:?}",
        forest.diagnostics()
    );

    let compute = named(&forest, "compute");
    let compute_entity = forest.entity(compute);
    assert_eq!(compute_entity.category, EntityCategory::Callable);
    assert_eq!(compute_entity.syntax_kind.as_ref(), "function_definition");
    let compute_full = forest.source_text(FileId(0), compute_entity.extent.full);
    assert!(compute_full.starts_with("@cache\ndef compute"));
    assert!(compute_full.ends_with("# trailing"));

    let point = named(&forest, "Point");
    assert_eq!(
        forest.entity(point).syntax_kind.as_ref(),
        "class_definition"
    );
    assert!(
        forest
            .source_text(FileId(0), forest.entity(point).extent.full)
            .starts_with("@dataclass\nclass Point")
    );
    assert_eq!(forest.parent(named(&forest, "norm")), Some(point));

    assert_eq!(
        forest.entity(named(&forest, "LIMIT")).category,
        EntityCategory::Binding
    );
    assert!(
        !forest
            .entities()
            .iter()
            .any(|e| e.name.as_deref() == Some("temp"))
    );

    let imports: Vec<_> = forest
        .entities()
        .iter()
        .filter(|e| e.category == EntityCategory::Import)
        .collect();
    assert_eq!(imports.len(), 3, "{imports:#?}");
    assert_eq!(imports[0].name.as_deref(), Some("os"));
    assert_eq!(imports[1].name.as_deref(), Some("pathlib"));
    assert_eq!(imports[2].name.as_deref(), Some(".utils"));

    assert!(
        forest
            .tokens(FileId(0))
            .iter()
            .any(|t| t.class == TokenClass::Comment)
    );
}

#[test]
fn bare_annotated_bindings_and_class_fields_are_extracted() {
    let source = "VERSION: str\n\nclass Point:\n    x: int\n    y: int = 0\n";
    let forest = forest_for_path("src/types.pyi", source);
    assert_eq!(
        forest.entity(named(&forest, "VERSION")).category,
        EntityCategory::Binding
    );
    let point = named(&forest, "Point");
    for field in ["x", "y"] {
        let id = named(&forest, field);
        assert_eq!(
            forest.entity(id).category,
            EntityCategory::Member,
            "{field}"
        );
        assert_eq!(forest.parent(id), Some(point), "{field}");
    }
}
