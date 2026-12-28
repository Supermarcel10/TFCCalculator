use std::collections::HashMap;

use serde::Deserialize;

use crate::version_key::VersionKey;

#[derive(Debug, Clone, Deserialize)]
struct EntryPatch {
    #[serde(default)]
    upsert: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    remove: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
struct OutputsPatchRaw {
    #[serde(default)]
    metals: Option<EntryPatch>,
    #[serde(default)]
    alloys: Option<EntryPatch>,
}

#[derive(Debug, Clone, Deserialize)]
struct VersionPatch {
    base: String,
    #[serde(default)]
    minerals: Option<HashMap<String, EntryPatch>>,
    #[serde(default)]
    outputs: Option<OutputsPatchRaw>,
}

pub(crate) type VersionFiles = HashMap<VersionKey, HashMap<String, Vec<u8>>>;

#[derive(Debug, Clone)]
pub(crate) struct ResolvedVersionData {
    pub(crate) minerals: serde_json::Value,
    pub(crate) outputs: serde_json::Value,
}

mod apply;
mod resolve;

pub(crate) use resolve::resolve_all;
