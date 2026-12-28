use std::collections::HashMap;

use serde::Deserialize;
use tfcc_types::{Mineral, SmeltingOutput, SmeltingOutputType};

use crate::patch::ResolvedVersionData;
use crate::version_key::VersionKey;

static METADATA_KEYS: &[&str] = &["lastUpdated", "version", "schemaVersion"];

#[derive(Debug, Clone, Deserialize)]
struct OutputsFileRaw {
    metals: Vec<SmeltingOutput>,
    alloys: Vec<SmeltingOutput>,
}

pub type OutputsFile = Vec<SmeltingOutput>;
pub type MineralsFile = HashMap<String, Vec<Mineral>>;

pub(crate) fn decode_all(
    resolved: HashMap<VersionKey, ResolvedVersionData>,
) -> (
    HashMap<VersionKey, OutputsFile>,
    HashMap<VersionKey, MineralsFile>,
) {
    let mut outputs = HashMap::new();
    let mut minerals = HashMap::new();

    for (key, data) in resolved {
        if let Some(output) = decode_outputs(&key, data.outputs) {
            outputs.insert(key.clone(), output);
        }
        minerals.insert(key, decode_minerals(data.minerals));
    }

    (outputs, minerals)
}

fn decode_outputs(key: &VersionKey, value: serde_json::Value) -> Option<OutputsFile> {
    let raw_data: OutputsFileRaw = match serde_json::from_value(value) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!(key = ?key, error = %e, "invalid outputs data, skipping");
            return None;
        }
    };

    let metals = raw_data.metals.into_iter().map(|mut m| {
        m.output_type = SmeltingOutputType::Metal;
        m
    });
    let alloys = raw_data.alloys.into_iter().map(|mut a| {
        a.output_type = SmeltingOutputType::Alloy;
        a
    });

    Some(metals.chain(alloys).collect())
}

fn decode_minerals(raw: serde_json::Value) -> MineralsFile {
    let mut map = HashMap::new();

    let Some(raw_object) = raw.as_object() else {
        return map;
    };

    for (key, val) in raw_object {
        if METADATA_KEYS.contains(&key.as_str()) {
            continue;
        }

        if let Ok(minerals) = serde_json::from_value::<Vec<Mineral>>(val.clone()) {
            map.insert(key.clone(), minerals);
        }
    }

    map
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn decode_minerals_skips_metadata_keys() {
        let raw = json!({
            "lastUpdated": "2026-12-25",
            "version": "1.3.0",
            "schemaVersion": "1",
            "tin": [{"name": "Cassiterite Dust", "yield": 144, "uses": ["vessel", "crucible"]}]
        });

        let decoded = decode_minerals(raw);

        assert!(!decoded.contains_key("lastUpdated"));
        assert!(!decoded.contains_key("version"));
        assert!(!decoded.contains_key("schemaVersion"));
        assert_eq!(decoded["tin"][0].name, "Cassiterite Dust");
    }
}
