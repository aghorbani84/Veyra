//! Checked-first bookkeeping, without spawning probes or making network calls.

use crate::{Policy, Round};
use std::collections::HashSet;

const MAX_BATCH: usize = 256;

/// An identifier scoped to one caller-owned batch; it must not contain secrets.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct CandidateId(pub u64);

/// `Verified` is an assertion by the caller, not verification by this module.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProbeResult {
    Verified,
    /// Data arrived but the requested country was not verified.
    CountryUnverified,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BatchUpdate {
    /// Promote immediately; the owner must cancel and await the listed probes.
    Promote {
        candidate: CandidateId,
        cancel: Vec<CandidateId>,
    },
    Recorded,
    /// A late result after a winner/cancellation, or a duplicate result.
    Ignored,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BatchError {
    Empty,
    InvalidWidth,
    TooManyCandidates,
    DuplicateCandidate,
    UnknownCandidate,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CandidateState {
    Pending,
    Proven,
    Failed,
    Cancelled,
}

/// Caller-owned serial state for one batch. It does not run/cancel tasks.
pub struct CheckedBatch {
    entries: Vec<(CandidateId, CandidateState)>,
    winner: Option<CandidateId>,
}

impl CheckedBatch {
    pub fn new(policy: Policy, candidates: &[CandidateId]) -> Result<Self, BatchError> {
        if policy.batch_width == 0 || policy.batch_width > MAX_BATCH {
            return Err(BatchError::InvalidWidth);
        }
        if candidates.is_empty() {
            return Err(BatchError::Empty);
        }
        if candidates.len() > policy.batch_width {
            return Err(BatchError::TooManyCandidates);
        }
        let mut unique = HashSet::with_capacity(candidates.len());
        if !candidates.iter().all(|candidate| unique.insert(*candidate)) {
            return Err(BatchError::DuplicateCandidate);
        }
        Ok(Self {
            entries: candidates
                .iter()
                .copied()
                .map(|id| (id, CandidateState::Pending))
                .collect(),
            winner: None,
        })
    }

    /// The first verified result promotes immediately and logically cancels the
    /// rest. The owner must actually cancel and join those workers separately.
    pub fn record(
        &mut self,
        id: CandidateId,
        result: ProbeResult,
    ) -> Result<BatchUpdate, BatchError> {
        let Some(index) = self
            .entries
            .iter()
            .position(|(candidate, _)| *candidate == id)
        else {
            return Err(BatchError::UnknownCandidate);
        };
        if self.entries[index].1 != CandidateState::Pending {
            return Ok(BatchUpdate::Ignored);
        }
        match result {
            ProbeResult::Verified => {
                self.entries[index].1 = CandidateState::Proven;
                self.winner = Some(id);
                let mut cancel = Vec::new();
                for (candidate, state) in &mut self.entries {
                    if *state == CandidateState::Pending {
                        *state = CandidateState::Cancelled;
                        cancel.push(*candidate);
                    }
                }
                Ok(BatchUpdate::Promote {
                    candidate: id,
                    cancel,
                })
            }
            ProbeResult::CountryUnverified => {
                self.entries[index].1 = CandidateState::Proven;
                Ok(BatchUpdate::Recorded)
            }
            ProbeResult::Failed => {
                self.entries[index].1 = CandidateState::Failed;
                Ok(BatchUpdate::Recorded)
            }
            ProbeResult::Cancelled => {
                self.entries[index].1 = CandidateState::Cancelled;
                Ok(BatchUpdate::Recorded)
            }
        }
    }

    /// Stop a batch without attributing pending candidates as failures.
    pub fn cancel_pending(&mut self) -> Vec<CandidateId> {
        let mut cancelled = Vec::new();
        for (id, state) in &mut self.entries {
            if *state == CandidateState::Pending {
                *state = CandidateState::Cancelled;
                cancelled.push(*id);
            }
        }
        cancelled
    }

    pub fn winner(&self) -> Option<CandidateId> {
        self.winner
    }

    /// A partial batch is never eligible for failure classification.
    pub fn round(&self) -> Option<Round> {
        let mut round = Round {
            distinct_tested: 0,
            distinct_failed: 0,
            proved: 0,
            cancelled: false,
        };
        for (_, state) in &self.entries {
            match state {
                CandidateState::Pending => return None,
                CandidateState::Proven => {
                    round.distinct_tested += 1;
                    round.proved += 1;
                }
                CandidateState::Failed => {
                    round.distinct_tested += 1;
                    round.distinct_failed += 1;
                }
                CandidateState::Cancelled => round.cancelled = true,
            }
        }
        Some(round)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::may_record_failures;

    fn batch() -> CheckedBatch {
        CheckedBatch::new(
            Policy::default(),
            &[CandidateId(1), CandidateId(2), CandidateId(3)],
        )
        .unwrap()
    }

    #[test]
    fn first_verified_promotes_immediately_and_ignores_late_results() {
        let mut batch = batch();
        assert_eq!(
            batch.record(CandidateId(2), ProbeResult::Verified),
            Ok(BatchUpdate::Promote {
                candidate: CandidateId(2),
                cancel: vec![CandidateId(1), CandidateId(3)]
            })
        );
        assert_eq!(batch.winner(), Some(CandidateId(2)));
        assert_eq!(
            batch.record(CandidateId(1), ProbeResult::Failed),
            Ok(BatchUpdate::Ignored)
        );
        let round = batch.round().unwrap();
        assert_eq!(
            (round.distinct_tested, round.distinct_failed, round.proved),
            (1, 0, 1)
        );
        assert!(round.cancelled);
    }

    #[test]
    fn country_unknown_proves_traffic_but_never_promotes() {
        let mut batch = batch();
        batch
            .record(CandidateId(1), ProbeResult::CountryUnverified)
            .unwrap();
        batch.record(CandidateId(2), ProbeResult::Failed).unwrap();
        assert_eq!(batch.winner(), None);
        assert!(batch.round().is_none());
        batch.record(CandidateId(3), ProbeResult::Failed).unwrap();
        let round = batch.round().unwrap();
        assert_eq!(
            (round.distinct_tested, round.distinct_failed, round.proved),
            (3, 2, 1)
        );
        assert!(may_record_failures(Policy::default(), round));
    }

    #[test]
    fn cancelled_and_duplicate_results_never_become_failures() {
        let mut batch = batch();
        assert_eq!(
            batch.cancel_pending(),
            vec![CandidateId(1), CandidateId(2), CandidateId(3)]
        );
        assert!(batch.cancel_pending().is_empty());
        assert_eq!(
            batch.record(CandidateId(1), ProbeResult::Failed),
            Ok(BatchUpdate::Ignored)
        );
        assert!(!may_record_failures(
            Policy::default(),
            batch.round().unwrap()
        ));
        assert_eq!(
            batch.record(CandidateId(9), ProbeResult::Failed),
            Err(BatchError::UnknownCandidate)
        );
    }

    #[test]
    fn all_failed_cluster_is_not_recorded_as_individual_failure() {
        let ids = [
            CandidateId(1),
            CandidateId(2),
            CandidateId(3),
            CandidateId(4),
            CandidateId(5),
        ];
        let mut batch = CheckedBatch::new(Policy::default(), &ids).unwrap();
        for id in ids {
            batch.record(id, ProbeResult::Failed).unwrap();
        }
        assert!(!may_record_failures(
            Policy::default(),
            batch.round().unwrap()
        ));
    }

    #[test]
    fn invalid_batches_fail_before_allocation_of_worker_state() {
        let policy = Policy::default();
        assert!(matches!(
            CheckedBatch::new(policy, &[]),
            Err(BatchError::Empty)
        ));
        assert!(matches!(
            CheckedBatch::new(policy, &[CandidateId(1), CandidateId(1)]),
            Err(BatchError::DuplicateCandidate)
        ));
        assert!(matches!(
            CheckedBatch::new(policy, &[CandidateId(1); 16]),
            Err(BatchError::TooManyCandidates)
        ));
        let invalid = Policy {
            batch_width: 0,
            ..policy
        };
        assert!(matches!(
            CheckedBatch::new(invalid, &[CandidateId(1)]),
            Err(BatchError::InvalidWidth)
        ));
    }
}
