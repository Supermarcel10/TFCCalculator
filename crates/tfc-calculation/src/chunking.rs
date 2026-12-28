use tfcc_types::{Mineral, QuantifiedMineral};

/// A power-of-2 sized bundle of units cut from one mineral, the item the
/// 0/1 knapsack DP operates on. Mirrors the TypeScript `Chunk`, minus the
/// redundant reference to the full available quantity.
#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    /// Total millibuckets this chunk contributes (`yield_mb × qty`).
    /// Widened to `u64` because the TypeScript original multiplies IEEE
    /// doubles and never overflows; the DP discards oversized chunks.
    pub weight_mb: u64,
    /// How many units of the mineral this chunk represents.
    pub qty: u32,
    /// The mineral this chunk was cut from.
    pub mineral: Mineral,
}

/// Behavioural re-implementation of `ChunkingService.splitIntoChunks`:
/// greedily cuts bundles of 1, 2, 4, … units, each bundle at most halving
/// the remainder, so every count up to the total is expressible as a
/// subset. This is deliberately *not* the canonical binary decomposition:
/// a quantity of 2 splits into `[1, 1]`, not `[2]`, matching the TypeScript
/// doubling loop (`take = Math.min(k, remaining)`).
pub fn split_into_chunks(
    quantified: &QuantifiedMineral,
    clamp_units_to: Option<u32>,
) -> Vec<Chunk> {
    let max_units_useful =
        clamp_units_to.map_or(quantified.quantity, |clamp| quantified.quantity.min(clamp));

    let mut chunks = Vec::new();
    let mut remaining = max_units_useful;
    let mut bundle_size: u64 = 1;
    while remaining > 0 {
        let take = bundle_size.min(u64::from(remaining)) as u32;
        chunks.push(Chunk {
            weight_mb: u64::from(quantified.mineral.yield_mb) * u64::from(take),
            qty: take,
            mineral: quantified.mineral.clone(),
        });
        remaining -= take;
        bundle_size = bundle_size.saturating_mul(2);
    }
    chunks
}

/// Behavioural re-implementation of `ChunkingService.splitAllIntoChunks`:
/// chunks every mineral, each clamped to the most units that can still
/// fit into `cap` millibuckets, concatenated in mineral order — that
/// order feeds straight into the DP's tie-breaking, so it is observable.
pub fn split_all_into_chunks(minerals: &[QuantifiedMineral], cap: u32) -> Vec<Chunk> {
    minerals
        .iter()
        .flat_map(|quantified| {
            // Division by a zero yield has no usable units, mirroring the
            // TypeScript `qm.yield > 0 ? Math.floor(cap / qm.yield) : 0`.
            let max_units_for_this_mineral =
                cap.checked_div(quantified.mineral.yield_mb).unwrap_or(0);
            split_into_chunks(quantified, Some(max_units_for_this_mineral))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;
    use tfcc_types::MineralUseCase;

    fn quantified_mineral(name: &str, yield_mb: u32, quantity: u32) -> QuantifiedMineral {
        QuantifiedMineral {
            mineral: Mineral {
                name: name.into(),
                produces: "iron".into(),
                yield_mb,
                uses: Some(vec![MineralUseCase::Vessel, MineralUseCase::Crucible]),
            },
            quantity,
        }
    }

    fn qtys(chunks: &[Chunk]) -> Vec<u32> {
        chunks.iter().map(|chunk| chunk.qty).collect()
    }

    #[rstest]
    #[case(0, vec![])]
    #[case(1, vec![1])]
    #[case(2, vec![1, 1])]
    #[case(3, vec![1, 2])]
    #[case(4, vec![1, 2, 1])]
    #[case(5, vec![1, 2, 2])]
    #[case(7, vec![1, 2, 4])]
    #[case(10, vec![1, 2, 4, 3])]
    fn splits_units_with_doubling_quirk(#[case] quantity: u32, #[case] expected: Vec<u32>) {
        let quantified = quantified_mineral("Iron Ore", 100, quantity);
        assert_eq!(qtys(&split_into_chunks(&quantified, None)), expected);
    }

    #[test]
    fn weights_are_yield_times_bundle_units() {
        let quantified = quantified_mineral("Iron Ore", 144, 7);
        assert_eq!(
            split_into_chunks(&quantified, None)
                .iter()
                .map(|chunk| chunk.weight_mb)
                .collect::<Vec<_>>(),
            vec![144, 288, 576]
        );
    }

    #[test]
    fn clamps_units_to_requested_bound() {
        let quantified = quantified_mineral("Iron Ore", 100, 10);
        assert_eq!(qtys(&split_into_chunks(&quantified, Some(3))), vec![1, 2]);
    }

    #[test]
    fn zero_yield_still_splits_into_zero_weight_chunks() {
        let quantified = quantified_mineral("Useless", 0, 2);
        let chunks = split_into_chunks(&quantified, None);
        assert_eq!(qtys(&chunks), vec![1, 1]);
        assert!(chunks.iter().all(|chunk| chunk.weight_mb == 0));
    }

    #[test]
    fn splits_all_minerals_clamped_to_cap() {
        // Arrange
        let minerals = vec![
            quantified_mineral("Iron Ore", 100, 5), // cap allows 3 units
            quantified_mineral("Iron Dust", 50, 2), // cap allows 6, only 2 held
            quantified_mineral("Dead", 0, 10),      // zero yield → no usable units
        ];

        // Act
        let chunks = split_all_into_chunks(&minerals, 300);

        // Assert
        assert_eq!(
            chunks
                .iter()
                .map(|chunk| (chunk.mineral.name.as_str(), chunk.qty))
                .collect::<Vec<_>>(),
            vec![
                ("Iron Ore", 1),
                ("Iron Ore", 2),
                ("Iron Dust", 1),
                ("Iron Dust", 1)
            ]
        );
    }

    #[test]
    fn chunks_carry_full_mineral_metadata() {
        let minerals = vec![quantified_mineral("Iron Ore", 100, 2)];
        for chunk in split_all_into_chunks(&minerals, 1000) {
            assert_eq!(chunk.mineral.name, "Iron Ore");
            assert_eq!(chunk.mineral.produces, "iron");
            assert_eq!(
                chunk.mineral.uses.as_deref(),
                Some(&[MineralUseCase::Vessel, MineralUseCase::Crucible][..])
            );
        }
    }
}
