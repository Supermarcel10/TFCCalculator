use std::collections::HashMap;

use tfcc_types::{BaseGameVersion, GameVersions, VersionType};

use crate::patch;
use crate::version_key::VersionKey;

mod assets;
mod decode;

pub use decode::{MineralsFile, OutputsFile};

#[derive(Debug, Clone)]
pub struct GameData {
    pub game_versions: GameVersions,
    outputs: HashMap<VersionKey, OutputsFile>,
    minerals: HashMap<VersionKey, MineralsFile>,
}

impl GameData {
    pub fn load() -> Self {
        let game_versions = assets::load_game_versions().expect("failed to load gameversions.json");
        let resolved = patch::resolve_all(&assets::collect_version_folders());
        let (outputs, minerals) = decode::decode_all(resolved);

        Self {
            game_versions,
            outputs,
            minerals,
        }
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
}
