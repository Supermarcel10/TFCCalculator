use rust_embed::RustEmbed;
use tfcc_types::GameVersions;

use crate::patch::VersionFiles;
use crate::version_key::VersionKey;

#[derive(RustEmbed)]
#[folder = "../../src/data"]
struct DataAssets;

pub(crate) fn collect_version_folders() -> VersionFiles {
    let mut folders = VersionFiles::new();

    for path in DataAssets::iter() {
        let path_str = path.as_ref();
        let Some(key) = VersionKey::from_asset_path(path_str) else {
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

pub(crate) fn load_game_versions() -> Option<GameVersions> {
    let file = DataAssets::get("gameversions.json")?;
    serde_json::from_slice(&file.data).ok()
}
