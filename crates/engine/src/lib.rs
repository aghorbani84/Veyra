//! Synchronous state model, not a network engine or evidence verifier.
//!
//! One owner must serialize calls. Integrators must obtain evidence from actual
//! chain-bound probes and live process supervision, never from the UI. Until
//! those implementations exist, this crate must not be used to claim protection.

#[cfg(target_os = "linux")]
pub mod aether;
pub mod monitor;
pub mod process;
pub mod profile;
pub mod supervisor;
pub mod xray_config;
#[cfg(target_os = "linux")]
pub mod xray_validate;

use veyra_domain::{Generation, State};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event {
    Prepared,
    /// Received application data through the entry, not just a handshake.
    EntryTraffic,
    CandidatesAvailable,
    /// An attempt-local, strictly increasing candidate token.
    CandidateSelected(u64),
    /// A real exit probe through the entry returned data.
    ExitTraffic(u64),
    CountryVerified(u64),
    RouteVerified(u64),
    CoreDied,
    BeginRecovery,
    RecoveryExhausted,
    CleanupComplete,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Applied,
    Ignored,
    InvalidTransition,
}

/// A single authoritative state owner; generation tokens invalidate late work.
#[derive(Debug, Default)]
pub struct Controller {
    state: State,
    generation: u64,
    candidate: Option<u64>,
    exit: bool,
    country: bool,
    route: bool,
}

impl Controller {
    pub fn state(&self) -> State {
        self.state
    }

    pub fn generation(&self) -> Generation {
        Generation(self.generation)
    }

    /// Repeated requests while active are idempotent.
    pub fn connect(&mut self) -> Outcome {
        if self.state != State::Disconnected {
            return Outcome::Ignored;
        }
        let Some(next) = self.generation.checked_add(1) else {
            self.state = State::Failed;
            return Outcome::InvalidTransition;
        };
        self.generation = next;
        self.candidate = None;
        self.reset_gates();
        self.state = State::Preparing;
        Outcome::Applied
    }

    /// Intent changes immediately. The caller owns cancellation and cleanup.
    pub fn disconnect(&mut self) -> Outcome {
        if matches!(self.state, State::Disconnected | State::Stopping) {
            return Outcome::Ignored;
        }
        // Stopping invalidates all events other than CleanupComplete; connect
        // cannot start again until cleanup completes and a new generation exists.
        self.reset_gates();
        self.state = State::Stopping;
        Outcome::Applied
    }

    pub fn apply(&mut self, generation: Generation, event: Event) -> Outcome {
        if generation != self.generation() {
            return Outcome::Ignored;
        }
        if self.state == State::Stopping {
            return if event == Event::CleanupComplete {
                self.state = State::Disconnected;
                Outcome::Applied
            } else {
                Outcome::Ignored
            };
        }
        match (self.state, event) {
            (State::Preparing, Event::Prepared) => self.state = State::EstablishingEntry,
            (State::EstablishingEntry, Event::EntryTraffic) => {
                self.state = State::FetchingCandidates;
            }
            (State::FetchingCandidates, Event::CandidatesAvailable) => {
                self.state = State::TestingExits;
            }
            (State::TestingExits, Event::CandidateSelected(token)) => {
                if self.candidate.is_some_and(|previous| token <= previous) {
                    return Outcome::Ignored;
                }
                self.reset_gates();
                self.candidate = Some(token);
            }
            (State::TestingExits, Event::ExitTraffic(token)) if self.candidate == Some(token) => {
                self.exit = true
            }
            (State::TestingExits, Event::CountryVerified(token))
                if self.candidate == Some(token) =>
            {
                self.country = true
            }
            (State::TestingExits, Event::RouteVerified(token)) if self.candidate == Some(token) => {
                self.route = true
            }
            (
                State::TestingExits,
                Event::ExitTraffic(_) | Event::CountryVerified(_) | Event::RouteVerified(_),
            ) => return Outcome::Ignored,
            (State::Connected, Event::CoreDied) => {
                self.reset_gates();
                self.state = State::Degraded;
            }
            (
                State::Preparing
                | State::EstablishingEntry
                | State::FetchingCandidates
                | State::TestingExits
                | State::Recovering,
                Event::CoreDied,
            ) => {
                self.reset_gates();
                self.state = State::Failed;
            }
            (State::Degraded, Event::BeginRecovery) => {
                let Some(next) = self.generation.checked_add(1) else {
                    self.state = State::Failed;
                    return Outcome::InvalidTransition;
                };
                self.generation = next;
                self.candidate = None;
                self.state = State::Recovering;
            }
            (State::Recovering, Event::Prepared) => self.state = State::EstablishingEntry,
            (State::Degraded | State::Recovering, Event::RecoveryExhausted) => {
                self.reset_gates();
                self.state = State::Failed;
            }
            _ => return Outcome::InvalidTransition,
        }
        if self.state == State::TestingExits && self.exit && self.country && self.route {
            self.state = State::Connected;
        }
        Outcome::Applied
    }

    fn reset_gates(&mut self) {
        self.exit = false;
        self.country = false;
        self.route = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn testing() -> Controller {
        let mut c = Controller::default();
        assert_eq!(c.connect(), Outcome::Applied);
        let g = c.generation();
        for event in [
            Event::Prepared,
            Event::EntryTraffic,
            Event::CandidatesAvailable,
        ] {
            assert_eq!(c.apply(g, event), Outcome::Applied);
        }
        assert_eq!(c.apply(g, Event::CandidateSelected(1)), Outcome::Applied);
        c
    }

    #[test]
    fn no_connection_without_all_gates() {
        for missing in [
            Event::ExitTraffic(1),
            Event::CountryVerified(1),
            Event::RouteVerified(1),
        ] {
            let mut c = testing();
            let g = c.generation();
            for event in [
                Event::ExitTraffic(1),
                Event::CountryVerified(1),
                Event::RouteVerified(1),
            ] {
                if event != missing {
                    c.apply(g, event);
                }
            }
            assert_eq!(c.state(), State::TestingExits);
            c.apply(g, missing);
            assert_eq!(c.state(), State::Connected);
        }
    }

    #[test]
    fn gates_cannot_be_combined_across_candidates_or_replayed() {
        let mut c = testing();
        let g = c.generation();
        c.apply(g, Event::ExitTraffic(1));
        c.apply(g, Event::CandidateSelected(2));
        assert_eq!(c.apply(g, Event::CountryVerified(1)), Outcome::Ignored);
        assert_eq!(c.apply(g, Event::CandidateSelected(1)), Outcome::Ignored);
        c.apply(g, Event::CountryVerified(2));
        c.apply(g, Event::RouteVerified(2));
        assert_eq!(c.state(), State::TestingExits);
        c.apply(g, Event::ExitTraffic(2));
        assert_eq!(c.state(), State::Connected);
    }

    #[test]
    fn handshake_cannot_skip_entry_traffic() {
        let mut c = Controller::default();
        c.connect();
        let g = c.generation();
        c.apply(g, Event::Prepared);
        assert_eq!(
            c.apply(g, Event::CandidatesAvailable),
            Outcome::InvalidTransition
        );
        assert_eq!(c.state(), State::EstablishingEntry);
    }

    #[test]
    fn disconnect_invalidates_work_and_is_idempotent() {
        let mut c = testing();
        let old = c.generation();
        assert_eq!(c.connect(), Outcome::Ignored);
        assert_eq!(c.disconnect(), Outcome::Applied);
        assert_eq!(c.disconnect(), Outcome::Ignored);
        assert_eq!(c.apply(old, Event::ExitTraffic(1)), Outcome::Ignored);
        assert_eq!(c.apply(old, Event::CleanupComplete), Outcome::Applied);
        c.connect();
        assert_eq!(c.apply(old, Event::Prepared), Outcome::Ignored);
        assert_eq!(c.state(), State::Preparing);
    }

    #[test]
    fn core_death_removes_connected_and_recovery_requires_new_proofs() {
        let mut c = testing();
        let g = c.generation();
        for event in [
            Event::ExitTraffic(1),
            Event::CountryVerified(1),
            Event::RouteVerified(1),
        ] {
            c.apply(g, event);
        }
        assert_eq!(c.state(), State::Connected);
        c.apply(g, Event::CoreDied);
        assert_eq!(c.state(), State::Degraded);
        c.apply(g, Event::BeginRecovery);
        assert_eq!(c.apply(g, Event::Prepared), Outcome::Ignored);
        let g = c.generation();
        c.apply(g, Event::Prepared);
        c.apply(g, Event::EntryTraffic);
        c.apply(g, Event::CandidatesAvailable);
        c.apply(g, Event::CandidateSelected(1));
        c.apply(g, Event::ExitTraffic(1));
        assert_eq!(c.state(), State::TestingExits);
    }
}
