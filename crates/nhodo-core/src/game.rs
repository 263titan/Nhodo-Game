//! Turn lifecycle and rule adjudication, independent of rendering and input devices.
use crate::rules::{RemainingStonePolicy, RulesProfile};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnPhase {
    AwaitingToss,
    StrikerAirborne,
    Sweeping,
    CatchWindow,
    Resolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnOutcome {
    Success,
    FoulMissedCatch,
    FoulInsufficientSweep,
    FoulWrongRemainingCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameEvent {
    StrikerTossed,
    SweepRecorded,
    CatchWindowOpened,
    TurnSucceeded,
    FoulCommitted(TurnOutcome),
    StageAdvanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameAction {
    TossStriker { airtime_ticks: u32 },
    BeginSweep,
    Sweep { stones: u32 },
    CatchStriker { caught: bool, remaining_stones: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameError {
    InvalidProfile,
    WrongPhase,
    InvalidAirtime,
    SweepExceedsAvailableStones,
    RemainingCountMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnSnapshot {
    pub phase: TurnPhase,
    pub stage: u32,
    pub stones_remaining: u32,
    pub swept_this_turn: u32,
    pub ticks_until_catch_window: u32,
    pub last_outcome: Option<TurnOutcome>,
}

#[derive(Debug, Clone)]
pub struct GameSession {
    profile: RulesProfile,
    snapshot: TurnSnapshot,
    initial_stones: u32,
}

impl GameSession {
    pub fn new(profile: RulesProfile) -> Result<Self, GameError> {
        profile.validate().map_err(|_| GameError::InvalidProfile)?;
        let initial_stones = profile.starting_stones;
        Ok(Self {
            profile,
            snapshot: TurnSnapshot {
                phase: TurnPhase::AwaitingToss,
                stage: 1,
                stones_remaining: initial_stones,
                swept_this_turn: 0,
                ticks_until_catch_window: 0,
                last_outcome: None,
            },
            initial_stones,
        })
    }

    pub fn profile(&self) -> &RulesProfile { &self.profile }
    pub fn snapshot(&self) -> &TurnSnapshot { &self.snapshot }

    /// Applies one validated player action and returns domain events for audio/UI.
    pub fn apply(&mut self, action: GameAction) -> Result<Vec<GameEvent>, GameError> {
        match (self.snapshot.phase, action) {
            (TurnPhase::AwaitingToss, GameAction::TossStriker { airtime_ticks }) => {
                if airtime_ticks == 0 { return Err(GameError::InvalidAirtime); }
                self.snapshot.phase = TurnPhase::StrikerAirborne;
                self.snapshot.ticks_until_catch_window = airtime_ticks;
                Ok(vec![GameEvent::StrikerTossed])
            }
            (TurnPhase::StrikerAirborne, GameAction::BeginSweep) => {
                self.snapshot.phase = TurnPhase::Sweeping;
                Ok(Vec::new())
            }
            (TurnPhase::Sweeping, GameAction::Sweep { stones }) => {
                if stones > self.snapshot.stones_remaining {
                    return Err(GameError::SweepExceedsAvailableStones);
                }
                self.snapshot.stones_remaining -= stones;
                self.snapshot.swept_this_turn += stones;
                self.snapshot.phase = TurnPhase::CatchWindow;
                Ok(vec![GameEvent::SweepRecorded, GameEvent::CatchWindowOpened])
            }
            (TurnPhase::CatchWindow, GameAction::CatchStriker { caught, remaining_stones }) => {
                // The caller supplies the observed count; the engine checks it against its own ledger.
                if remaining_stones != self.snapshot.stones_remaining {
                    return Err(GameError::RemainingCountMismatch);
                }
                let outcome = self.adjudicate(caught);
                self.snapshot.last_outcome = Some(outcome);
                self.snapshot.phase = TurnPhase::Resolved;
                if outcome == TurnOutcome::Success {
                    self.snapshot.stage = self.snapshot.stage.saturating_add(1);
                    self.snapshot.swept_this_turn = 0;
                    self.snapshot.phase = TurnPhase::AwaitingToss;
                    Ok(vec![GameEvent::TurnSucceeded, GameEvent::StageAdvanced])
                } else {
                    Ok(vec![GameEvent::FoulCommitted(outcome)])
                }
            }
            _ => Err(GameError::WrongPhase),
        }
    }

    /// Advances the striker's abstract airborne clock. Physics/rendering may provide
    /// a richer trajectory, but cannot bypass the state machine's catch gate.
    pub fn advance_airborne_tick(&mut self) -> Result<Vec<GameEvent>, GameError> {
        if self.snapshot.phase != TurnPhase::StrikerAirborne { return Err(GameError::WrongPhase); }
        self.snapshot.ticks_until_catch_window = self.snapshot.ticks_until_catch_window.saturating_sub(1);
        if self.snapshot.ticks_until_catch_window == 0 {
            self.snapshot.phase = TurnPhase::CatchWindow;
            Ok(vec![GameEvent::CatchWindowOpened])
        } else { Ok(Vec::new()) }
    }

    fn adjudicate(&self, caught: bool) -> TurnOutcome {
        if self.profile.require_striker_catch && !caught { return TurnOutcome::FoulMissedCatch; }
        let target = self.profile.target_for_stage(self.snapshot.stage).max(self.profile.minimum_sweep);
        if self.snapshot.swept_this_turn < target { return TurnOutcome::FoulInsufficientSweep; }
        let count_valid = match self.profile.remaining_policy {
            RemainingStonePolicy::Exact(expected) => self.snapshot.stones_remaining == expected,
            RemainingStonePolicy::AtLeast(minimum) => self.snapshot.stones_remaining >= minimum,
            RemainingStonePolicy::Unrestricted => true,
        };
        if !count_valid { return TurnOutcome::FoulWrongRemainingCount; }
        TurnOutcome::Success
    }

    /// Restarts after a foul while preserving the current stage and profile.
    pub fn reset_fouled_turn(&mut self) -> Result<(), GameError> {
        if self.snapshot.phase != TurnPhase::Resolved || self.snapshot.last_outcome == Some(TurnOutcome::Success) {
            return Err(GameError::WrongPhase);
        }
        self.snapshot.phase = TurnPhase::AwaitingToss;
        self.snapshot.stones_remaining = self.initial_stones;
        self.snapshot.swept_this_turn = 0;
        self.snapshot.ticks_until_catch_window = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::development_profile;

    fn ready_to_catch(session: &mut GameSession, sweep: u32) {
        session.apply(GameAction::TossStriker { airtime_ticks: 2 }).unwrap();
        session.apply(GameAction::BeginSweep).unwrap();
        session.apply(GameAction::Sweep { stones: sweep }).unwrap();
    }

    #[test]
    fn complete_turn_advances_stage_and_returns_to_toss_phase() {
        let mut game = GameSession::new(development_profile()).unwrap();
        ready_to_catch(&mut game, 1);
        game.apply(GameAction::CatchStriker { caught: true, remaining_stones: 11 }).unwrap();
        assert_eq!(game.snapshot().stage, 2);
        assert_eq!(game.snapshot().phase, TurnPhase::AwaitingToss);
        assert_eq!(game.snapshot().last_outcome, Some(TurnOutcome::Success));
    }

    #[test]
    fn airborne_clock_opens_catch_window() {
        let mut game = GameSession::new(development_profile()).unwrap();
        game.apply(GameAction::TossStriker { airtime_ticks: 1 }).unwrap();
        let events = game.advance_airborne_tick().unwrap();
        assert_eq!(events, vec![GameEvent::CatchWindowOpened]);
        assert_eq!(game.snapshot().phase, TurnPhase::CatchWindow);
    }

    #[test]
    fn insufficient_sweep_is_a_foul() {
        let mut profile = development_profile();
        profile.stage_targets = vec![2];
        let mut game = GameSession::new(profile).unwrap();
        ready_to_catch(&mut game, 1);
        let events = game.apply(GameAction::CatchStriker { caught: true, remaining_stones: 11 }).unwrap();
        assert_eq!(events, vec![GameEvent::FoulCommitted(TurnOutcome::FoulInsufficientSweep)]);
    }

    #[test]
    fn missed_catch_is_a_foul_when_profile_requires_it() {
        let mut game = GameSession::new(development_profile()).unwrap();
        ready_to_catch(&mut game, 1);
        let events = game.apply(GameAction::CatchStriker { caught: false, remaining_stones: 11 }).unwrap();
        assert_eq!(events, vec![GameEvent::FoulCommitted(TurnOutcome::FoulMissedCatch)]);
    }

    #[test]
    fn invalid_action_does_not_mutate_phase() {
        let mut game = GameSession::new(development_profile()).unwrap();
        assert_eq!(game.apply(GameAction::BeginSweep), Err(GameError::WrongPhase));
        assert_eq!(game.snapshot().phase, TurnPhase::AwaitingToss);
    }
}
