use tfcc_data::{GameData, VersionKey};
use tfcc_types::VersionType;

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

// These era checks only pass if the patch chain resolves each version's
// data from its base correctly.

#[test]
fn cassiterite_dust_yield_changes_at_0_7_19() {
    let data = GameData::load();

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
    let data = GameData::load();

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
    let data = GameData::load();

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

    assert_eq!(invar_before.components[0].min, 60.0);
    assert_eq!(invar_after.components[0].min, 30.0);
}

#[test]
fn vanadium_magnetite_added_at_0_11_19() {
    let data = GameData::load();

    let has_vanadium = |version: &str| {
        data.minerals_for(&modpack_key(version))
            .unwrap()
            .get("iron")
            .unwrap()
            .iter()
            .any(|m| m.name == "Raw Vanadium Magnetite")
    };

    assert!(!has_vanadium("0.11.17"));
    assert!(has_vanadium("0.11.19"));
}

#[test]
fn electrum_added_at_0_13_18() {
    let data = GameData::load();

    let has_electrum = |version: &str| {
        data.outputs_for(&modpack_key(version))
            .unwrap()
            .iter()
            .any(|o| o.name == "electrum")
    };

    assert!(!has_electrum("0.12.0"));
    assert!(has_electrum("0.13.18"));
}
