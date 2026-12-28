use std::collections::HashMap;

use super::{EntryPatch, OutputsPatchRaw};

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

    Ok(())
}

pub(super) fn apply_minerals_patch(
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

pub(super) fn apply_outputs_patch(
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn apply_entry_patch_removes_and_appends() {
        let mut entries = vec![
            json!({"name": "A", "yield": 1}),
            json!({"name": "B", "yield": 2}),
        ];
        let patch = EntryPatch {
            upsert: Some(vec![json!({"name": "C", "yield": 3})]),
            remove: Some(vec!["B".to_string()]),
        };

        apply_entry_patch(&mut entries, &patch, "minerals.tin").unwrap();

        let names: Vec<&str> = entries
            .iter()
            .map(|e| e["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, vec!["A", "C"]);
    }

    #[test]
    fn apply_entry_patch_merges_existing_entry() {
        let mut entries = vec![json!({"name": "A", "yield": 1})];
        let patch = EntryPatch {
            upsert: Some(vec![json!({"name": "A", "yield": 99})]),
            remove: None,
        };

        apply_entry_patch(&mut entries, &patch, "minerals.tin").unwrap();

        assert_eq!(entries, vec![json!({"name": "A", "yield": 99})]);
    }

    #[test]
    fn apply_minerals_patch_adds_and_removes_groups() {
        let mut minerals = json!({"tin": [{"name": "Cassiterite Dust", "yield": 144}]});
        let patch = HashMap::from([
            (
                "tin".to_string(),
                EntryPatch {
                    upsert: None,
                    remove: Some(vec!["Cassiterite Dust".to_string()]),
                },
            ),
            (
                "electrum".to_string(),
                EntryPatch {
                    upsert: Some(vec![
                        json!({"name": "Tiny Pile of Electrum Dust", "yield": 16}),
                    ]),
                    remove: None,
                },
            ),
        ]);

        apply_minerals_patch(&mut minerals, &patch).unwrap();

        assert!(minerals.get("tin").is_none());
        assert_eq!(
            minerals["electrum"][0]["name"],
            "Tiny Pile of Electrum Dust"
        );
    }

    #[test]
    fn apply_outputs_patch_updates_alloys() {
        let mut outputs = json!({"metals": [{"name": "copper"}], "alloys": []});
        let patch = OutputsPatchRaw {
            metals: None,
            alloys: Some(EntryPatch {
                upsert: Some(vec![json!({"name": "electrum", "components": []})]),
                remove: None,
            }),
        };

        apply_outputs_patch(&mut outputs, &patch).unwrap();

        assert_eq!(outputs["alloys"][0]["name"], "electrum");
    }
}
