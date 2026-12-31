//! Authoritative turn/session domain. No renderer or transport types belong here.
use crate::rules::{RemainingStonePolicy, RulesProfile};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PlayerId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub display_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PebbleGroup {
    PlayArea,
    Swept,
    Banked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pebble {
    pub id: u32,
    pub group: PebbleGroup,
    pub banked_by: Option<PlayerId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TurnPhase {
    AwaitingToss,
    StrikerAirborne,
    Sweeping,
    CatchWindow,
    Resolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionStatus {
    InProgress,
    Completed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TurnOutcome {
    Success,
    FoulMissedCatch,
    FoulInsufficientSweep,
    FoulWrongRemainingCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameEvent {
    StrikerTossed,
    SweepRecorded {
        count: u32,
    },
    CatchWindowOpened,
    TurnSucceeded {
        player: PlayerId,
        stage: u32,
    },
    FoulCommitted {
        player: PlayerId,
        outcome: TurnOutcome,
    },
    StageAdvanced {
        stage: u32,
    },
    PlayerChanged {
        player: PlayerId,
    },
    SessionCompleted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameAction {
    TossStriker {
        actor: PlayerId,
        airtime_ticks: u32,
    },
    BeginSweep {
        actor: PlayerId,
    },
    Sweep {
        actor: PlayerId,
        pebble_ids: Vec<u32>,
    },
    AdvanceAirborneTick {
        actor: PlayerId,
    },
    CatchStriker {
        actor: PlayerId,
        caught: bool,
    },
}

impl GameAction {
    pub fn actor(&self) -> PlayerId {
        match self {
            Self::TossStriker { actor, .. }
            | Self::BeginSweep { actor }
            | Self::Sweep { actor, .. }
            | Self::AdvanceAirborneTick { actor }
            | Self::CatchStriker { actor, .. } => *actor,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameError {
    InvalidProfile,
    InvalidPlayers,
    DuplicatePlayer,
    UnknownPlayer,
    WrongPlayer,
    WrongPhase,
    InvalidAirtime,
    EmptySweep,
    DuplicatePebble,
    PebbleNotInPlayArea,
    InvalidPebbleLedger,
    ReplaySequenceMismatch,
    SequenceMismatch,
    StageMismatch,
    ActorMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnSnapshot {
    pub phase: TurnPhase,
    pub stage: u32,
    pub active_player: PlayerId,
    pub swept_this_turn: u32,
    pub ticks_until_catch_window: u32,
    pub last_outcome: Option<TurnOutcome>,
    pub session_status: SessionStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionRecord {
    pub sequence: u64,
    pub action: GameAction,
    pub events: Vec<GameEvent>,
}

#[derive(Debug, Clone)]
pub struct GameSession {
    profile: RulesProfile,
    players: Vec<Player>,
    player_index: usize,
    pebbles: Vec<Pebble>,
    snapshot: TurnSnapshot,
    history: Vec<ActionRecord>,
}

impl GameSession {
    pub fn new(profile: RulesProfile, players: Vec<Player>) -> Result<Self, GameError> {
        profile.validate().map_err(|_| GameError::InvalidProfile)?;
        if players.is_empty() || players.iter().any(|p| p.display_name.trim().is_empty()) {
            return Err(GameError::InvalidPlayers);
        }
        for i in 0..players.len() {
            if players[..i].iter().any(|p| p.id == players[i].id) {
                return Err(GameError::DuplicatePlayer);
            }
        }
        let active_player = players[0].id;
        let pebbles = (0..profile.starting_stones)
            .map(|id| Pebble {
                id,
                group: PebbleGroup::PlayArea,
                banked_by: None,
            })
            .collect();
        Ok(Self {
            profile,
            players,
            player_index: 0,
            pebbles,
            snapshot: TurnSnapshot {
                phase: TurnPhase::AwaitingToss,
                stage: 1,
                active_player,
                swept_this_turn: 0,
                ticks_until_catch_window: 0,
                last_outcome: None,
                session_status: SessionStatus::InProgress,
            },
            history: Vec::new(),
        })
    }

    pub fn profile(&self) -> &RulesProfile {
        &self.profile
    }
    pub fn players(&self) -> &[Player] {
        &self.players
    }
    pub fn snapshot(&self) -> &TurnSnapshot {
        &self.snapshot
    }
    pub fn pebbles(&self) -> &[Pebble] {
        &self.pebbles
    }
    pub fn history(&self) -> &[ActionRecord] {
        &self.history
    }
    pub fn pebble_count(&self, group: PebbleGroup) -> usize {
        self.pebbles.iter().filter(|p| p.group == group).count()
    }
    pub fn banked_count_for(&self, player: PlayerId) -> usize {
        self.pebbles
            .iter()
            .filter(|p| p.group == PebbleGroup::Banked && p.banked_by == Some(player))
            .count()
    }

    pub fn apply_authoritative(
        &mut self,
        expected_sequence: u64,
        expected_stage: u32,
        actor: PlayerId,
        action: GameAction,
    ) -> Result<Vec<GameEvent>, GameError> {
        if expected_sequence != self.history.len() as u64 {
            return Err(GameError::SequenceMismatch);
        }
        if expected_stage != self.snapshot.stage {
            return Err(GameError::StageMismatch);
        }
        if action.actor() != actor {
            return Err(GameError::ActorMismatch);
        }
        self.apply(action)
    }

    pub fn apply(&mut self, action: GameAction) -> Result<Vec<GameEvent>, GameError> {
        if self.snapshot.session_status == SessionStatus::Completed {
            return Err(GameError::WrongPhase);
        }
        let actor = action.actor();
        if !self.players.iter().any(|p| p.id == actor) {
            return Err(GameError::UnknownPlayer);
        }
        if actor != self.snapshot.active_player {
            return Err(GameError::WrongPlayer);
        }
        let events = match (&action, self.snapshot.phase) {
            (GameAction::TossStriker { airtime_ticks, .. }, TurnPhase::AwaitingToss) => {
                if *airtime_ticks == 0 {
                    return Err(GameError::InvalidAirtime);
                }
                self.snapshot.phase = TurnPhase::StrikerAirborne;
                self.snapshot.ticks_until_catch_window = *airtime_ticks;
                vec![GameEvent::StrikerTossed]
            }
            (GameAction::BeginSweep { .. }, TurnPhase::StrikerAirborne) => {
                self.snapshot.phase = TurnPhase::Sweeping;
                Vec::new()
            }
            (
                GameAction::AdvanceAirborneTick { .. },
                TurnPhase::StrikerAirborne | TurnPhase::Sweeping,
            ) => {
                self.snapshot.ticks_until_catch_window =
                    self.snapshot.ticks_until_catch_window.saturating_sub(1);
                if self.snapshot.ticks_until_catch_window == 0 {
                    self.snapshot.phase = TurnPhase::CatchWindow;
                    vec![GameEvent::CatchWindowOpened]
                } else {
                    Vec::new()
                }
            }
            (GameAction::Sweep { pebble_ids, .. }, TurnPhase::Sweeping) => {
                if pebble_ids.is_empty() {
                    return Err(GameError::EmptySweep);
                }
                for (i, id) in pebble_ids.iter().enumerate() {
                    if pebble_ids[..i].contains(id) {
                        return Err(GameError::DuplicatePebble);
                    }
                    if !self
                        .pebbles
                        .iter()
                        .any(|p| p.id == *id && p.group == PebbleGroup::PlayArea)
                    {
                        return Err(GameError::PebbleNotInPlayArea);
                    }
                }
                for id in pebble_ids {
                    self.pebbles
                        .iter_mut()
                        .find(|p| p.id == *id)
                        .expect("validated pebble")
                        .group = PebbleGroup::Swept;
                }
                self.snapshot.swept_this_turn = self
                    .snapshot
                    .swept_this_turn
                    .saturating_add(pebble_ids.len() as u32);
                vec![GameEvent::SweepRecorded {
                    count: pebble_ids.len() as u32,
                }]
            }
            (GameAction::CatchStriker { caught, .. }, TurnPhase::CatchWindow) => {
                self.resolve_turn(*caught)
            }
            _ => return Err(GameError::WrongPhase),
        };
        self.history.push(ActionRecord {
            sequence: self.history.len() as u64,
            action,
            events: events.clone(),
        });
        Ok(events)
    }

    fn resolve_turn(&mut self, caught: bool) -> Vec<GameEvent> {
        let outcome = self.adjudicate(caught);
        self.snapshot.last_outcome = Some(outcome);
        self.snapshot.phase = TurnPhase::Resolved;
        if outcome != TurnOutcome::Success {
            // A failed attempt returns swept stones to the play area; no score is awarded.
            for pebble in &mut self.pebbles {
                if pebble.group == PebbleGroup::Swept {
                    pebble.group = PebbleGroup::PlayArea;
                    pebble.banked_by = None;
                }
            }
            self.snapshot.swept_this_turn = 0;
            let mut events = vec![GameEvent::FoulCommitted {
                player: self.snapshot.active_player,
                outcome,
            }];
            self.advance_player(&mut events);
            return events;
        }
        for pebble in &mut self.pebbles {
            if pebble.group == PebbleGroup::Swept {
                pebble.group = PebbleGroup::Banked;
                pebble.banked_by = Some(self.snapshot.active_player);
            }
        }
        let player = self.snapshot.active_player;
        let completed_stage = self.snapshot.stage;
        let mut events = vec![GameEvent::TurnSucceeded {
            player,
            stage: completed_stage,
        }];
        if self
            .profile
            .max_stages
            .is_some_and(|limit| completed_stage >= limit)
            || self.pebble_count(PebbleGroup::PlayArea) == 0
        {
            self.snapshot.session_status = SessionStatus::Completed;
            events.push(GameEvent::SessionCompleted);
            return events;
        }
        self.snapshot.stage = self.snapshot.stage.saturating_add(1);
        self.snapshot.swept_this_turn = 0;
        self.snapshot.phase = TurnPhase::AwaitingToss;
        events.push(GameEvent::StageAdvanced {
            stage: self.snapshot.stage,
        });
        self.advance_player(&mut events);
        events
    }

    fn advance_player(&mut self, events: &mut Vec<GameEvent>) {
        self.player_index = (self.player_index + 1) % self.players.len();
        self.snapshot.active_player = self.players[self.player_index].id;
        self.snapshot.phase = TurnPhase::AwaitingToss;
        self.snapshot.ticks_until_catch_window = 0;
        events.push(GameEvent::PlayerChanged {
            player: self.snapshot.active_player,
        });
    }

    fn adjudicate(&self, caught: bool) -> TurnOutcome {
        if self.profile.require_striker_catch && !caught {
            return TurnOutcome::FoulMissedCatch;
        }
        let target = self
            .profile
            .target_for_stage(self.snapshot.stage)
            .max(self.profile.minimum_sweep);
        if self.snapshot.swept_this_turn < target {
            return TurnOutcome::FoulInsufficientSweep;
        }
        let remaining = self.pebble_count(PebbleGroup::PlayArea);
        let count_valid = match self.profile.remaining_policy {
            RemainingStonePolicy::Exact(expected) => remaining as u32 == expected,
            RemainingStonePolicy::AtLeast(minimum) => remaining as u32 >= minimum,
            RemainingStonePolicy::Unrestricted => true,
        };
        if !count_valid {
            return TurnOutcome::FoulWrongRemainingCount;
        }
        TurnOutcome::Success
    }

    pub fn replay(
        profile: RulesProfile,
        players: Vec<Player>,
        actions: &[GameAction],
    ) -> Result<Self, GameError> {
        let mut session = Self::new(profile, players)?;
        for action in actions {
            session.apply(action.clone())?;
        }
        Ok(session)
    }

    pub fn verify_history(&self) -> Result<(), GameError> {
        let actions: Vec<_> = self
            .history
            .iter()
            .enumerate()
            .map(|(i, r)| {
                if r.sequence != i as u64 {
                    return Err(GameError::ReplaySequenceMismatch);
                }
                Ok(r.action.clone())
            })
            .collect::<Result<_, _>>()?;
        let replayed = Self::replay(self.profile.clone(), self.players.clone(), &actions)?;
        if replayed.snapshot != self.snapshot
            || replayed.pebbles != self.pebbles
            || replayed.history != self.history
        {
            return Err(GameError::ReplaySequenceMismatch);
        }
        if self
            .pebbles
            .iter()
            .any(|p| (p.group == PebbleGroup::Banked) != p.banked_by.is_some())
        {
            return Err(GameError::InvalidPebbleLedger);
        }
        if self.pebbles.iter().any(|pebble| {
            pebble
                .banked_by
                .is_some_and(|owner| !self.players.iter().any(|player| player.id == owner))
        }) {
            return Err(GameError::InvalidPebbleLedger);
        }
        let mut ids = self.pebbles.iter().map(|p| p.id).collect::<Vec<_>>();
        ids.sort_unstable();
        if ids.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(GameError::InvalidPebbleLedger);
        }
        if self.pebble_count(PebbleGroup::PlayArea)
            + self.pebble_count(PebbleGroup::Swept)
            + self.pebble_count(PebbleGroup::Banked)
            != self.pebbles.len()
        {
            return Err(GameError::InvalidPebbleLedger);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::development_profile;
    fn players() -> Vec<Player> {
        vec![
            Player {
                id: PlayerId(7),
                display_name: "Player 1".into(),
            },
            Player {
                id: PlayerId(9),
                display_name: "Player 2".into(),
            },
        ]
    }
    fn begin(game: &mut GameSession, actor: PlayerId, ids: Vec<u32>) {
        game.apply(GameAction::TossStriker {
            actor,
            airtime_ticks: 2,
        })
        .unwrap();
        game.apply(GameAction::BeginSweep { actor }).unwrap();
        game.apply(GameAction::Sweep {
            actor,
            pebble_ids: ids,
        })
        .unwrap();
        for _ in 0..2 {
            game.apply(GameAction::AdvanceAirborneTick { actor })
                .unwrap();
        }
    }
    #[test]
    fn successful_turn_banks_pebbles_advances_stage_and_rotates_owner() {
        let mut g = GameSession::new(development_profile(), players()).unwrap();
        begin(&mut g, PlayerId(7), vec![0]);
        g.apply(GameAction::CatchStriker {
            actor: PlayerId(7),
            caught: true,
        })
        .unwrap();
        assert_eq!(g.snapshot().stage, 2);
        assert_eq!(g.snapshot().active_player, PlayerId(9));
        assert_eq!(g.pebble_count(PebbleGroup::Banked), 1);
        assert_eq!(g.banked_count_for(PlayerId(7)), 1);
        assert_eq!(g.snapshot().phase, TurnPhase::AwaitingToss);
    }
    #[test]
    fn wrong_player_cannot_mutate_session() {
        let mut g = GameSession::new(development_profile(), players()).unwrap();
        assert_eq!(
            g.apply(GameAction::TossStriker {
                actor: PlayerId(9),
                airtime_ticks: 1
            }),
            Err(GameError::WrongPlayer)
        );
        assert_eq!(g.snapshot().phase, TurnPhase::AwaitingToss);
    }
    #[test]
    fn duplicate_or_already_swept_pebbles_are_rejected() {
        let mut g = GameSession::new(development_profile(), players()).unwrap();
        g.apply(GameAction::TossStriker {
            actor: PlayerId(7),
            airtime_ticks: 1,
        })
        .unwrap();
        g.apply(GameAction::BeginSweep { actor: PlayerId(7) })
            .unwrap();
        assert_eq!(
            g.apply(GameAction::Sweep {
                actor: PlayerId(7),
                pebble_ids: vec![0, 0]
            }),
            Err(GameError::DuplicatePebble)
        );
    }
    #[test]
    fn replay_reconstructs_authoritative_state() {
        let mut g = GameSession::new(development_profile(), players()).unwrap();
        begin(&mut g, PlayerId(7), vec![0]);
        g.apply(GameAction::CatchStriker {
            actor: PlayerId(7),
            caught: true,
        })
        .unwrap();
        assert!(g.verify_history().is_ok());
        let actions: Vec<_> = g.history().iter().map(|r| r.action.clone()).collect();
        let replay = GameSession::replay(development_profile(), players(), &actions).unwrap();
        assert_eq!(replay.snapshot(), g.snapshot());
        assert_eq!(replay.pebbles(), g.pebbles());
    }
    #[test]
    fn session_completes_at_configured_stage_limit() {
        let mut profile = development_profile();
        profile.max_stages = Some(1);
        let mut g = GameSession::new(profile, players()).unwrap();
        begin(&mut g, PlayerId(7), vec![0]);
        let events = g
            .apply(GameAction::CatchStriker {
                actor: PlayerId(7),
                caught: true,
            })
            .unwrap();
        assert!(events.contains(&GameEvent::SessionCompleted));
        assert_eq!(g.snapshot().session_status, SessionStatus::Completed);
    }
    #[test]
    fn authoritative_commands_reject_stale_or_spoofed_inputs() {
        let mut game = GameSession::new(development_profile(), players()).unwrap();
        let action = GameAction::TossStriker {
            actor: PlayerId(7),
            airtime_ticks: 2,
        };
        assert_eq!(
            game.apply_authoritative(1, 1, PlayerId(7), action.clone()),
            Err(GameError::SequenceMismatch)
        );
        assert_eq!(
            game.apply_authoritative(0, 2, PlayerId(7), action.clone()),
            Err(GameError::StageMismatch)
        );
        assert_eq!(
            game.apply_authoritative(0, 1, PlayerId(9), action.clone()),
            Err(GameError::ActorMismatch)
        );
        assert!(game.apply_authoritative(0, 1, PlayerId(7), action).is_ok());
    }

    #[test]
    fn repeated_sweeps_accumulate_until_airtime_expires() {
        let mut profile = development_profile();
        profile.stage_targets = vec![2];
        let mut g = GameSession::new(profile, players()).unwrap();
        g.apply(GameAction::TossStriker {
            actor: PlayerId(7),
            airtime_ticks: 3,
        })
        .unwrap();
        g.apply(GameAction::BeginSweep { actor: PlayerId(7) })
            .unwrap();
        g.apply(GameAction::Sweep {
            actor: PlayerId(7),
            pebble_ids: vec![0],
        })
        .unwrap();
        assert_eq!(g.snapshot().phase, TurnPhase::Sweeping);
        assert_eq!(g.snapshot().swept_this_turn, 1);
        g.apply(GameAction::Sweep {
            actor: PlayerId(7),
            pebble_ids: vec![1],
        })
        .unwrap();
        assert_eq!(g.snapshot().swept_this_turn, 2);
        g.apply(GameAction::AdvanceAirborneTick { actor: PlayerId(7) })
            .unwrap();
        g.apply(GameAction::AdvanceAirborneTick { actor: PlayerId(7) })
            .unwrap();
        assert_eq!(g.snapshot().phase, TurnPhase::Sweeping);
        g.apply(GameAction::AdvanceAirborneTick { actor: PlayerId(7) })
            .unwrap();
        assert_eq!(g.snapshot().phase, TurnPhase::CatchWindow);
        g.apply(GameAction::CatchStriker {
            actor: PlayerId(7),
            caught: true,
        })
        .unwrap();
        assert_eq!(g.banked_count_for(PlayerId(7)), 2);
    }

    #[test]
    fn insufficient_sweep_is_a_foul_and_does_not_bank_pebbles() {
        let mut game = GameSession::new(development_profile(), players()).unwrap();
        game.apply(GameAction::TossStriker {
            actor: PlayerId(7),
            airtime_ticks: 1,
        })
        .unwrap();
        game.apply(GameAction::BeginSweep { actor: PlayerId(7) })
            .unwrap();
        game.apply(GameAction::AdvanceAirborneTick { actor: PlayerId(7) })
            .unwrap();
        let events = game
            .apply(GameAction::CatchStriker {
                actor: PlayerId(7),
                caught: true,
            })
            .unwrap();
        assert!(events.contains(&GameEvent::FoulCommitted {
            player: PlayerId(7),
            outcome: TurnOutcome::FoulInsufficientSweep,
        }));
        assert_eq!(game.pebble_count(PebbleGroup::Banked), 0);
        assert_eq!(game.pebble_count(PebbleGroup::PlayArea), 12);
        assert_eq!(game.snapshot().active_player, PlayerId(9));
    }

    #[test]
    fn invalid_actions_do_not_advance_history_or_mutate_phase() {
        let mut game = GameSession::new(development_profile(), players()).unwrap();
        let before = game.snapshot().clone();
        assert_eq!(
            game.apply(GameAction::TossStriker {
                actor: PlayerId(7),
                airtime_ticks: 0
            }),
            Err(GameError::InvalidAirtime)
        );
        assert_eq!(game.snapshot(), &before);
        assert!(game.history().is_empty());
    }

    #[test]
    fn foul_rotates_player_and_restores_swept_pebbles() {
        let mut g = GameSession::new(development_profile(), players()).unwrap();
        begin(&mut g, PlayerId(7), vec![0]);
        g.apply(GameAction::CatchStriker {
            actor: PlayerId(7),
            caught: false,
        })
        .unwrap();
        assert_eq!(g.pebble_count(PebbleGroup::PlayArea), 12);
        assert_eq!(g.snapshot().active_player, PlayerId(9));
    }
}
