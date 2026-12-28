use tfcc_types::VersionType;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VersionKey {
    pub version_type: VersionType,
    pub id: String,
    pub version: String,
}

impl VersionKey {
    pub(crate) fn from_asset_path(path: &str) -> Option<Self> {
        let mut parts = path.split('/');

        let version_type = match parts.next()? {
            "mod" => VersionType::Mod,
            "modpack" => VersionType::Modpack,
            _ => return None,
        };
        let id = parts.next()?.to_string();
        let version = parts.next()?.to_string();

        Some(Self {
            version_type,
            id,
            version,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modpack_path() {
        let key = VersionKey::from_asset_path("modpack/terrafirmagreg/1.20.x_0.7.x/minerals.json")
            .unwrap();

        assert_eq!(key.version_type, VersionType::Modpack);
        assert_eq!(key.id, "terrafirmagreg");
        assert_eq!(key.version, "1.20.x_0.7.x");
    }

    #[test]
    fn parses_mod_path() {
        let key =
            VersionKey::from_asset_path("mod/terrafirmacraft/1.20.1_3.2.12/outputs.json").unwrap();

        assert_eq!(key.version_type, VersionType::Mod);
        assert_eq!(key.id, "terrafirmacraft");
        assert_eq!(key.version, "1.20.1_3.2.12");
    }

    #[test]
    fn rejects_non_version_paths() {
        assert!(VersionKey::from_asset_path("gameversions.json").is_none());
        assert!(
            VersionKey::from_asset_path("unknown/terrafirmagreg/1.20.x_0.7.x/minerals.json")
                .is_none()
        );
    }
}
