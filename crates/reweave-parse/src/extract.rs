//! Tree-sitter profile interpretation and laminar forest construction.

mod extent;
mod imports;
mod layout;
mod query;
mod tokens;

use std::collections::{BTreeSet, HashMap, HashSet};

use layout::assemble_file;
use query::{ParsedFile, parse_file};
use reweave_model::{
    EntityId, FileId, FileSyntax, SourceFile,
    forest::{Diagnostic, Severity, SourceForest, file_root},
};

use crate::profile::{LanguageProfile, ProfileSet};

/// Per-run limits on syntax analysis.
#[derive(Debug, Clone)]
pub struct ExtractOptions {
    /// Files above this size are represented opaquely, never parsed.
    pub max_parse_bytes: u64,
}

impl Default for ExtractOptions {
    fn default() -> Self {
        Self {
            max_parse_bytes: 16 * 1024 * 1024,
        }
    }
}

/// Extracts a source forest for every file. Extraction never fails: files
/// that cannot be parsed degrade to a single opaque file-root fragment.
pub fn extract(files: Vec<SourceFile>, profiles: &ProfileSet) -> SourceForest {
    extract_with(files, profiles, &ExtractOptions::default())
}

/// Extract with an explicit maximum parser input size.
pub fn extract_with(
    files: Vec<SourceFile>,
    profiles: &ProfileSet,
    options: &ExtractOptions,
) -> SourceForest {
    let mut cache = ExtractionCache::default();
    extract_with_cache(files, profiles, options, &mut cache, &BTreeSet::new())
}

/// Extracts with an explicit cache so unchanged file content is parsed once
/// across both snapshots of a comparison.
pub fn extract_cached(
    files: Vec<SourceFile>,
    profiles: &ProfileSet,
    cache: &mut ExtractionCache,
) -> SourceForest {
    extract_with_cache(
        files,
        profiles,
        &ExtractOptions::default(),
        cache,
        &BTreeSet::new(),
    )
}

/// Extracts only files not listed in `skip`. Skipped files become opaque
/// file-root fragments: their bytes and coverage remain exact, but they carry
/// no entities. This is used for byte-identical files that the caller has
/// already verified and wants to treat as stable.
pub fn extract_cached_skipping(
    files: Vec<SourceFile>,
    profiles: &ProfileSet,
    skip: &BTreeSet<FileId>,
    cache: &mut ExtractionCache,
) -> SourceForest {
    extract_with_cache(files, profiles, &ExtractOptions::default(), cache, skip)
}

/// Content-addressed cache of raw extraction results. Keys combine the file
/// content hash with the profile fingerprint; values contain file-relative spans
/// only, so they can be instantiated into any snapshot.
type CacheKey = ([u8; 32], [u8; 32]);

/// Parsed content keyed by the grammar, profile, query and exact file bytes.
#[derive(Debug, Default)]
pub struct ExtractionCache {
    entries: HashMap<CacheKey, ParsedFile>,
}

enum FilePlan<'a> {
    Skip,
    Opaque(Option<String>),
    Parsed {
        profile: &'a LanguageProfile,
        key: CacheKey,
    },
}

fn parse_jobs(jobs: &[(&[u8], &LanguageProfile, CacheKey)]) -> Vec<(CacheKey, ParsedFile)> {
    if jobs.is_empty() {
        return Vec::new();
    }
    let workers = std::thread::available_parallelism()
        .map_or(1, |count| count.get())
        .min(16)
        .min(jobs.len());
    if workers <= 1 || jobs.len() < 4 {
        return jobs
            .iter()
            .map(|(bytes, profile, key)| (*key, parse_file(bytes, profile, profile.grammar())))
            .collect();
    }

    let chunk_size = jobs.len().div_ceil(workers);
    std::thread::scope(|scope| {
        let handles: Vec<_> = jobs
            .chunks(chunk_size)
            .map(|chunk| {
                scope.spawn(move || {
                    let mut parsed = Vec::with_capacity(chunk.len());
                    for (bytes, profile, key) in chunk {
                        parsed.push((*key, parse_file(bytes, profile, profile.grammar())));
                    }
                    parsed
                })
            })
            .collect();
        let mut all = Vec::with_capacity(jobs.len());
        for handle in handles {
            all.extend(handle.join().expect("extraction worker panicked"));
        }
        all
    })
}

fn extract_with_cache(
    files: Vec<SourceFile>,
    profiles: &ProfileSet,
    options: &ExtractOptions,
    cache: &mut ExtractionCache,
    skip: &BTreeSet<FileId>,
) -> SourceForest {
    let mut plans = Vec::with_capacity(files.len());
    for (index, file) in files.iter().enumerate() {
        let file_id = FileId(index as u32);
        if skip.contains(&file_id) {
            plans.push(FilePlan::Skip);
            continue;
        }
        let profile = profiles.profile_for_path(&file.path);
        let parseable = file.is_text() && file.bytes.len() as u64 <= options.max_parse_bytes;
        match profile {
            Some(profile) if parseable => {
                let key = (profile.fingerprint, *blake3::hash(&file.bytes).as_bytes());
                plans.push(FilePlan::Parsed { profile, key });
            }
            Some(_) => plans.push(FilePlan::Opaque(Some(format!(
                "`{}` cannot be parsed (unsupported encoding or size); using opaque source regions",
                file.path
            )))),
            None => plans.push(FilePlan::Opaque(None)),
        }
    }

    let mut seen = HashSet::new();
    let mut jobs = Vec::new();
    for (index, plan) in plans.iter().enumerate() {
        if let FilePlan::Parsed { profile, key } = plan
            && !cache.entries.contains_key(key)
            && seen.insert(*key)
        {
            jobs.push((&*files[index].bytes, *profile, *key));
        }
    }
    for (key, parsed) in parse_jobs(&jobs) {
        cache.entries.insert(key, parsed);
    }

    let mut entities = Vec::new();
    let mut roots = Vec::with_capacity(files.len());
    let mut token_streams = Vec::with_capacity(files.len());
    let mut comment_syntax: Vec<Option<FileSyntax>> = Vec::with_capacity(files.len());
    let mut diagnostics = Vec::new();

    for (index, (file, plan)) in files.iter().zip(plans.iter()).enumerate() {
        let file_id = FileId(index as u32);
        let root_id = EntityId(entities.len() as u32);
        roots.push(root_id);

        match plan {
            FilePlan::Skip => {
                entities.push(file_root(file_id, file.len()));
                token_streams.push(Vec::new());
                comment_syntax.push(None);
            }
            FilePlan::Opaque(message) => {
                entities.push(file_root(file_id, file.len()));
                token_streams.push(Vec::new());
                comment_syntax.push(None);
                if let Some(message) = message {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Info,
                        side: None,
                        message: message.clone(),
                        file: Some(file_id),
                        span: None,
                    });
                }
            }
            FilePlan::Parsed { profile, key } => {
                let parsed = cache
                    .entries
                    .get(key)
                    .expect("planned extraction result is cached");
                assemble_file(
                    file_id,
                    file,
                    parsed,
                    &mut entities,
                    &mut token_streams,
                    &mut diagnostics,
                );
                comment_syntax.push(Some(profile.file_syntax.clone()));
            }
        }
    }

    SourceForest::new(files, roots, entities, token_streams, diagnostics)
        .with_file_syntax(comment_syntax)
}
