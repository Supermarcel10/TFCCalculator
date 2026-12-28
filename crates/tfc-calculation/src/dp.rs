use tfcc_types::QuantifiedMineral;

use crate::chunking::{Chunk, split_all_into_chunks};

/// Per-component 0/1 knapsack table over power-of-2 chunk bundles,
/// mirroring the TypeScript `ComponentDP`. Only reachability and the
/// reconstruction it feeds are observable; the backing arrays here are
/// `Vec<Option<u32>>` instead of `Int32Array` with `-1` sentinels.
#[derive(Debug, Clone, PartialEq)]
pub struct ComponentDp {
    pub component: String,
    pub cap: u32,
    chunks: Vec<Chunk>,
    /// `reachable[s]` — exact `s` millibuckets is achievable.
    reachable: Vec<bool>,
    /// Sum before the last chunk was added to first reach `s`.
    prev_sum: Vec<Option<u32>>,
    /// Index of the chunk that first reached `s`.
    last_chunk_index: Vec<Option<usize>>,
}

impl ComponentDp {
    /// Behavioural re-implementation of `DPService.buildComponentDP`.
    ///
    /// Chunks are consumed in split order and the sweep descends, so each
    /// chunk is used at most once per path and the *first* predecessor to
    /// reach a sum claims it. That first-wins choice is the tie-break the
    /// TypeScript engine exhibits, so it is part of the contract, not an
    /// implementation detail.
    pub fn build(component: &str, minerals: &[QuantifiedMineral], cap: u32) -> Self {
        let chunks = split_all_into_chunks(minerals, cap);
        let span = cap as usize + 1;

        let mut reachable = vec![false; span];
        let mut prev_sum = vec![None; span];
        let mut last_chunk_index = vec![None; span];
        reachable[0] = true;

        for (index, chunk) in chunks.iter().enumerate() {
            let Ok(weight) = usize::try_from(chunk.weight_mb) else {
                continue;
            };
            if weight == 0 || weight > cap as usize {
                continue;
            }
            for sum_before in (0..=(cap as usize - weight)).rev() {
                let sum_after = sum_before + weight;
                if reachable[sum_before] && !reachable[sum_after] {
                    reachable[sum_after] = true;
                    prev_sum[sum_after] = Some(sum_before as u32);
                    last_chunk_index[sum_after] = Some(index);
                }
            }
        }

        Self {
            component: component.to_string(),
            cap,
            chunks,
            reachable,
            prev_sum,
            last_chunk_index,
        }
    }

    /// Whether exactly `sum` millibuckets can be assembled, mirroring
    /// `dp.reachable[sum]`; out-of-range sums are unreachable just like an
    /// out-of-bounds typed-array read is falsy.
    pub fn is_reachable(&self, sum: u32) -> bool {
        self.reachable.get(sum as usize).copied().unwrap_or(false)
    }

    /// Behavioural re-implementation of `DPService.reconstructMinerals`:
    /// walk the first-witness chain from `target_sum` back to zero and
    /// merge chunk quantities per mineral name. Minerals appear in the
    /// order their chunks are met walking *down* from the target — the
    /// insertion order of the TypeScript `Map` — which the caller exposes
    /// as `usedMinerals`, so it is part of the contract.
    pub fn reconstruct_minerals(&self, target_sum: u32) -> Vec<QuantifiedMineral> {
        let mut used: Vec<QuantifiedMineral> = Vec::new();
        let mut sum = target_sum;

        while sum > 0 {
            let Some(index) = self.last_chunk_at(sum) else {
                break;
            };
            let chunk = &self.chunks[index];
            match used
                .iter_mut()
                .find(|entry| entry.mineral.name == chunk.mineral.name)
            {
                Some(existing) => existing.quantity += chunk.qty,
                None => used.push(QuantifiedMineral {
                    mineral: chunk.mineral.clone(),
                    quantity: chunk.qty,
                }),
            }
            sum = self.prev_sum_at(sum);
        }

        used
    }

    fn last_chunk_at(&self, sum: u32) -> Option<usize> {
        self.last_chunk_index.get(sum as usize).copied().flatten()
    }

    /// The TypeScript chain advances with `sum = prevSum[sum]`, where a
    /// `-1` predecessor drops the walk out of range and ends it.
    fn prev_sum_at(&self, sum: u32) -> u32 {
        self.prev_sum
            .get(sum as usize)
            .copied()
            .flatten()
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tfcc_types::Mineral;

    fn quantified_mineral(name: &str, yield_mb: u32, quantity: u32) -> QuantifiedMineral {
        QuantifiedMineral {
            mineral: Mineral {
                name: name.into(),
                produces: "iron".into(),
                yield_mb,
                uses: None,
            },
            quantity,
        }
    }

    fn summary(minerals: &[QuantifiedMineral]) -> Vec<(&str, u32)> {
        minerals
            .iter()
            .map(|entry| (entry.mineral.name.as_str(), entry.quantity))
            .collect()
    }

    #[test]
    fn builds_reachability_for_simple_split() {
        let dp = ComponentDp::build("iron", &[quantified_mineral("Iron Ore", 100, 3)], 300);

        assert_eq!(dp.component, "iron");
        assert_eq!(dp.cap, 300);
        assert!(dp.is_reachable(0));
        assert!(dp.is_reachable(100));
        assert!(dp.is_reachable(200));
        assert!(dp.is_reachable(300));
        assert!(!dp.is_reachable(250));
        assert!(!dp.is_reachable(301));
    }

    #[test]
    fn zero_yield_minerals_leave_only_zero_reachable() {
        let dp = ComponentDp::build("iron", &[quantified_mineral("Iron", 0, 10)], 100);

        assert!(dp.is_reachable(0));
        for sum in 1..=100 {
            assert!(!dp.is_reachable(sum), "sum {sum} must be unreachable");
        }
        assert_eq!(dp.reconstruct_minerals(0), vec![]);
    }

    #[test]
    fn units_are_clamped_to_cap_so_no_chunk_exceeds_it() {
        // 7 units held but cap only tolerates 3; the [1,2,4] tail is cut
        // off, so only 100/200-weight chunks enter the table.
        let dp = ComponentDp::build("iron", &[quantified_mineral("Iron Ore", 100, 7)], 300);

        assert!(!dp.is_reachable(400));
        assert_eq!(
            summary(&dp.reconstruct_minerals(300)),
            vec![("Iron Ore", 3)]
        );
    }

    #[test]
    fn equal_cost_ties_reconstruct_in_descending_walk_order() {
        // Arrange — two equal-yield minerals, target 300 is also reachable
        // as (Iron Ore 1 + Iron Dust 2); TS picks the later chunks first
        // and lists Iron Dust before Iron Ore.
        let minerals = [
            quantified_mineral("Iron Ore", 100, 2),
            quantified_mineral("Iron Dust", 100, 2),
        ];
        let dp = ComponentDp::build("iron", &minerals, 400);

        // Act / Assert
        assert_eq!(
            summary(&dp.reconstruct_minerals(300)),
            vec![("Iron Dust", 1), ("Iron Ore", 2)]
        );
        assert_eq!(
            summary(&dp.reconstruct_minerals(200)),
            vec![("Iron Ore", 2)]
        );
    }

    #[test]
    fn reconstruction_merges_repeated_mineral_across_path() {
        let minerals = [quantified_mineral("Iron Ore", 100, 3)];
        let dp = ComponentDp::build("iron", &minerals, 300);

        assert_eq!(
            summary(&dp.reconstruct_minerals(300)),
            vec![("Iron Ore", 3)]
        );
    }

    #[test]
    fn reconstruction_stops_on_broken_chain() {
        // Arrange — reachable[200] set but no predecessor recorded.
        let mut dp = ComponentDp::build("iron", &[quantified_mineral("Iron Ore", 100, 2)], 200);
        dp.last_chunk_index[200] = None;

        // Act / Assert
        assert_eq!(dp.reconstruct_minerals(200), []);
    }
}
