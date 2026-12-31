//! Versioned interchange format for deterministic session replays.
use crate::game::{GameAction, GameError, GameSession, Player, PlayerId, SessionStatus};
use crate::rules::RulesProfile;
use serde::{Deserialize, Serialize};

/// Bump only when the serialized replay contract becomes incompatible.
pub const REPLAY_FORMAT_VERSION: u32 = 1;
/// Version of the Nhodo domain engine represented by this crate.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");
/// A hard limit prevents untrusted replay payloads from exhausting memory or CPU.
pub const MAX_REPLAY_ACTIONS: usize = 1_000_000;
/// Maximum accepted UTF-8 replay payload size (16 MiB).
pub const MAX_REPLAY_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthoritativeCommand {
    pub sequence: u64,
    pub expected_stage: u32,
    pub actor: PlayerId,
    pub action: GameAction,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayEnvelope {
    pub format_version: u32,
    pub engine_version: String,
    pub rules: RulesProfile,
    pub players: Vec<Player>,
    pub actions: Vec<GameAction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplayError {
    UnsupportedFormat(u32),
    TooManyActions,
    InvalidPayload,
    Engine(GameError),
}

impl From<GameError> for ReplayError {
    fn from(value: GameError) -> Self { Self::Engine(value) }
}

impl ReplayEnvelope {
    pub fn new(rules: RulesProfile, players: Vec<Player>, actions: Vec<GameAction>) -> Result<Self, ReplayError> {
        if actions.len() > MAX_REPLAY_ACTIONS { return Err(ReplayError::TooManyActions); }
        Ok(Self { format_version: REPLAY_FORMAT_VERSION, engine_version: ENGINE_VERSION.to_owned(), rules, players, actions })
    }

    pub fn from_session(session: &GameSession) -> Result<Self, ReplayError> {
        Self::new(session.profile().clone(), session.players().to_vec(),
            session.history().iter().map(|record| record.action.clone()).collect())
    }

    pub fn encode_json(&self) -> Result<String, ReplayError> {
        if self.format_version != REPLAY_FORMAT_VERSION { return Err(ReplayError::UnsupportedFormat(self.format_version)); }
        if self.actions.len() > MAX_REPLAY_ACTIONS { return Err(ReplayError::TooManyActions); }
        let encoded = serde_json::to_string(self).map_err(|_| ReplayError::InvalidPayload)?;
        if encoded.len() > MAX_REPLAY_BYTES { return Err(ReplayError::InvalidPayload); }
        Ok(encoded)
    }

    pub fn decode_json(json: &str) -> Result<Self, ReplayError> {
        if json.len() > MAX_REPLAY_BYTES { return Err(ReplayError::InvalidPayload); }
        let replay: Self = serde_json::from_str(json).map_err(|_| ReplayError::InvalidPayload)?;
        if replay.format_version != REPLAY_FORMAT_VERSION { return Err(ReplayError::UnsupportedFormat(replay.format_version)); }
        if replay.actions.len() > MAX_REPLAY_ACTIONS { return Err(ReplayError::TooManyActions); }
        replay.rules.validate().map_err(|_| ReplayError::InvalidPayload)?;
        Ok(replay)
    }

    pub fn verify_and_replay(&self) -> Result<GameSession, ReplayError> {
        if self.format_version != REPLAY_FORMAT_VERSION { return Err(ReplayError::UnsupportedFormat(self.format_version)); }
        if self.actions.len() > MAX_REPLAY_ACTIONS { return Err(ReplayError::TooManyActions); }
        let session = GameSession::replay(self.rules.clone(), self.players.clone(), &self.actions)?;
        session.verify_history()?;
        Ok(session)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerResult {
    pub player_id: PlayerId,
    pub display_name: String,
    pub banked_pebbles: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSummary {
    pub status: SessionStatus,
    pub completed_stages: u32,
    pub results: Vec<PlayerResult>,
}

impl SessionSummary {
    pub fn from_session(session: &GameSession) -> Self {
        let results = session.players().iter().map(|player| PlayerResult {
            player_id: player.id,
            display_name: player.display_name.clone(),
            banked_pebbles: session.banked_count_for(player.id) as u32,
        }).collect();
        let completed_stages = if session.snapshot().last_outcome == Some(crate::game::TurnOutcome::Success)
            && session.snapshot().session_status == SessionStatus::Completed {
            session.snapshot().stage
        } else {
            session.snapshot().stage.saturating_sub(1)
        };
        Self { status: session.snapshot().session_status, completed_stages, results }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{GameAction, Player, PlayerId};
    use crate::rules::development_profile;

    #[test]
    fn replay_json_round_trip_is_deterministic() {
        let players = vec![Player { id: PlayerId(1), display_name: "A".into() }];
        let replay = ReplayEnvelope::new(development_profile(), players, vec![
            GameAction::TossStriker { actor: PlayerId(1), airtime_ticks: 2 },
            GameAction::BeginSweep { actor: PlayerId(1) },
            GameAction::Sweep { actor: PlayerId(1), pebble_ids: vec![0] },
            GameAction::CatchStriker { actor: PlayerId(1), caught: true },
        ]).unwrap();
        let encoded = replay.encode_json().unwrap();
        let decoded = ReplayEnvelope::decode_json(&encoded).unwrap();
        assert_eq!(decoded, replay);
        assert_eq!(decoded.verify_and_replay().unwrap().snapshot().stage, 2);
    }

    #[test]
    fn rejects_unknown_replay_format_and_excessive_action_count() {
        let mut replay = ReplayEnvelope::new(development_profile(), vec![
            Player { id: PlayerId(1), display_name: "A".into() }
        ], vec![]).unwrap();
        replay.format_version = REPLAY_FORMAT_VERSION + 1;
        assert!(matches!(replay.encode_json(), Err(ReplayError::UnsupportedFormat(_))));
        replay.format_version = REPLAY_FORMAT_VERSION;
        replay.actions = vec![GameAction::BeginSweep { actor: PlayerId(1) }; MAX_REPLAY_ACTIONS + 1];
        assert_eq!(replay.encode_json(), Err(ReplayError::TooManyActions));
    }

    #[test]
    fn summary_tracks_per_player_bank_ownership() {
        let players = vec![
            Player { id: PlayerId(1), display_name: "A".into() },
            Player { id: PlayerId(2), display_name: "B".into() },
        ];
        let mut game = GameSession::new(development_profile(), players).unwrap();
        for action in [
            GameAction::TossStriker { actor: PlayerId(1), airtime_ticks: 1 },
            GameAction::BeginSweep { actor: PlayerId(1) },
            GameAction::Sweep { actor: PlayerId(1), pebble_ids: vec![0] },
            GameAction::CatchStriker { actor: PlayerId(1), caught: true },
        ] { game.apply(action).unwrap(); }
        let summary = SessionSummary::from_session(&game);
        assert_eq!(summary.results[0].banked_pebbles, 1);
        assert_eq!(summary.results[1].banked_pebbles, 0);
        assert_eq!(summary.completed_stages, 1);
    }
}
