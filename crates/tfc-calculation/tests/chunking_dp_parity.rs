//! Table-for-table parity of the chunk splitting and knapsack DP stages
//! against the TypeScript engine. The expected vectors in
//! `tests/fixtures/chunking_dp_parity.json` were produced by running the
//! real `ChunkingService` / `DPService` over the corpus (including
//! tie-prone equal-`yield` groups); this suite replays every scenario
//! through the Rust API and asserts the observable outputs match: the
//! reachable-sum set and each reconstruction with its mineral ordering.

use std::fs;

use serde::Deserialize;
use tfc_calculation::ComponentDp;
use tfcc_types::QuantifiedMineral;

#[derive(Debug, Deserialize)]
struct ParityScenario {
    name: String,
    cap: u32,
    minerals: Vec<QuantifiedMineral>,
    reachable_sums: Vec<u32>,
    cases: Vec<ParityCase>,
}

#[derive(Debug, Deserialize)]
struct ParityCase {
    target: u32,
    reachable: bool,
    reconstruction: Vec<QuantifiedMineral>,
}

fn load_scenarios() -> Vec<ParityScenario> {
    let path = format!(
        "{}/tests/fixtures/chunking_dp_parity.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let raw = fs::read_to_string(&path).expect("parity fixture JSON must exist");
    serde_json::from_str(&raw).expect("parity fixture JSON must deserialize")
}

fn usage(minerals: &[QuantifiedMineral]) -> Vec<(&str, u32)> {
    minerals
        .iter()
        .map(|entry| (entry.mineral.name.as_str(), entry.quantity))
        .collect()
}

#[test]
fn parity_corpus_matches_typescript_reachability_and_reconstruction() {
    let scenarios = load_scenarios();
    assert!(!scenarios.is_empty());

    for scenario in scenarios {
        let dp = ComponentDp::build(&scenario.name, &scenario.minerals, scenario.cap);

        let rust_reachable: Vec<u32> = (0..=scenario.cap)
            .filter(|sum| dp.is_reachable(*sum))
            .collect();
        let name = &scenario.name;
        assert_eq!(
            rust_reachable, scenario.reachable_sums,
            "reachable table mismatch for scenario {name}"
        );

        for case in &scenario.cases {
            let target = case.target;
            assert_eq!(
                dp.is_reachable(case.target),
                case.reachable,
                "reachability mismatch for {name} at {target}"
            );
            assert_eq!(
                usage(&dp.reconstruct_minerals(case.target)),
                usage(&case.reconstruction),
                "reconstruction mismatch for {name} at {target}"
            );
        }
    }
}

/// The full reconstructed `QuantifiedMineral` (metadata included, not just
/// name + quantity) must match for the tie-prone scenarios.
#[test]
fn tie_prone_reconstruction_matches_full_mineral_payload() {
    let tie_cases: Vec<ParityScenario> = load_scenarios()
        .into_iter()
        .filter(|scenario| scenario.name.starts_with("tie_"))
        .collect();
    assert_eq!(tie_cases.len(), 4, "tie-prone corpus must stay in place");

    for scenario in tie_cases {
        let dp = ComponentDp::build(&scenario.name, &scenario.minerals, scenario.cap);
        for case in &scenario.cases {
            let name = &scenario.name;
            let target = case.target;
            assert_eq!(
                dp.reconstruct_minerals(case.target),
                case.reconstruction,
                "full reconstruction mismatch for {name} at {target}"
            );
        }
    }
}
