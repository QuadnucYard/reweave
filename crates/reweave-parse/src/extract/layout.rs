//! Rebind cached declarations to local IDs and partition each parent.

use reweave_model::{
    ByteRange, Entity, EntityId, FileId, SourceFile,
    entity::{EntityExtent, SourcePart, Token},
    forest::{Diagnostic, file_root},
};

use super::query::ParsedFile;

pub(super) fn assemble_file(
    file_id: FileId,
    file: &SourceFile,
    parsed: &ParsedFile,
    entities: &mut Vec<Entity>,
    token_streams: &mut Vec<Vec<Token>>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let base = entities.len();
    entities.push(file_root(file_id, file.len()));
    let mut children: Vec<Vec<EntityId>> = vec![Vec::new()];
    let mut stack: Vec<usize> = vec![0];

    for candidate in &parsed.candidates {
        if candidate.full.is_empty() || candidate.core.is_empty() {
            continue;
        }
        while let Some(&top_local) = stack.last() {
            let top_id = EntityId((base + top_local) as u32);
            if entities[top_id.0 as usize].extent.full.end <= candidate.full.start {
                if stack.len() > 1 {
                    stack.pop();
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        let top_local = *stack.last().expect("root is always on the stack");
        let top_id = EntityId((base + top_local) as u32);
        let top_full = entities[top_id.0 as usize].extent.full;
        if !top_full.contains_range(candidate.full) {
            diagnostics.push(Diagnostic::warning(
                format!(
                    "dropped `{}` because its extent crosses an enclosing entity",
                    candidate.syntax_kind
                ),
                Some(file_id),
                Some(candidate.full),
            ));
            continue;
        }

        let local = entities.len() - base;
        let id = EntityId(entities.len() as u32);
        let header = match candidate.body {
            Some(body) if body.start > candidate.core.start => {
                Some(ByteRange::new(candidate.core.start, body.start))
            }
            _ => Some(candidate.core),
        };
        entities.push(Entity {
            category: candidate.category,
            role: candidate.role,
            syntax_kind: candidate.syntax_kind.clone(),
            name: candidate.name.clone(),
            name_span: candidate.name_span,
            parent: Some(top_id),
            owner: candidate.owner.clone(),
            extent: EntityExtent {
                core: candidate.core,
                full: candidate.full,
                header,
                body: candidate.body,
            },
            layout: Vec::new(),
        });
        children[top_local].push(id);
        children.push(Vec::new());
        stack.push(local);
    }

    for (local, slots) in children.iter().enumerate() {
        let entity_index = base + local;
        let full = entities[entity_index].extent.full;
        let mut layout = Vec::new();
        let mut cursor = full.start;
        for child in slots {
            let child_full = entities[child.0 as usize].extent.full;
            if child_full.start > cursor {
                layout.push(SourcePart::Fragment(ByteRange::new(
                    cursor,
                    child_full.start,
                )));
            }
            layout.push(SourcePart::Child(*child));
            cursor = child_full.end;
        }
        if cursor < full.end {
            layout.push(SourcePart::Fragment(ByteRange::new(cursor, full.end)));
        }
        entities[entity_index].layout = layout;
    }

    token_streams.push(parsed.tokens.clone());
    diagnostics.extend(
        parsed
            .diagnostics
            .iter()
            .cloned()
            .map(|diagnostic| diagnostic.with_file(file_id)),
    );
}
