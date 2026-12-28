use crate::error::{CalculationStatus, Shortfall};
use crate::normalization::{NormalizedComponent, NormalizedInventory};

/// Behavioural re-implementation of `ValidationService.validateInput`:
/// rejects impossible targets, empty recipes, per-component minimums and
/// insufficient total material, short-circuiting in the same order as the
/// TypeScript engine so the first failing component wins.
///
/// `interval_mb` only controls the ingot hint on the shortfall message,
/// matching the optional `flagValues.intervalMb` passed by the resolution
/// strategies.
pub fn validate_input(
    target_mb: f64,
    normalized_components: &[NormalizedComponent],
    normalized_inventory: &NormalizedInventory,
    interval_mb: Option<f64>,
) -> Result<(), CalculationStatus> {
    if !is_positive_integer(target_mb) {
        return Err(CalculationStatus::TargetMbNotPositiveInteger);
    }

    if normalized_components.is_empty() {
        return Err(CalculationStatus::ComponentsRequired);
    }

    let mut total_available_from_recipe = 0.0;
    for component in normalized_components {
        let minimum_mb = minimum_required_mb(component.min_pct, target_mb);
        let available = normalized_inventory.total_available_for(&component.component);
        total_available_from_recipe += available;

        if available < minimum_mb {
            return Err(CalculationStatus::InsufficientSpecificMineralMb {
                mineral: component.component.clone(),
                shortfall: Shortfall::measure(minimum_mb - available, interval_mb),
            });
        }
    }

    if total_available_from_recipe < target_mb {
        return Err(CalculationStatus::InsufficientTotalMb {
            shortfall: Shortfall::measure(target_mb - total_available_from_recipe, interval_mb),
        });
    }

    Ok(())
}

/// Mirror of JS `Number.isFinite(v) && v > 0 && Number.isInteger(v)`;
/// rejects zero, negatives, fractions, infinities and NaN alike.
fn is_positive_integer(value: f64) -> bool {
    value.is_finite() && value > 0.0 && value.fract() == 0.0
}

fn minimum_required_mb(min_pct: f64, target_mb: f64) -> f64 {
    ((min_pct / 100.0) * target_mb).ceil()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::OutputCode;
    use crate::normalization::InventoryEntry;
    use rstest::rstest;
    use tfcc_types::Mineral;

    fn component(component: &str, min_pct: f64, max_pct: f64) -> NormalizedComponent {
        NormalizedComponent {
            component: component.into(),
            min_pct,
            max_pct,
        }
    }

    /// Mirror of the `createQuantifiedMineral` test helper: one ore bucket
    /// of `yield_mb` per unit, keyed by its produces name.
    fn mineral(name: &str, produces: &str, yield_mb: u32) -> Mineral {
        Mineral {
            name: name.into(),
            produces: produces.trim().to_lowercase(),
            yield_mb,
            uses: None,
        }
    }

    fn inventory(entries: &[(&str, u32, u32)]) -> NormalizedInventory {
        let raw: Vec<InventoryEntry> = entries
            .iter()
            .map(|(key, yield_mb, quantity)| InventoryEntry {
                key: (*key).into(),
                minerals: vec![tfcc_types::QuantifiedMineral {
                    mineral: mineral(key, key, *yield_mb),
                    quantity: *quantity,
                }],
            })
            .collect();
        NormalizedInventory::normalize(&raw)
    }

    #[test]
    fn accepts_correct_input() {
        // Arrange: jest "should return valid for correct input"
        let components = vec![component("iron", 20.0, 40.0)];
        let normalized_inventory = inventory(&[("iron", 100, 10)]);

        // Act
        let result = validate_input(1000.0, &components, &normalized_inventory, None);

        // Assert
        assert_eq!(result, Ok(()));
    }

    #[rstest]
    #[case(0.0)]
    #[case(-100.0)]
    #[case(100.5)]
    #[case(f64::INFINITY)]
    #[case(f64::NEG_INFINITY)]
    #[case(f64::NAN)]
    fn rejects_non_integer_target_mb(#[case] target_mb: f64) {
        // Arrange: jest "should reject non-integer targetMb"
        let components = vec![component("iron", 20.0, 40.0)];
        let normalized_inventory = inventory(&[]);

        // Act
        let result = validate_input(target_mb, &components, &normalized_inventory, None);

        // Assert
        let status = result.expect_err("invalid targetMb must be rejected");
        assert_eq!(status.output_code(), OutputCode::BadRequest);
        assert!(status.to_string().contains("positive integer"));
    }

    #[test]
    fn rejects_empty_components() {
        // Arrange: jest "should reject empty components"
        let normalized_inventory = inventory(&[]);

        // Act
        let result = validate_input(1000.0, &[], &normalized_inventory, None);

        // Assert
        let status = result.expect_err("empty components must be rejected");
        assert_eq!(status.output_code(), OutputCode::BadRequest);
        assert_eq!(status.to_string(), "components are required");
    }

    #[test]
    fn rejects_insufficient_total_material() {
        // Arrange: jest "should reject insufficient total material" — 500mB
        // available against a 1000mB target whose minimum passes.
        let components = vec![component("iron", 20.0, 40.0)];
        let normalized_inventory = inventory(&[("iron", 100, 5)]);

        // Act
        let result = validate_input(1000.0, &components, &normalized_inventory, None);

        // Assert
        assert_eq!(
            result,
            Err(CalculationStatus::InsufficientTotalMb {
                shortfall: Shortfall {
                    mb: 500,
                    ingots: None
                }
            })
        );
        assert_eq!(
            result
                .expect_err("insufficient total must be rejected")
                .output_code(),
            OutputCode::InsufficientTotalMb
        );
    }

    #[test]
    fn rejects_insufficient_specific_mineral() {
        // Arrange: jest "should reject insufficient specific mineral" —
        // copper holds 100mB against a 200mB minimum.
        let components = vec![
            component("iron", 60.0, 80.0),
            component("copper", 20.0, 40.0),
        ];
        let normalized_inventory = inventory(&[("iron", 100, 10), ("copper", 100, 1)]);

        // Act
        let result = validate_input(1000.0, &components, &normalized_inventory, None);

        // Assert
        let status = result.expect_err("insufficient copper must be rejected");
        assert_eq!(
            status.output_code(),
            OutputCode::InsufficientSpecificMineralMb
        );
        assert!(
            status
                .to_string()
                .contains("Not enough copper for minimum requirement")
        );
    }

    #[test]
    fn accepts_multiple_components() {
        // Arrange: jest "should handle multiple components validation" —
        // 800mB iron and 600mB copper against minimums of 300 and 200.
        let components = vec![
            component("iron", 30.0, 50.0),
            component("copper", 20.0, 40.0),
        ];
        let normalized_inventory = inventory(&[("iron", 100, 8), ("copper", 100, 6)]);

        // Act / Assert
        assert_eq!(
            validate_input(1000.0, &components, &normalized_inventory, None),
            Ok(())
        );
    }

    #[test]
    fn rounds_shortfall_up_to_whole_ingots_with_interval() {
        // Arrange: jest "should round up shortfall to whole ingots when
        // intervalMb is provided" — 580mB required, 400mB available, 144mB
        // ingots → 180mB is 2 ingots.
        let components = vec![component("lead", 50.0, 100.0)];
        let normalized_inventory = inventory(&[("lead", 100, 4)]);

        // Act
        let result = validate_input(1160.0, &components, &normalized_inventory, Some(144.0));

        // Assert
        let status = result.expect_err("insufficient lead must be rejected");
        assert_eq!(
            status.output_code(),
            OutputCode::InsufficientSpecificMineralMb
        );
        let message = status.to_string();
        assert!(message.contains("180mB"), "unexpected message: {message}");
        assert!(
            message.contains("2 ingots"),
            "unexpected message: {message}"
        );
    }

    #[test]
    fn classifies_unknown_mineral_as_insufficient_specific_mineral() {
        // Arrange: a component the inventory never mentions resolves to an
        // empty bucket, exactly like the TS `get(component) ?? []`.
        let components = vec![component("tungsten", 10.0, 20.0)];
        let normalized_inventory = inventory(&[("iron", 100, 100)]);

        // Act
        let result = validate_input(1000.0, &components, &normalized_inventory, None);

        // Assert
        assert_eq!(
            result,
            Err(CalculationStatus::InsufficientSpecificMineralMb {
                mineral: "tungsten".into(),
                shortfall: Shortfall {
                    mb: 100,
                    ingots: None
                }
            })
        );
    }

    #[rstest]
    #[case(r#"{"name": "Iron Ore", "yield": 100}"#, "missing quantity")]
    #[case(r#"{"name": "Iron Ore", "quantity": -3}"#, "negative quantity")]
    #[case(r#"{"quantity": 3}"#, "missing mineral fields")]
    fn rejects_malformed_mineral_at_boundary(#[case] json: &str, #[case] reason: &str) {
        // Negative quantities and missing fields never reach validation:
        // they fail deserialization, classified as BAD_REQUEST at the
        // boundary. QuantifiedMineral nests a full Mineral in Rust, so
        // "unknown mineral" only concerns component keys, covered above.
        let result = serde_json::from_str::<tfcc_types::QuantifiedMineral>(json);
        assert!(result.is_err(), "{reason} must fail to deserialize: {json}");
    }

    #[rstest]
    #[case(r#"{"mineral": "iron", "min": 10}"#, "missing max")]
    #[case(r#"{"min": 10, "max": 20}"#, "missing mineral")]
    fn rejects_malformed_component_at_boundary(#[case] json: &str, #[case] reason: &str) {
        let result = serde_json::from_str::<tfcc_types::SmeltingComponent>(json);
        assert!(result.is_err(), "{reason} must fail to deserialize: {json}");
    }
}
