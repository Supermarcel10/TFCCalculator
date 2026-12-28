use tfcc_data::{GameData, VersionKey};
use tfcc_types::{SmeltingOutputType, VersionType};

#[test]
fn game_versions_loads() {
    let data = GameData::load();

    assert_eq!(data.game_versions.modpack.len(), 12);
    assert_eq!(data.game_versions.mod_.len(), 1);
    assert_eq!(data.game_versions.schema_version, "1");
}

#[test]
fn outputs_and_minerals_for_all_versions() {
    let data = GameData::load();

    assert_eq!(data.output_count(), 13);
    assert_eq!(data.mineral_count(), 13);
}

#[test]
fn find_known_mod_version() {
    let data = GameData::load();

    let version = data.find_version(VersionType::Mod, "terrafirmacraft", "3.2.12");

    let v = version.unwrap();
    assert_eq!(v.display_name, "TerraFirmaCraft");
    assert_eq!(v.constants.get("ingot"), Some(&100));
}

#[test]
fn find_known_modpack_version() {
    let data = GameData::load();

    let version = data.find_version(VersionType::Modpack, "terrafirmagreg", "0.10.6");

    let v = version.unwrap();
    assert_eq!(v.constants.get("ingot"), Some(&144));
}

#[test]
fn version_not_found_returns_none() {
    let data = GameData::load();

    let version = data.find_version(VersionType::Mod, "nonexistent", "1.0");

    assert!(version.is_none());
}

#[test]
fn outputs_contains_copper() {
    let data = GameData::load();

    let key = VersionKey {
        version_type: VersionType::Mod,
        id: "terrafirmacraft".into(),
        version: "1.20.1_3.2.12".into(),
    };

    let outputs = data.outputs_for(&key).unwrap();

    let copper = outputs.iter().find(|o| o.name == "copper").unwrap();
    assert_eq!(copper.output_type, SmeltingOutputType::Metal);
}

#[test]
fn outputs_contains_brass_alloy() {
    let data = GameData::load();

    let key = VersionKey {
        version_type: VersionType::Mod,
        id: "terrafirmacraft".into(),
        version: "1.20.1_3.2.12".into(),
    };

    let outputs = data.outputs_for(&key).unwrap();

    let brass = outputs.iter().find(|o| o.name == "brass").unwrap();
    assert_eq!(brass.output_type, SmeltingOutputType::Alloy);
    assert_eq!(brass.components.len(), 2);
    assert_eq!(brass.components[0].mineral, "copper");
}

#[test]
fn minerals_for_copper() {
    let data = GameData::load();

    let key = VersionKey {
        version_type: VersionType::Mod,
        id: "terrafirmacraft".into(),
        version: "1.20.1_3.2.12".into(),
    };

    let minerals = data.minerals_for(&key).unwrap();

    let copper_minerals = minerals.get("copper").unwrap();
    assert!(!copper_minerals.is_empty());
    assert_eq!(copper_minerals[0].name, "Small Native Copper");
}
