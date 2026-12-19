use std::collections::HashSet;

use mdictlib::MdxFile;
use serde::Serialize;

use crate::error::format_mdict_error;
use crate::library::Library;
use crate::render::{max_link_hops, redirect_target};

const SUGGEST_LIMIT: usize = 50;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub word: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LookupHit {
    pub dictionary_id: String,
    pub dictionary_title: String,
    pub headword: String,
    pub entry_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LookupResult {
    pub query: String,
    pub hits: Vec<LookupHit>,
}

pub fn suggest(library: &Library, query: &str) -> Result<Vec<Suggestion>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }

    let mut seen = HashSet::new();
    let mut suggestions = Vec::new();

    for open in library.enabled_dictionaries() {
        let Some(mdx) = open.mdx.as_ref() else {
            continue;
        };
        let keys = mdx
            .prefix_keys(query, SUGGEST_LIMIT)
            .map_err(format_mdict_error)?;
        for key in keys {
            let word = key.key().to_string();
            let dedupe = word.to_lowercase();
            if seen.insert(dedupe) {
                suggestions.push(Suggestion { word });
            }
            if suggestions.len() >= SUGGEST_LIMIT {
                return Ok(suggestions);
            }
        }
    }

    Ok(suggestions)
}

pub fn lookup(library: &Library, query: &str) -> Result<LookupResult, String> {
    let query = query.trim().to_string();
    if query.is_empty() {
        return Ok(LookupResult {
            query,
            hits: Vec::new(),
        });
    }

    let mut hits = Vec::new();
    for open in library.enabled_dictionaries() {
        let Some(mdx) = open.mdx.as_ref() else {
            continue;
        };
        if let Some(headword) = resolve_headword(mdx, &query)? {
            hits.push(LookupHit {
                dictionary_id: open.record.id.clone(),
                dictionary_title: open.record.title.clone(),
                entry_path: entry_path(&open.record.id, &headword),
                headword,
            });
        }
    }

    Ok(LookupResult { query, hits })
}

pub fn resolve_headword(mdx: &MdxFile, query: &str) -> Result<Option<String>, String> {
    let mut current = query.trim().to_string();
    if current.is_empty() {
        return Ok(None);
    }

    for _ in 0..max_link_hops() {
        let Some(entry) = mdx.lookup(&current).map_err(format_mdict_error)? else {
            return if current == query.trim() {
                Ok(None)
            } else {
                Ok(Some(current))
            };
        };
        if let Some(target) = redirect_target(entry.text()) {
            current = target;
            continue;
        }
        return Ok(Some(entry.key().to_string()));
    }

    Ok(Some(current))
}

const HEADWORD_SEGMENT: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

pub fn entry_path(dictionary_id: &str, headword: &str) -> String {
    let encoded = percent_encoding::utf8_percent_encode(headword, HEADWORD_SEGMENT).to_string();
    format!("/{dictionary_id}/entry/{encoded}")
}
