//! Integration checks for extraction.

#[path = "extraction/javascript.rs"]
mod javascript;
#[path = "extraction/python.rs"]
mod python;
#[path = "extraction/rust.rs"]
mod rust;
#[path = "extraction/typescript.rs"]
mod typescript;
#[path = "extraction/typst.rs"]
mod typst;

use std::collections::BTreeSet;

use reweave_model::{
    EntityId, FileId, RepoPath, SourceFile, SourceForest, TokenClass,
    entity::{EntityCategory, MatchRole},
    verify::verify_forest,
};
use reweave_parse::{
    ExtractOptions, ExtractionCache, ProfileSet, extract, extract_cached, extract_cached_skipping,
    extract_with,
};

fn forest_for_path(path: &str, source: &str) -> SourceForest {
    let file = SourceFile::new(RepoPath::new(path).unwrap(), source.as_bytes().to_vec());
    let forest = extract(vec![file], &ProfileSet::builtin().unwrap());
    assert!(
        verify_forest(&forest).is_empty(),
        "{path}: {:?}",
        verify_forest(&forest)
    );
    assert_eq!(forest.reconstruct(FileId(0)), source.as_bytes(), "{path}");
    forest
}

fn named(forest: &SourceForest, name: &str) -> EntityId {
    forest
        .entities()
        .iter()
        .enumerate()
        .find_map(|(index, entity)| {
            (entity.name.as_deref() == Some(name)).then_some(EntityId(index as u32))
        })
        .unwrap_or_else(|| panic!("entity `{name}` not found"))
}

const CACHE_SOURCE: &str = "/// Parses an expression.\n#[inline]\npub fn parse_expr(&self) -> Expr {\n    self.parse_primary()\n}\n";

#[test]
fn invalid_syntax_still_reconstructs_exactly() {
    let source = "fn broken( {\n    let x = \n}\n";
    let forest = forest_for_path("src/broken.rs", source);
    assert!(!forest.diagnostics().is_empty());
}

#[test]
fn unsupported_language_is_opaque_but_lossless() {
    let file = SourceFile::new(
        RepoPath::new("script.lua").unwrap(),
        b"function f()\n    return 1\nend\n".to_vec(),
    );
    let forest = extract(vec![file], &ProfileSet::builtin().unwrap());
    assert_eq!(forest.entity_count(), 1);
    assert!(forest.comment_syntax(FileId(0)).is_none());
    assert_eq!(
        forest.reconstruct(FileId(0)),
        b"function f()\n    return 1\nend\n"
    );
}

#[test]
fn content_cache_reuses_extraction_without_sharing_entity_ids() {
    let old_files = vec![SourceFile::new(
        RepoPath::new("src/parser.rs").unwrap(),
        CACHE_SOURCE.as_bytes().to_vec(),
    )];
    let new_files = vec![SourceFile::new(
        RepoPath::new("src/copied.rs").unwrap(),
        CACHE_SOURCE.as_bytes().to_vec(),
    )];
    let mut cache = ExtractionCache::default();
    let old = extract_cached(old_files, &ProfileSet::builtin().unwrap(), &mut cache);
    let new = extract_cached(new_files, &ProfileSet::builtin().unwrap(), &mut cache);
    assert!(verify_forest(&old).is_empty());
    assert!(verify_forest(&new).is_empty());
    assert_eq!(old.reconstruct(FileId(0)), CACHE_SOURCE.as_bytes());
    assert_eq!(new.reconstruct(FileId(0)), CACHE_SOURCE.as_bytes());
    assert_eq!(old.entity_count(), new.entity_count());
    assert_eq!(
        old.entity_name(named(&old, "parse_expr")),
        Some("parse_expr")
    );
    assert_eq!(old.file_of(named(&old, "parse_expr")), FileId(0));
    assert_eq!(new.file_of(named(&new, "parse_expr")), FileId(0));
}

#[test]
fn skipped_files_remain_lossless_but_opaque() {
    let files = vec![
        SourceFile::new(
            RepoPath::new("src/stable.rs").unwrap(),
            CACHE_SOURCE.as_bytes().to_vec(),
        ),
        SourceFile::new(
            RepoPath::new("src/parser.rs").unwrap(),
            CACHE_SOURCE.as_bytes().to_vec(),
        ),
    ];
    let mut skip = BTreeSet::new();
    skip.insert(FileId(0));
    let mut cache = ExtractionCache::default();
    let forest = extract_cached_skipping(files, &ProfileSet::builtin().unwrap(), &skip, &mut cache);
    assert!(verify_forest(&forest).is_empty());
    assert_eq!(forest.reconstruct(FileId(0)), CACHE_SOURCE.as_bytes());
    assert_eq!(forest.reconstruct(FileId(1)), CACHE_SOURCE.as_bytes());
    assert_eq!(forest.children(forest.root(FileId(0))).count(), 0);
    assert!(forest.children(forest.root(FileId(1))).count() > 0);
}

#[test]
fn opaque_files_keep_all_bytes_when_syntax_analysis_is_unavailable() {
    let files = [b"".as_slice(), b"\xFF", b"\0", b"fn huge() {}\r\n"];
    let input = files
        .iter()
        .enumerate()
        .map(|(i, b)| SourceFile::new(RepoPath::new(format!("{i}.rs")).unwrap(), *b))
        .collect();
    let forest = extract_with(
        input,
        &ProfileSet::builtin().unwrap(),
        &ExtractOptions { max_parse_bytes: 2 },
    );
    assert!(verify_forest(&forest).is_empty());
    assert_eq!(forest.diagnostics().len(), 3);
    for (index, bytes) in files.iter().enumerate() {
        assert_eq!(forest.reconstruct(FileId(index as u32)), *bytes);
    }
}
