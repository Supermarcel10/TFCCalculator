use tfcc_types::{QuantifiedMineral, SmeltingComponent};

/// A recipe component after key normalization, mirroring the TypeScript
/// `NormalizedComponent`.
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedComponent {
    pub component: String,
    pub min_pct: f64,
    pub max_pct: f64,
}

/// A raw inventory bucket: a caller-supplied key plus the minerals it maps
/// to. Modelled as an ordered entry rather than a `HashMap` because the
/// TypeScript engine iterates a `Map`, whose iteration and merge order is
/// insertion order — part of the observable behaviour we must reproduce.
#[derive(Debug, Clone, PartialEq)]
pub struct InventoryEntry {
    pub key: String,
    pub minerals: Vec<QuantifiedMineral>,
}

/// The inventory after key normalization: unique normalized keys in first
/// occurrence order, with colliding buckets concatenated in input order,
/// mirroring the TypeScript `InputNormalizationService.normalizeInventory`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NormalizedInventory {
    entries: Vec<InventoryEntry>,
}

/// Trim and lowercase a component or inventory key, mirroring the TypeScript
/// `normalizeKey`.
pub fn normalize_key(key: &str) -> String {
    key.trim().to_lowercase()
}

pub fn normalize_components(components: &[SmeltingComponent]) -> Vec<NormalizedComponent> {
    components
        .iter()
        .map(|component| NormalizedComponent {
            component: normalize_key(&component.mineral),
            min_pct: component.min,
            max_pct: component.max,
        })
        .collect()
}

impl NormalizedInventory {
    pub fn normalize(inventory: &[InventoryEntry]) -> Self {
        let mut normalized = Self::default();
        for entry in inventory {
            let key = normalize_key(&entry.key);
            match normalized.entries.iter_mut().find(|e| e.key == key) {
                Some(existing) => existing.minerals.extend(entry.minerals.iter().cloned()),
                None => normalized.entries.push(InventoryEntry {
                    key,
                    minerals: entry.minerals.clone(),
                }),
            }
        }
        normalized
    }

    /// The summed millibuckets available for a normalized component key,
    /// mirroring the TypeScript `totalAvailableForComponent` (missing keys
    /// contribute zero).
    pub(crate) fn total_available_for(&self, component: &str) -> f64 {
        self.entries
            .iter()
            .filter(|entry| entry.key == component)
            .flat_map(|entry| &entry.minerals)
            .map(|quantified| {
                f64::from(quantified.mineral.yield_mb) * f64::from(quantified.quantity)
            })
            .sum()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> &[InventoryEntry] {
        &self.entries
    }

    pub fn get(&self, key: &str) -> Option<&[QuantifiedMineral]> {
        self.entries
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| entry.minerals.as_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;
    use tfcc_types::Mineral;

    fn quantified_mineral(
        name: &str,
        produces: &str,
        yield_mb: u32,
        quantity: u32,
    ) -> QuantifiedMineral {
        QuantifiedMineral {
            mineral: Mineral {
                name: name.into(),
                produces: produces.into(),
                yield_mb,
                uses: None,
            },
            quantity,
        }
    }

    fn entry(key: &str, minerals: Vec<QuantifiedMineral>) -> InventoryEntry {
        InventoryEntry {
            key: key.into(),
            minerals,
        }
    }

    #[test]
    fn normalizes_component_names_preserving_order_and_bounds() {
        // Arrange
        let components = vec![
            SmeltingComponent {
                mineral: " IRON ".into(),
                min: 20.0,
                max: 40.0,
            },
            SmeltingComponent {
                mineral: "Copper".into(),
                min: 30.0,
                max: 50.0,
            },
        ];

        // Act
        let normalized = normalize_components(&components);

        // Assert
        assert_eq!(
            normalized,
            vec![
                NormalizedComponent {
                    component: "iron".into(),
                    min_pct: 20.0,
                    max_pct: 40.0
                },
                NormalizedComponent {
                    component: "copper".into(),
                    min_pct: 30.0,
                    max_pct: 50.0
                },
            ]
        );
    }

    #[test]
    fn normalizes_empty_components() {
        assert_eq!(normalize_components(&[]), vec![]);
    }

    #[test]
    fn normalizes_inventory_keys_and_combines_entries() {
        // Arrange
        let inventory = vec![
            entry(
                " IRON ",
                vec![quantified_mineral("Iron Ore", "iron", 100, 5)],
            ),
            entry(
                "iron",
                vec![quantified_mineral("Iron Dust", "iron", 100, 3)],
            ),
            entry(
                "COPPER",
                vec![quantified_mineral("Copper Ore", "copper", 100, 4)],
            ),
        ];

        // Act
        let normalized = NormalizedInventory::normalize(&inventory);

        // Assert: JS Map insertion order — first occurrence wins position,
        // colliding buckets concatenate in input order.
        assert_eq!(normalized.len(), 2);
        assert_eq!(
            normalized
                .entries()
                .iter()
                .map(|entry| entry.key.as_str())
                .collect::<Vec<_>>(),
            vec!["iron", "copper"]
        );
        let iron = normalized.get("iron").expect("iron bucket");
        assert_eq!(iron.len(), 2);
        assert_eq!(iron[0].mineral.name, "Iron Ore");
        assert_eq!(iron[1].mineral.name, "Iron Dust");
        assert_eq!(normalized.get("copper").expect("copper bucket").len(), 1);
    }

    #[test]
    fn normalizes_empty_inventory() {
        let normalized = NormalizedInventory::normalize(&[]);
        assert_eq!(normalized.len(), 0);
        assert!(normalized.is_empty());
    }

    #[rstest]
    #[case("  IRON  ", "iron")]
    #[case("Copper", "copper")]
    #[case("TiN ", "tin")]
    #[case("", "")]
    fn normalizes_keys(#[case] key: &str, #[case] expected: &str) {
        assert_eq!(normalize_key(key), expected);
    }

    #[test]
    fn totals_available_millibuckets_per_component() {
        // Arrange
        let inventory = vec![
            entry("iron", vec![quantified_mineral("Iron Ore", "iron", 100, 5)]),
            entry("IRON", vec![quantified_mineral("Iron Dust", "iron", 50, 4)]),
        ];
        let normalized = NormalizedInventory::normalize(&inventory);

        // Act / Assert
        assert_eq!(normalized.total_available_for("iron"), 700.0);
        assert_eq!(normalized.total_available_for("copper"), 0.0);
    }
}
