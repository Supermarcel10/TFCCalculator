use std::collections::HashMap;

use rust_embed::RustEmbed;
use serde::Deserialize;
use tfcc_types::{
    BaseGameVersion, GameVersions, Mineral, SmeltingOutput, SmeltingOutputType, VersionType,
};

#[derive(RustEmbed)]
#[folder = "../../src/data"]
struct DataAssets;

static METADATA_KEYS: &[&str] = &["lastUpdated", "version", "schemaVersion"];

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VersionKey {
    pub version_type: VersionType,
    pub id: String,
    pub version: String,
}

#[derive(Debug, Clone, Deserialize)]
struct OutputsFileRaw {
    metals: Vec<SmeltingOutput>,
    alloys: Vec<SmeltingOutput>,
}

pub type OutputsFile = Vec<SmeltingOutput>;
pub type MineralsFile = HashMap<String, Vec<Mineral>>;

#[derive(Debug, Clone)]
pub struct GameData {
    pub game_versions: GameVersions,
    outputs: HashMap<VersionKey, OutputsFile>,
    minerals: HashMap<VersionKey, MineralsFile>,
}

impl GameData {
    pub fn load() -> Self {
        Self {
            game_versions: Self::load_game_versions().expect("failed to load gameversions.json  "),
            outputs: Self::load_outputs(),
            minerals: Self::load_minerals(),
        }
    }

    fn load_game_versions() -> Option<GameVersions> {
        let file = DataAssets::get("gameversions.json")?;
        serde_json::from_slice(&file.data).ok()
    }

    fn load_outputs() -> HashMap<VersionKey, OutputsFile> {
        let mut map = HashMap::new();

        for (key, resolved) in Self::load_resolved_versions() {
            let raw_data: OutputsFileRaw = match serde_json::from_value(resolved.outputs) {
                Ok(v) => v,
                Err(e) => {
                    tracing::warn!(key = ?key, error = %e, "invalid outputs data, skipping");
                    continue;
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

            let combined: OutputsFile = metals.chain(alloys).collect();

            map.insert(key, combined);
        }

        map
    }

    fn load_minerals() -> HashMap<VersionKey, MineralsFile> {
        let mut map = HashMap::new();

        for (key, resolved) in Self::load_resolved_versions() {
            map.insert(key, decode_minerals(resolved.minerals));
        }

        map
    }

    fn load_resolved_versions() -> HashMap<VersionKey, ResolvedVersionData> {
        let folders = Self::collect_version_folders();
        let mut resolved = HashMap::new();

        for key in folders.keys() {
            let mut seen = Vec::new();
            match resolve_version(&folders, key, &mut seen) {
                Some(data) => {
                    resolved.insert(key.clone(), data);
                }
                None => {
                    tracing::warn!(key = ?key, "failed to resolve version data, skipping");
                }
            }
        }

        resolved
    }

    fn collect_version_folders() -> HashMap<VersionKey, HashMap<String, Vec<u8>>> {
        let mut folders: HashMap<VersionKey, HashMap<String, Vec<u8>>> = HashMap::new();

        for path in DataAssets::iter() {
            let path_str = path.as_ref();
            let Some(key) = Self::parse_version_key(path_str) else {
                continue;
            };
            let Some(file_name) = path_str.rsplit('/').next() else {
                continue;
            };
            let Some(file) = DataAssets::get(path_str) else {
                continue;
            };
            folders
                .entry(key)
                .or_default()
                .insert(file_name.to_string(), file.data.into_owned());
        }

        folders
    }

    pub fn outputs_for(&self, key: &VersionKey) -> Option<&OutputsFile> {
        self.outputs.get(key)
    }

    pub fn minerals_for(&self, key: &VersionKey) -> Option<&MineralsFile> {
        self.minerals.get(key)
    }

    pub fn output_count(&self) -> usize {
        self.outputs.len()
    }

    pub fn mineral_count(&self) -> usize {
        self.minerals.len()
    }

    pub fn find_version(
        &self,
        version_type: VersionType,
        id: &str,
        version: &str,
    ) -> Option<&BaseGameVersion> {
        let versions: &[BaseGameVersion] = match version_type {
            VersionType::Mod => &self.game_versions.mod_,
            VersionType::Modpack => &self.game_versions.modpack,
        };

        versions
            .iter()
            .filter(|v| v.supported)
            .find(|v| v.id == id && v.version == version)
    }

    fn parse_version_key(path: &str) -> Option<VersionKey> {
        let parts: Vec<&str> = path.split('/').collect();
        if parts.len() < 4 {
            return None;
        }

        let version_type =
            serde_json::from_str::<VersionType>(&format!("\"{}\"", parts[0])).ok()?;

        Some(VersionKey {
            version_type,
            id: parts[1].to_string(),
            version: parts[2].to_string(),
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
struct EntryPatch {
    #[serde(default)]
    upsert: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    remove: Option<Vec<String>>,
    #[serde(default)]
    order: Option<Vec<String>>,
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

#[derive(Debug, Clone)]
struct ResolvedVersionData {
    minerals: serde_json::Value,
    outputs: serde_json::Value,
}

fn resolve_version(
    folders: &HashMap<VersionKey, HashMap<String, Vec<u8>>>,
    key: &VersionKey,
    seen: &mut Vec<VersionKey>,
) -> Option<ResolvedVersionData> {
    if seen.contains(key) {
        tracing::warn!(key = ?key, "cycle detected in version patch chain");
        return None;
    }
    seen.push(key.clone());

    let files = folders.get(key)?;

    if let Some(patch_bytes) = files.get("patch.json") {
        let patch: VersionPatch = match serde_json::from_slice(patch_bytes) {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!(key = ?key, error = %e, "invalid patch.json, skipping");
                return None;
            }
        };

        let base_key = VersionKey {
            version_type: key.version_type.clone(),
            id: key.id.clone(),
            version: patch.base.clone(),
        };
        let mut resolved = resolve_version(folders, &base_key, seen)?;

        if let Some(minerals_patch) = &patch.minerals {
            if let Err(e) = apply_minerals_patch(&mut resolved.minerals, minerals_patch) {
                tracing::warn!(key = ?key, error = %e, "failed to apply minerals patch, skipping");
                return None;
            }
        }
        if let Some(outputs_patch) = &patch.outputs {
            if let Err(e) = apply_outputs_patch(&mut resolved.outputs, outputs_patch) {
                tracing::warn!(key = ?key, error = %e, "failed to apply outputs patch, skipping");
                return None;
            }
        }

        return Some(resolved);
    }

    let minerals_bytes = files.get("minerals.json")?;
    let outputs_bytes = files.get("outputs.json")?;
    let minerals: serde_json::Value = serde_json::from_slice(minerals_bytes).ok()?;
    let outputs: serde_json::Value = serde_json::from_slice(outputs_bytes).ok()?;

    Some(ResolvedVersionData { minerals, outputs })
}

fn apply_entry_patch(
    entries: &mut Vec<serde_json::Value>,
    patch: &EntryPatch,
    context: &str,
) -> Result<(), String> {
    if let Some(removals) = &patch.remove {
        entries.retain(|entry| {
            entry
                .get("name")
                .and_then(|n| n.as_str())
                .map(|name| !removals.iter().any(|r| r == name))
                .unwrap_or(true)
        });
    }

    if let Some(upserts) = &patch.upsert {
        for upsert in upserts {
            let name = upsert
                .get("name")
                .and_then(|n| n.as_str())
                .ok_or_else(|| format!("upsert in {context} is missing a string 'name'"))?;
            if let Some(existing) = entries
                .iter_mut()
                .find(|e| e.get("name").and_then(|n| n.as_str()) == Some(name))
            {
                let existing_obj = existing
                    .as_object_mut()
                    .ok_or_else(|| format!("entry '{name}' in {context} is not an object"))?;
                let upsert_obj = upsert
                    .as_object()
                    .ok_or_else(|| format!("upsert in {context} is not an object"))?;
                for (field, value) in upsert_obj {
                    existing_obj.insert(field.clone(), value.clone());
                }
            } else {
                entries.push(upsert.clone());
            }
        }
    }

    if let Some(order) = &patch.order {
        let mut by_name: HashMap<String, serde_json::Value> = HashMap::new();
        for entry in entries.drain(..) {
            if let Some(name) = entry.get("name").and_then(|n| n.as_str()) {
                by_name.insert(name.to_string(), entry);
            }
        }
        if by_name.len() != order.len() || order.iter().any(|n| !by_name.contains_key(n)) {
            return Err(format!(
                "order in {context} does not match the patched entries"
            ));
        }
        *entries = order.iter().filter_map(|n| by_name.remove(n)).collect();
    }

    Ok(())
}

fn apply_minerals_patch(
    minerals: &mut serde_json::Value,
    patch: &HashMap<String, EntryPatch>,
) -> Result<(), String> {
    let object = minerals
        .as_object_mut()
        .ok_or_else(|| "minerals data is not an object".to_string())?;

    for (group, section) in patch {
        let mut entries = object
            .get(group)
            .cloned()
            .unwrap_or_else(|| serde_json::Value::Array(Vec::new()))
            .as_array()
            .cloned()
            .ok_or_else(|| format!("minerals group '{group}' is not an array"))?;

        apply_entry_patch(&mut entries, section, &format!("minerals.{group}"))?;

        if entries.is_empty() {
            object.remove(group);
        } else {
            object.insert(group.clone(), serde_json::Value::Array(entries));
        }
    }

    Ok(())
}

fn apply_outputs_patch(
    outputs: &mut serde_json::Value,
    patch: &OutputsPatchRaw,
) -> Result<(), String> {
    let object = outputs
        .as_object_mut()
        .ok_or_else(|| "outputs data is not an object".to_string())?;

    let sections: [(&str, &Option<EntryPatch>); 2] =
        [("metals", &patch.metals), ("alloys", &patch.alloys)];

    for (section_name, section) in sections {
        let Some(section) = section else {
            continue;
        };
        let mut entries = object
            .get(section_name)
            .cloned()
            .unwrap_or_else(|| serde_json::Value::Array(Vec::new()))
            .as_array()
            .cloned()
            .ok_or_else(|| format!("outputs section '{section_name}' is not an array"))?;

        apply_entry_patch(&mut entries, section, &format!("outputs.{section_name}"))?;

        object.insert(section_name.to_string(), serde_json::Value::Array(entries));
    }

    Ok(())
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
    use super::*;

    #[test]
    fn game_versions_loads() {
        // Act
        let data = GameData::load();

        // Assert
        assert_eq!(data.game_versions.modpack.len(), 12);
        assert_eq!(data.game_versions.mod_.len(), 1);
        assert_eq!(data.game_versions.schema_version, "1");
    }

    #[test]
    fn outputs_and_minerals_for_all_versions() {
        // Arrange
        let data = GameData::load();

        // Act
        let outputs = data.output_count();
        let minerals = data.mineral_count();

        // Assert
        assert_eq!(outputs, 13);
        assert_eq!(minerals, 13);
    }

    #[test]
    fn find_known_mod_version() {
        // Arrange
        let data = GameData::load();

        // Act
        let version = data.find_version(VersionType::Mod, "terrafirmacraft", "3.2.12");

        // Assert
        let v = version.unwrap();
        assert_eq!(v.display_name, "TerraFirmaCraft");
        assert_eq!(v.constants.get("ingot"), Some(&100));
    }

    #[test]
    fn find_known_modpack_version() {
        // Arrange
        let data = GameData::load();

        // Act
        let version = data.find_version(VersionType::Modpack, "terrafirmagreg", "0.10.6");

        // Assert
        let v = version.unwrap();
        assert_eq!(v.constants.get("ingot"), Some(&144));
    }

    #[test]
    fn version_not_found_returns_none() {
        // Arrange
        let data = GameData::load();

        // Act
        let version = data.find_version(VersionType::Mod, "nonexistent", "1.0");

        // Assert
        assert!(version.is_none());
    }

    #[test]
    fn outputs_contains_copper() {
        // Arrange
        let data = GameData::load();

        let key = VersionKey {
            version_type: VersionType::Mod,
            id: "terrafirmacraft".into(),
            version: "1.20.1_3.2.12".into(),
        };

        // Act
        let outputs = data.outputs_for(&key).unwrap();

        // Assert
        let copper = outputs.iter().find(|o| o.name == "copper").unwrap();
        assert_eq!(copper.output_type, SmeltingOutputType::Metal);
    }

    #[test]
    fn outputs_contains_brass_alloy() {
        // Arrange
        let data = GameData::load();

        let key = VersionKey {
            version_type: VersionType::Mod,
            id: "terrafirmacraft".into(),
            version: "1.20.1_3.2.12".into(),
        };

        // Act
        let outputs = data.outputs_for(&key).unwrap();

        // Assert
        let brass = outputs.iter().find(|o| o.name == "brass").unwrap();
        assert_eq!(brass.output_type, SmeltingOutputType::Alloy);
        assert_eq!(brass.components.len(), 2);
        assert_eq!(brass.components[0].mineral, "copper");
    }

    #[test]
    fn minerals_for_copper() {
        // Arrange
        let data = GameData::load();

        let key = VersionKey {
            version_type: VersionType::Mod,
            id: "terrafirmacraft".into(),
            version: "1.20.1_3.2.12".into(),
        };

        // Act
        let minerals = data.minerals_for(&key).unwrap();

        // Assert
        let copper_minerals = minerals.get("copper").unwrap();
        assert!(!copper_minerals.is_empty());
        assert_eq!(copper_minerals[0].name, "Small Native Copper");
    }

    fn modpack_key(version: &str) -> VersionKey {
        VersionKey {
            version_type: VersionType::Modpack,
            id: "terrafirmagreg".into(),
            version: format!("1.20.x_{version}"),
        }
    }

    fn mineral_yield(data: &GameData, version: &str, output: &str, name: &str) -> u32 {
        data.minerals_for(&modpack_key(version))
            .unwrap()
            .get(output)
            .unwrap()
            .iter()
            .find(|m| m.name == name)
            .unwrap()
            .yield_mb
    }

    // The following era checks only pass if the patch chain resolves
    // each version's data from its base correctly.

    #[test]
    fn cassiterite_dust_yield_changes_at_0_7_19() {
        // Arrange
        let data = GameData::load();

        // Assert
        assert_eq!(
            mineral_yield(&data, "0.7.x", "tin", "Cassiterite Dust"),
            288
        );
        assert_eq!(
            mineral_yield(&data, "0.7.19", "tin", "Cassiterite Dust"),
            144
        );
    }

    #[test]
    fn mica_dust_yield_changes_at_0_11_16() {
        // Arrange
        let data = GameData::load();

        // Assert
        assert_eq!(
            mineral_yield(&data, "0.10.6", "aluminium_silicate", "Mica Dust"),
            129
        );
        assert_eq!(
            mineral_yield(&data, "0.11.16", "aluminium_silicate", "Mica Dust"),
            57
        );
    }

    #[test]
    fn invar_components_change_at_0_11_17() {
        // Arrange
        let data = GameData::load();

        // Act
        let invar_before = data
            .outputs_for(&modpack_key("0.11.16"))
            .unwrap()
            .iter()
            .find(|o| o.name == "invar")
            .unwrap();
        let invar_after = data
            .outputs_for(&modpack_key("0.11.17"))
            .unwrap()
            .iter()
            .find(|o| o.name == "invar")
            .unwrap();

        // Assert
        assert_eq!(invar_before.components[0].min, 60.0);
        assert_eq!(invar_after.components[0].min, 30.0);
    }

    #[test]
    fn vanadium_magnetite_added_at_0_11_19() {
        // Arrange
        let data = GameData::load();

        let has_vanadium = |version: &str| {
            data.minerals_for(&modpack_key(version))
                .unwrap()
                .get("iron")
                .unwrap()
                .iter()
                .any(|m| m.name == "Raw Vanadium Magnetite")
        };

        // Assert
        assert!(!has_vanadium("0.11.17"));
        assert!(has_vanadium("0.11.19"));
    }

    #[test]
    fn electrum_added_at_0_13_18() {
        // Arrange
        let data = GameData::load();

        let has_electrum = |version: &str| {
            data.outputs_for(&modpack_key(version))
                .unwrap()
                .iter()
                .any(|o| o.name == "electrum")
        };

        // Assert
        assert!(!has_electrum("0.12.0"));
        assert!(has_electrum("0.13.18"));
    }
}
