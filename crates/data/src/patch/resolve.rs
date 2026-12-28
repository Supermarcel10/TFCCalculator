use std::collections::HashMap;

use crate::version_key::VersionKey;

use super::apply::{apply_minerals_patch, apply_outputs_patch};
use super::{ResolvedVersionData, VersionFiles, VersionPatch};

pub(crate) fn resolve_all(folders: &VersionFiles) -> HashMap<VersionKey, ResolvedVersionData> {
    let mut resolved = HashMap::new();

    for key in folders.keys() {
        let mut seen = Vec::new();
        match resolve_version(folders, key, &mut seen) {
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

fn resolve_version(
    folders: &VersionFiles,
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

        if let Some(minerals_patch) = &patch.minerals
            && let Err(e) = apply_minerals_patch(&mut resolved.minerals, minerals_patch)
        {
            tracing::warn!(key = ?key, error = %e, "failed to apply minerals patch, skipping");
            return None;
        }
        if let Some(outputs_patch) = &patch.outputs
            && let Err(e) = apply_outputs_patch(&mut resolved.outputs, outputs_patch)
        {
            tracing::warn!(key = ?key, error = %e, "failed to apply outputs patch, skipping");
            return None;
        }

        return Some(resolved);
    }

    let minerals_bytes = files.get("minerals.json")?;
    let outputs_bytes = files.get("outputs.json")?;
    let minerals: serde_json::Value = serde_json::from_slice(minerals_bytes).ok()?;
    let outputs: serde_json::Value = serde_json::from_slice(outputs_bytes).ok()?;

    Some(ResolvedVersionData { minerals, outputs })
}

#[cfg(test)]
mod tests {
    use tfcc_types::VersionType;

    use super::*;

    fn key(version: &str) -> VersionKey {
        VersionKey {
            version_type: VersionType::Modpack,
            id: "test".into(),
            version: version.into(),
        }
    }

    fn files(contents: &str) -> Vec<u8> {
        contents.as_bytes().to_vec()
    }

    #[test]
    fn resolves_patch_chain() {
        let base = key("base");
        let patched = key("patched");

        let folders = VersionFiles::from([
            (
                base.clone(),
                HashMap::from([
                    (
                        "minerals.json".to_string(),
                        files(r#"{"tin": [{"name": "Cassiterite Dust", "yield": 288}]}"#),
                    ),
                    (
                        "outputs.json".to_string(),
                        files(r#"{"metals": [], "alloys": []}"#),
                    ),
                ]),
            ),
            (
                patched.clone(),
                HashMap::from([(
                    "patch.json".to_string(),
                    files(
                        r#"{"base": "base", "minerals": {"tin": {"upsert": [{"name": "Cassiterite Dust", "yield": 144}]}}}"#,
                    ),
                )]),
            ),
        ]);

        let resolved = resolve_all(&folders);

        let tin = resolved[&patched].minerals["tin"].as_array().unwrap();
        assert_eq!(tin[0]["yield"].as_u64(), Some(144));
    }

    #[test]
    fn detects_cycles() {
        let a = key("a");
        let b = key("b");

        let folders = VersionFiles::from([
            (
                a.clone(),
                HashMap::from([("patch.json".to_string(), files(r#"{"base": "b"}"#))]),
            ),
            (
                b.clone(),
                HashMap::from([("patch.json".to_string(), files(r#"{"base": "a"}"#))]),
            ),
        ]);

        let resolved = resolve_all(&folders);

        assert!(resolved.is_empty());
    }
}
