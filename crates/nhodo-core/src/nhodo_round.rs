//! Authoritative scoop-out / sweep-in Nhodo round model.
//!
//! Extraction and banking are separate toss-and-catch actions. This module is
//! introduced alongside the legacy session model to support a safe migration.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VanaLocation {
    Pit,
    Held,
    Banked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vana {
    pub id: u32,
    pub location: VanaLocation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoundPhase {
    AwaitingExtractionToss,
    ExtractionAirborne,
    ExtractionCatch,
    AwaitingSweepToss,
    SweepAirborne,
    SweepCatch,
    SessionComplete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FoulReason {
    MissedAmai,
    EmptyExtraction,
    WrongBankCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoundEvent {
    AmaiTossed { sweep_in: bool, airtime_ticks: u32 },
    VanaExtracted { count: u32 },
    VanaReturned { count: u32 },
    VanaBanked { count: u32, stage: u32 },
    AmaiCaught { sweep_in: bool },
    Foul { reason: FoulReason },
    StageCleared { stage: u32 },
    StageStarted { stage: u32, vana_count: u32 },
    SessionCompleted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoundAction {
    TossAmai { airtime_ticks: u32 },
    Extract { vana_ids: Vec<u32> },
    ReturnAndBank { banked_ids: Vec<u32> },
    AdvanceAirborneTick,
    CatchAmai { caught: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundSnapshot {
    pub phase: RoundPhase,
    pub stage: u32,
    pub pit_count: u32,
    pub held_count: u32,
    pub banked_count: u32,
    pub stage_banked_count: u32,
    pub bank_target: u32,
    pub ticks_until_catch: u32,
    pub last_foul: Option<FoulReason>,
    pub completed_stages: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundError {
    InvalidStartingCount,
    InvalidAirtime,
    WrongPhase,
    EmptyExtraction,
    DuplicateVana,
    VanaNotInPit,
    EmptyBankSelection,
    DuplicateBankSelection,
    BankSelectionNotHeld,
    InvalidLedger,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundRecord {
    pub sequence: u64,
    pub action: RoundAction,
    pub events: Vec<RoundEvent>,
}

/// Deterministic single-player Nhodo round with configurable starting count.
#[derive(Debug, Clone)]
pub struct NhodoRound {
    starting_vana: u32,
    stage_limit: Option<u32>,
    vana: Vec<Vana>,
    pending_bank_ids: Vec<u32>,
    snapshot: RoundSnapshot,
    history: Vec<RoundRecord>,
}

impl NhodoRound {
    fn target_for_stage(stage: u32) -> u32 {
        stage.min(10)
    }

    fn vana_count_for_stage(&self, stage: u32) -> u32 {
        let target = Self::target_for_stage(stage);
        let rounded_up = self.starting_vana.div_ceil(target) * target;
        if rounded_up <= 20 {
            rounded_up
        } else {
            (20 / target) * target
        }
    }

    pub fn new(starting_vana: u32, stage_limit: Option<u32>) -> Result<Self, RoundError> {
        if !(10..=20).contains(&starting_vana) {
            return Err(RoundError::InvalidStartingCount);
        }
        let vana = (0..starting_vana)
            .map(|id| Vana {
                id,
                location: VanaLocation::Pit,
            })
            .collect();
        Ok(Self {
            starting_vana,
            stage_limit,
            vana,
            pending_bank_ids: Vec::new(),
            snapshot: RoundSnapshot {
                phase: RoundPhase::AwaitingExtractionToss,
                stage: 1,
                pit_count: starting_vana,
                held_count: 0,
                banked_count: 0,
                bank_target: 1,
                stage_banked_count: 0,
                ticks_until_catch: 0,
                last_foul: None,
                completed_stages: 0,
            },
            history: Vec::new(),
        })
    }

    pub fn standard() -> Self {
        Self::new(12, None).expect("12 vana is valid")
    }
    pub fn snapshot(&self) -> RoundSnapshot {
        self.snapshot
    }
    pub fn vana(&self) -> &[Vana] {
        &self.vana
    }
    pub fn history(&self) -> &[RoundRecord] {
        &self.history
    }

    pub fn apply(&mut self, action: RoundAction) -> Result<Vec<RoundEvent>, RoundError> {
        let events = match (&action, self.snapshot.phase) {
            (RoundAction::TossAmai { airtime_ticks }, RoundPhase::AwaitingExtractionToss) => {
                self.begin_toss(*airtime_ticks, false)?
            }
            (RoundAction::TossAmai { airtime_ticks }, RoundPhase::AwaitingSweepToss) => {
                self.begin_toss(*airtime_ticks, true)?
            }
            (RoundAction::Extract { vana_ids }, RoundPhase::ExtractionAirborne) => {
                self.extract(vana_ids)?
            }
            (RoundAction::ReturnAndBank { banked_ids }, RoundPhase::SweepAirborne) => {
                self.select_bank(banked_ids)?
            }
            (RoundAction::AdvanceAirborneTick, RoundPhase::ExtractionAirborne) => {
                self.advance_tick(false)
            }
            (RoundAction::AdvanceAirborneTick, RoundPhase::SweepAirborne) => {
                self.advance_tick(true)
            }
            (RoundAction::CatchAmai { caught }, RoundPhase::ExtractionCatch) => {
                self.resolve_extraction_catch(*caught)
            }
            (RoundAction::CatchAmai { caught }, RoundPhase::SweepCatch) => {
                self.resolve_sweep_catch(*caught)
            }
            _ => return Err(RoundError::WrongPhase),
        };
        self.history.push(RoundRecord {
            sequence: self.history.len() as u64,
            action,
            events: events.clone(),
        });
        Ok(events)
    }

    fn begin_toss(
        &mut self,
        airtime_ticks: u32,
        sweep_in: bool,
    ) -> Result<Vec<RoundEvent>, RoundError> {
        if airtime_ticks == 0 {
            return Err(RoundError::InvalidAirtime);
        }
        self.snapshot.ticks_until_catch = airtime_ticks;
        self.snapshot.last_foul = None;
        self.snapshot.phase = if sweep_in {
            RoundPhase::SweepAirborne
        } else {
            RoundPhase::ExtractionAirborne
        };
        Ok(vec![RoundEvent::AmaiTossed {
            sweep_in,
            airtime_ticks,
        }])
    }

    fn extract(&mut self, ids: &[u32]) -> Result<Vec<RoundEvent>, RoundError> {
        if ids.is_empty() {
            return Err(RoundError::EmptyExtraction);
        }
        self.validate_unique(ids)?;
        for id in ids {
            let item = self
                .vana
                .iter()
                .find(|v| v.id == *id)
                .ok_or(RoundError::VanaNotInPit)?;
            if item.location != VanaLocation::Pit {
                return Err(RoundError::VanaNotInPit);
            }
        }
        for id in ids {
            self.vana
                .iter_mut()
                .find(|v| v.id == *id)
                .expect("validated vana")
                .location = VanaLocation::Held;
        }
        self.snapshot.pit_count -= ids.len() as u32;
        self.snapshot.held_count += ids.len() as u32;
        Ok(vec![RoundEvent::VanaExtracted {
            count: ids.len() as u32,
        }])
    }

    fn select_bank(&mut self, ids: &[u32]) -> Result<Vec<RoundEvent>, RoundError> {
        if ids.is_empty() {
            return Err(RoundError::EmptyBankSelection);
        }
        self.validate_unique(ids).map_err(|error| {
            if error == RoundError::DuplicateVana {
                RoundError::DuplicateBankSelection
            } else {
                error
            }
        })?;
        for id in ids {
            let item = self
                .vana
                .iter()
                .find(|v| v.id == *id)
                .ok_or(RoundError::BankSelectionNotHeld)?;
            if item.location != VanaLocation::Held {
                return Err(RoundError::BankSelectionNotHeld);
            }
        }
        self.pending_bank_ids = ids.to_vec();
        Ok(Vec::new())
    }

    fn advance_tick(&mut self, sweep_in: bool) -> Vec<RoundEvent> {
        self.snapshot.ticks_until_catch = self.snapshot.ticks_until_catch.saturating_sub(1);
        if self.snapshot.ticks_until_catch == 0 {
            self.snapshot.phase = if sweep_in {
                RoundPhase::SweepCatch
            } else {
                RoundPhase::ExtractionCatch
            };
        }
        Vec::new()
    }

    fn resolve_extraction_catch(&mut self, caught: bool) -> Vec<RoundEvent> {
        if !caught {
            return self.commit_foul(FoulReason::MissedAmai);
        }
        if self.snapshot.held_count == 0 {
            return self.commit_foul(FoulReason::EmptyExtraction);
        }
        self.snapshot.phase = RoundPhase::AwaitingSweepToss;
        self.snapshot.last_foul = None;
        vec![RoundEvent::AmaiCaught { sweep_in: false }]
    }

    fn resolve_sweep_catch(&mut self, caught: bool) -> Vec<RoundEvent> {
        if !caught {
            return self.commit_foul(FoulReason::MissedAmai);
        }
        if self.pending_bank_ids.len() as u32 != self.snapshot.bank_target {
            return self.commit_foul(FoulReason::WrongBankCount);
        }
        for id in &self.pending_bank_ids {
            let Some(item) = self.vana.iter_mut().find(|v| v.id == *id) else {
                return self.commit_foul(FoulReason::WrongBankCount);
            };
            if item.location != VanaLocation::Held {
                return self.commit_foul(FoulReason::WrongBankCount);
            }
            item.location = VanaLocation::Banked;
        }
        let banked = self.pending_bank_ids.len() as u32;
        let returned = self.snapshot.held_count - banked;
        for item in &mut self.vana {
            if item.location == VanaLocation::Held {
                item.location = VanaLocation::Pit;
            }
        }
        self.snapshot.banked_count += banked;
        self.snapshot.stage_banked_count += banked;
        self.snapshot.pit_count += returned;
        self.snapshot.held_count = 0;
        self.pending_bank_ids.clear();
        self.snapshot.last_foul = None;
        let mut events = vec![
            RoundEvent::AmaiCaught { sweep_in: true },
            RoundEvent::VanaReturned { count: returned },
            RoundEvent::VanaBanked {
                count: banked,
                stage: self.snapshot.stage,
            },
        ];
        if self.snapshot.pit_count == 0 {
            let cleared = self.snapshot.stage;
            events.push(RoundEvent::StageCleared { stage: cleared });
            if self.stage_limit.is_some_and(|limit| cleared >= limit) {
                self.snapshot.completed_stages = cleared;
                self.snapshot.phase = RoundPhase::SessionComplete;
                events.push(RoundEvent::SessionCompleted);
            } else {
                self.snapshot.completed_stages = cleared;
                self.snapshot.stage += 1;
                self.snapshot.bank_target = self.snapshot.stage;
                let first_new_id = self.vana.iter().map(|item| item.id).max().unwrap_or(0) + 1;
                self.vana.extend((0..self.starting_vana).map(|offset| Vana {
                    id: first_new_id + offset,
                    location: VanaLocation::Pit,
                }));
                self.snapshot.pit_count = self.starting_vana;
                self.snapshot.phase = RoundPhase::AwaitingExtractionToss;
                events.push(RoundEvent::StageStarted {
                    stage: self.snapshot.stage,
                    vana_count: self.starting_vana,
                });
            }
        } else {
            self.snapshot.phase = RoundPhase::AwaitingExtractionToss;
        }
        events
    }

    fn commit_foul(&mut self, reason: FoulReason) -> Vec<RoundEvent> {
        for item in &mut self.vana {
            if item.location == VanaLocation::Held {
                item.location = VanaLocation::Pit;
            }
        }
        self.snapshot.pit_count = self
            .vana
            .iter()
            .filter(|v| v.location == VanaLocation::Pit)
            .count() as u32;
        self.snapshot.held_count = 0;
        self.snapshot.phase = RoundPhase::AwaitingExtractionToss;
        self.snapshot.ticks_until_catch = 0;
        self.snapshot.last_foul = Some(reason);
        self.pending_bank_ids.clear();
        vec![RoundEvent::Foul { reason }]
    }

    fn validate_unique(&self, ids: &[u32]) -> Result<(), RoundError> {
        for (index, id) in ids.iter().enumerate() {
            if ids[..index].contains(id) {
                return Err(RoundError::DuplicateVana);
            }
        }
        Ok(())
    }

    pub fn verify_ledger(&self) -> Result<(), RoundError> {
        let pit = self
            .vana
            .iter()
            .filter(|v| v.location == VanaLocation::Pit)
            .count() as u32;
        let held = self
            .vana
            .iter()
            .filter(|v| v.location == VanaLocation::Held)
            .count() as u32;
        let banked = self
            .vana
            .iter()
            .filter(|v| v.location == VanaLocation::Banked)
            .count() as u32;
        let mut ids = self.vana.iter().map(|item| item.id).collect::<Vec<_>>();
        ids.sort_unstable();
        if pit != self.snapshot.pit_count
            || held != self.snapshot.held_count
            || banked != self.snapshot.banked_count
            || self.snapshot.stage_banked_count > self.snapshot.banked_count
            || pit + held + banked != self.vana.len() as u32
            || ids.windows(2).any(|pair| pair[0] == pair[1])
        {
            return Err(RoundError::InvalidLedger);
        }
        Ok(())
    }

    #[cfg(test)]
    fn fast_forward(&mut self) {
        while self.snapshot.ticks_until_catch > 0 {
            let sweep = self.snapshot.phase == RoundPhase::SweepAirborne;
            self.advance_tick(sweep);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extract(game: &mut NhodoRound, ids: Vec<u32>) {
        game.apply(RoundAction::TossAmai { airtime_ticks: 2 })
            .unwrap();
        game.apply(RoundAction::Extract { vana_ids: ids }).unwrap();
        game.fast_forward();
        game.apply(RoundAction::CatchAmai { caught: true }).unwrap();
    }
    fn bank(game: &mut NhodoRound, ids: Vec<u32>) -> Vec<RoundEvent> {
        game.apply(RoundAction::TossAmai { airtime_ticks: 2 })
            .unwrap();
        game.apply(RoundAction::ReturnAndBank { banked_ids: ids })
            .unwrap();
        game.fast_forward();
        game.apply(RoundAction::CatchAmai { caught: true }).unwrap()
    }

    #[test]
    fn extraction_is_not_banking() {
        let mut game = NhodoRound::standard();
        extract(&mut game, vec![0, 1, 2]);
        assert_eq!(game.snapshot().phase, RoundPhase::AwaitingSweepToss);
        assert_eq!(
            (
                game.snapshot().pit_count,
                game.snapshot().held_count,
                game.snapshot().banked_count
            ),
            (9, 3, 0)
        );
        assert!(game.verify_ledger().is_ok());
    }

    #[test]
    fn sweep_returns_unbanked_and_banks_exact_target() {
        let mut game = NhodoRound::standard();
        extract(&mut game, vec![0, 1, 2]);
        let events = bank(&mut game, vec![0]);
        assert!(events.contains(&RoundEvent::VanaReturned { count: 2 }));
        assert!(events.contains(&RoundEvent::VanaBanked { count: 1, stage: 1 }));
        assert_eq!(
            (
                game.snapshot().pit_count,
                game.snapshot().held_count,
                game.snapshot().banked_count
            ),
            (11, 0, 1)
        );
    }

    #[test]
    fn wrong_bank_count_is_foul_and_does_not_award_score() {
        let mut game = NhodoRound::standard();
        extract(&mut game, vec![0, 1, 2]);
        game.apply(RoundAction::TossAmai { airtime_ticks: 1 })
            .unwrap();
        game.apply(RoundAction::ReturnAndBank {
            banked_ids: vec![0, 1],
        })
        .unwrap();
        game.fast_forward();
        let events = game.apply(RoundAction::CatchAmai { caught: true }).unwrap();
        assert!(events.contains(&RoundEvent::Foul {
            reason: FoulReason::WrongBankCount
        }));
        assert_eq!(game.snapshot().banked_count, 0);
        assert_eq!(game.snapshot().pit_count, 12);
    }

    #[test]
    fn missed_amai_returns_batch_and_preserves_bank() {
        let mut game = NhodoRound::standard();
        extract(&mut game, vec![0, 1, 2]);
        bank(&mut game, vec![0]);
        extract(&mut game, vec![3, 4]);
        game.apply(RoundAction::TossAmai { airtime_ticks: 1 })
            .unwrap();
        game.apply(RoundAction::ReturnAndBank {
            banked_ids: vec![3],
        })
        .unwrap();
        game.fast_forward();
        game.apply(RoundAction::CatchAmai { caught: false })
            .unwrap();
        assert_eq!(game.snapshot().banked_count, 1);
        assert_eq!(game.snapshot().pit_count, 11);
        assert_eq!(game.snapshot().held_count, 0);
    }

    #[test]
    fn stage_advances_only_when_pit_is_cleared() {
        let mut game = NhodoRound::new(10, Some(1)).unwrap();
        for index in 0..10 {
            let ids = game
                .vana()
                .iter()
                .filter(|v| v.location == VanaLocation::Pit)
                .map(|v| v.id)
                .collect();
            extract(&mut game, ids);
            let bank_id = game
                .vana()
                .iter()
                .find(|v| v.location == VanaLocation::Held)
                .unwrap()
                .id;
            let events = bank(&mut game, vec![bank_id]);
            if index < 9 {
                assert_eq!(game.snapshot().phase, RoundPhase::AwaitingExtractionToss);
            } else {
                assert!(events.contains(&RoundEvent::SessionCompleted));
            }
        }
    }

    #[test]
    fn invalid_extraction_and_duplicate_ids_are_rejected() {
        let mut game = NhodoRound::standard();
        game.apply(RoundAction::TossAmai { airtime_ticks: 2 })
            .unwrap();
        assert_eq!(
            game.apply(RoundAction::Extract { vana_ids: vec![] }),
            Err(RoundError::EmptyExtraction)
        );
        assert_eq!(
            game.apply(RoundAction::Extract {
                vana_ids: vec![0, 0]
            }),
            Err(RoundError::DuplicateVana)
        );
        assert_eq!(game.snapshot().pit_count, 12);
    }

    #[test]
    fn clearing_a_stage_starts_the_next_target_and_preserves_bank() {
        let mut game = NhodoRound::new(10, Some(2)).unwrap();
        for _ in 0..10 {
            let ids = game
                .vana()
                .iter()
                .filter(|item| item.location == VanaLocation::Pit)
                .map(|item| item.id)
                .collect();
            extract(&mut game, ids);
            let bank_id = game
                .vana()
                .iter()
                .find(|item| item.location == VanaLocation::Held)
                .unwrap()
                .id;
            bank(&mut game, vec![bank_id]);
        }
        assert_eq!(game.snapshot().stage, 2);
        assert_eq!(game.snapshot().bank_target, 2);
        assert_eq!(game.snapshot().pit_count, 10);
        assert_eq!(game.snapshot().banked_count, 10);
        assert_eq!(game.vana().len(), 20);
        assert!(game.verify_ledger().is_ok());
    }

    #[test]
    fn stage_target_increases_after_pit_is_cleared() {
        let mut game = NhodoRound::new(10, Some(2)).unwrap();
        let ids = game.vana().iter().map(|v| v.id).collect();
        extract(&mut game, ids);
        let selected = game
            .vana()
            .iter()
            .filter(|v| v.location == VanaLocation::Held)
            .take(1)
            .map(|v| v.id)
            .collect();
        bank(&mut game, selected);
        assert_eq!(game.snapshot().stage, 1);
        assert_eq!(game.snapshot().bank_target, 1);
    }
}
