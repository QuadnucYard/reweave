//! Secondary copy evidence never participates in source ownership.

use std::collections::BTreeMap;

use reweave_model::{EntityId, EntityMatch, MatchRole, MatchState, SourceForest};

type Key<'a> = (Option<&'a str>, &'a str, &'a [u8]);

pub(super) fn key(forest: &SourceForest, id: EntityId) -> Key<'_> {
    let file = forest.file_of(id);
    let entity = forest.entity(id);
    (
        forest
            .file_syntax(file)
            .map(|syntax| syntax.language.as_ref())
            .or_else(|| forest.file(file).path.extension()),
        &entity.syntax_kind,
        forest.source(file, entity.extent.core),
    )
}

pub(super) fn retained<'a>(
    old: &'a SourceForest,
    new: &SourceForest,
    matches: &[EntityMatch],
) -> BTreeMap<Key<'a>, Option<EntityId>> {
    let mut originals = BTreeMap::new();
    for pair in matches {
        if pair.state != MatchState::Strong
            || !pair.evidence.exact_core
            || old.entity(pair.old).role != MatchRole::Global
        {
            continue;
        }
        let source = key(old, pair.old);
        if old.file(old.file_of(pair.old)).path == new.file(new.file_of(pair.new)).path
            && source == key(new, pair.new)
        {
            originals
                .entry(source)
                .and_modify(|id| *id = None)
                .or_insert(Some(pair.old));
        }
    }
    originals
}
