//! `reweave inspect`: extraction, ownership layout and diagnostics.

use std::fmt::Write;

use reweave_model::{
    EntityId, FileId, MatchRole, Snapshot, SourceForest, SourcePart, verify::LayoutError,
};
use serde_json::{Value, json};

/// Render ordered layouts with exact byte offsets and token classes.
pub fn inspect_json(
    snapshot: &Snapshot,
    profile: &str,
    forest: &SourceForest,
    errors: &[LayoutError],
) -> String {
    let mut by_file = vec![Vec::new(); forest.files().len()];
    for entity in 0..forest.entity_count() {
        by_file[forest.file_of(EntityId(entity as u32)).0 as usize].push(entity);
    }
    let files: Vec<Value> = forest
        .files()
        .iter()
        .enumerate()
        .map(|(index, file)| {
            let file_id = FileId(index as u32);
            let entities: Vec<Value> = by_file[index].iter().copied()
                .map(|entity| {
                    let entity_id = EntityId(entity as u32);
                    let item = forest.entity(entity_id);
                    let fragments: Vec<Value> = forest
                        .owned_fragments(entity_id)
                        .map(|range| json!({ "start": range.start, "end": range.end }))
                        .collect();
                    json!({
                        "id": entity_id.0,
                        "parent": item.parent.map(|parent| parent.0),
                        "category": item.category.as_str(),
                        "role": match item.role {
                            MatchRole::Global => "global",
                            MatchRole::ParentLocal => "parent_local",
                        },
                        "syntax_kind": item.syntax_kind.as_ref(),
                        "name": item.name.as_deref(),
                        "owner": item.owner.as_deref(),
                        "core": { "start": item.extent.core.start, "end": item.extent.core.end },
                        "full": { "start": item.extent.full.start, "end": item.extent.full.end },
                        "header": item.extent.header.map(|range| json!({ "start": range.start, "end": range.end })),
                        "body": item.extent.body.map(|range| json!({ "start": range.start, "end": range.end })),
                        "fragments": fragments,
                        "layout": item.layout.iter().map(|part| match part {
                            SourcePart::Fragment(range) => json!({ "fragment": [range.start, range.end] }),
                            SourcePart::Child(child) => json!({ "child": child.0 }),
                        }).collect::<Vec<_>>(),
                    })
                })
                .collect();
            json!({
                "id": file_id, "tokens":forest.tokens(file_id), "executable": file.executable,
                "hash": blake3::hash(&file.bytes).to_hex().as_str(),
                "path": file.path.as_str(),
                "kind": file.kind.as_str(),
                "len": file.bytes.len(),
                "entities": entities,
            })
        })
        .collect();
    serde_json::to_string_pretty(&json!({
        "schema_version": 1,"kind":"inspect","tool":concat!("reweave ",env!("CARGO_PKG_VERSION")),
        "digest":snapshot.digest(),"input":snapshot.label(),"scope":snapshot.scope(),"profile":profile,"policy":"rust-review-v1",
        "files": files,
        "diagnostics": forest.diagnostics(),
        "verification": {
            "complete": errors.is_empty(),
            "errors": errors.iter().map(|error| error.to_string()).collect::<Vec<_>>(),
        },
    }))
    .expect("inspection contains only JSON values")
}

/// Render the declaration hierarchy and ownership checks.
pub fn inspect_text(snapshot: &Snapshot, forest: &SourceForest, errors: &[LayoutError]) -> String {
    let mut out = format!(
        "{}  {}\nscope: {:?}  excluded: {:?}\n",
        snapshot.label(),
        snapshot.digest(),
        snapshot.scope().rules,
        snapshot.scope().excluded
    );
    for (index, file) in forest.files().iter().enumerate() {
        let file_id = FileId(index as u32);
        let _ = writeln!(
            out,
            "file {} ({} bytes, {})",
            file.path,
            file.bytes.len(),
            file.kind.as_str()
        );
        print_entity(&mut out, forest, forest.root(file_id), 1);
    }
    if !forest.diagnostics().is_empty() {
        let _ = writeln!(out, "diagnostics:");
        for diagnostic in forest.diagnostics() {
            let _ = writeln!(out, "  {:?}: {}", diagnostic.severity, diagnostic.message);
        }
    }
    if errors.is_empty() {
        let _ = writeln!(out, "verification: ok");
    } else {
        let _ = writeln!(out, "verification: {} error(s)", errors.len());
        for error in errors {
            let _ = writeln!(out, "  - {error}");
        }
    }
    out
}

fn print_entity(out: &mut String, forest: &SourceForest, entity: EntityId, depth: usize) {
    let item = forest.entity(entity);
    let indent = "  ".repeat(depth);
    let role = match item.role {
        MatchRole::Global => String::new(),
        MatchRole::ParentLocal => " [parent-local]".to_string(),
    };
    let name = item
        .name
        .as_deref()
        .or(item.owner.as_deref())
        .unwrap_or(item.syntax_kind.as_ref());
    let _ = writeln!(
        out,
        "{indent}#{} {} {} core={}..{} full={}..{}{}",
        entity.0,
        item.category.as_str(),
        name,
        item.extent.core.start,
        item.extent.core.end,
        item.extent.full.start,
        item.extent.full.end,
        role
    );
    let _ = writeln!(
        out,
        "{indent}  syntax={} parent={:?} owner={:?} layout={:?}",
        item.syntax_kind, item.parent, item.owner, item.layout
    );
    let header = item
        .extent
        .header
        .map(|range| format!(" header={}..{}", range.start, range.end))
        .unwrap_or_default();
    let body = item
        .extent
        .body
        .map(|range| format!(" body={}..{}", range.start, range.end))
        .unwrap_or_default();
    if !header.is_empty() || !body.is_empty() {
        let _ = writeln!(out, "{indent}  {header}{body}");
    }
    let mut fragments = Vec::new();
    for range in forest.owned_fragments(entity) {
        fragments.push(format!("{}..{}", range.start, range.end));
    }
    if !fragments.is_empty() {
        let _ = writeln!(out, "{indent}  owns: {}", fragments.join(", "));
    }
    for child in forest.children(entity) {
        print_entity(out, forest, child, depth + 1);
    }
}
