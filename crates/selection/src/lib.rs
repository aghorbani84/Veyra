//! Pure, deterministic decision primitives. No probing or networking occurs here.

pub mod batch;

use std::collections::HashSet;

/// Reference baselines, not calibrated Veyra performance claims.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    pub batch_width: usize,
    pub spare_limit: usize,
    pub learning_rx_bytes: u64,
    pub country_min_configs: usize,
    pub outage_min_distinct: usize,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            batch_width: 15,
            spare_limit: 4,
            learning_rx_bytes: 4096,
            country_min_configs: 10,
            outage_min_distinct: 5,
        }
    }
}

/// Cancellations are not candidate failures. A country lookup failure can still
/// prove the proxy carried traffic and must be counted in `proved`.
#[derive(Clone, Copy, Debug)]
pub struct Round {
    pub distinct_tested: usize,
    pub distinct_failed: usize,
    pub proved: usize,
    pub cancelled: bool,
}

pub fn may_record_failures(policy: Policy, round: Round) -> bool {
    if round.cancelled
        || round.distinct_failed > round.distinct_tested
        || round.proved > round.distinct_tested
        || round.distinct_failed.saturating_add(round.proved) > round.distinct_tested
    {
        return false;
    }
    if round.proved > 0 {
        return true;
    }
    !(round.distinct_tested >= policy.outage_min_distinct
        && round.distinct_failed == round.distinct_tested)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExternalHealth {
    Alive,
    Down,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntryVerdict {
    Healthy,
    Ghost,
    WaitForNetwork,
    Defer,
}

/// A ghost verdict needs an outage-shaped batch, an independently dead entry,
/// and an independently alive outside network. Unknown evidence never convicts.
pub fn classify_entry(
    outside: ExternalHealth,
    entry: ExternalHealth,
    outage_shaped: bool,
) -> EntryVerdict {
    match (outside, entry, outage_shaped) {
        (ExternalHealth::Down, _, _) => EntryVerdict::WaitForNetwork,
        (ExternalHealth::Unknown, _, _) => EntryVerdict::Defer,
        (ExternalHealth::Alive, ExternalHealth::Alive, _) => EntryVerdict::Healthy,
        (ExternalHealth::Alive, ExternalHealth::Down, true) => EntryVerdict::Ghost,
        _ => EntryVerdict::Defer,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LearningOutcome {
    Waiting,
    Rebased,
    Committed,
    Discarded,
}

/// Tracks a winner against a specific network and process generation.
#[derive(Debug)]
pub struct LearningGate {
    network: String,
    generation: u64,
    baseline: u64,
    settled: bool,
}

impl LearningGate {
    pub fn new(network: String, generation: u64, baseline: u64) -> Self {
        Self {
            network,
            generation,
            baseline,
            settled: false,
        }
    }

    pub fn observe(
        &mut self,
        policy: Policy,
        network: &str,
        generation: u64,
        alive: bool,
        total_received: u64,
    ) -> LearningOutcome {
        if self.settled || !alive || self.network != network || self.generation != generation {
            self.settled = true;
            return LearningOutcome::Discarded;
        }
        if total_received < self.baseline {
            self.baseline = total_received;
            return LearningOutcome::Rebased;
        }
        if total_received - self.baseline >= policy.learning_rx_bytes {
            self.settled = true;
            LearningOutcome::Committed
        } else {
            LearningOutcome::Waiting
        }
    }
}

/// One incident's finite plan. A combination is returned at most once, even if
/// input contains duplicates. The caller may impose a shorter wall-clock budget.
pub fn bounded_attempts<T: Clone + Eq + std::hash::Hash>(candidates: &[T], limit: usize) -> Vec<T> {
    let mut seen = HashSet::new();
    candidates
        .iter()
        .filter(|item| seen.insert((*item).clone()))
        .take(limit)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outage_cluster_and_cancellation_do_not_condemn() {
        let p = Policy::default();
        let mut round = Round {
            distinct_tested: 4,
            distinct_failed: 4,
            proved: 0,
            cancelled: false,
        };
        assert!(may_record_failures(p, round));
        round.distinct_tested = 5;
        round.distinct_failed = 5;
        assert!(!may_record_failures(p, round));
        round.distinct_failed = 4;
        round.proved = 1;
        assert!(may_record_failures(p, round));
        round.cancelled = true;
        assert!(!may_record_failures(p, round));
    }

    #[test]
    fn inconsistent_counts_do_not_condemn() {
        let round = Round {
            distinct_tested: 2,
            distinct_failed: 2,
            proved: 1,
            cancelled: false,
        };
        assert!(!may_record_failures(Policy::default(), round));
    }

    #[test]
    fn outside_unknown_never_labels_ghost() {
        assert_eq!(
            classify_entry(ExternalHealth::Unknown, ExternalHealth::Down, true),
            EntryVerdict::Defer
        );
        assert_eq!(
            classify_entry(ExternalHealth::Down, ExternalHealth::Down, true),
            EntryVerdict::WaitForNetwork
        );
        assert_eq!(
            classify_entry(ExternalHealth::Alive, ExternalHealth::Down, true),
            EntryVerdict::Ghost
        );
        assert_eq!(
            classify_entry(ExternalHealth::Alive, ExternalHealth::Down, false),
            EntryVerdict::Defer
        );
    }

    #[test]
    fn learning_requires_data_and_respects_counter_reset() {
        let p = Policy::default();
        let mut gate = LearningGate::new("network".into(), 1, 100);
        assert_eq!(
            gate.observe(p, "network", 1, true, 4195),
            LearningOutcome::Waiting
        );
        assert_eq!(
            gate.observe(p, "network", 1, true, 1),
            LearningOutcome::Rebased
        );
        assert_eq!(
            gate.observe(p, "network", 1, true, 4097),
            LearningOutcome::Committed
        );
        assert_eq!(
            gate.observe(p, "network", 1, true, 9000),
            LearningOutcome::Discarded
        );
    }

    #[test]
    fn changed_generation_or_network_discards_learning() {
        let mut gate = LearningGate::new("a".into(), 1, 0);
        assert_eq!(
            gate.observe(Policy::default(), "b", 1, true, 5000),
            LearningOutcome::Discarded
        );
        let mut gate = LearningGate::new("a".into(), 1, 0);
        assert_eq!(
            gate.observe(Policy::default(), "a", 2, true, 5000),
            LearningOutcome::Discarded
        );
    }

    #[test]
    fn recovery_does_not_repeat_combinations() {
        assert_eq!(bounded_attempts(&[1, 1, 2, 3, 2, 4], 3), vec![1, 2, 3]);
        assert!(bounded_attempts(&[1, 2], 0).is_empty());
    }
}
