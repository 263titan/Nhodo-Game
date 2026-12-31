//! Transactional PostgreSQL persistence for authoritative matches.
//!
//! Every accepted command is committed together with its resulting snapshot.
//! The in-memory MatchAuthority is reconstructed from the append-only ledger;
//! PostgreSQL, not a process-local cache, is the source of truth.
use nhodo_core::{
    AuthoritativeCommand, AuthoritativeUpdate, GameSession, MatchAuthority, Player, PlayerId,
    REPLAY_FORMAT_VERSION, ReplayEnvelope, RulesProfile,
};
use serde_json::Value;
use sqlx::{PgPool, Row, types::Json};

#[derive(Clone)]
pub struct PgMatchRepository {
    pool: PgPool,
}

#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    #[error("database operation failed: {0}")]
    Database(#[from] sqlx::Error),
    #[error("invalid persisted match data")]
    InvalidData,
    #[error("match already exists")]
    AlreadyExists,
    #[error("match not found")]
    NotFound,
    #[error("command rejected by authoritative engine")]
    CommandRejected,
    #[error("persisted replay does not match its checkpoint")]
    CheckpointMismatch,
}

impl PgMatchRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create_match(
        &self,
        match_id: &str,
        rules: RulesProfile,
        players: Vec<Player>,
    ) -> Result<(), RepositoryError> {
        let session = GameSession::new(rules.clone(), players.clone())
            .map_err(|_| RepositoryError::InvalidData)?;
        let snapshot =
            serde_json::to_value(session.snapshot()).map_err(|_| RepositoryError::InvalidData)?;
        let mut tx = self.pool.begin().await?;
        let insert = sqlx::query(
            "INSERT INTO nhodo_matches              (match_id, replay_format_version, engine_version, rules, players, snapshot, last_sequence)              VALUES ($1, $2, $3, $4, $5, $6, -1)              ON CONFLICT (match_id) DO NOTHING",
        )
        .bind(match_id)
        .bind(i32::try_from(REPLAY_FORMAT_VERSION).map_err(|_| RepositoryError::InvalidData)?)
        .bind(nhodo_core::ENGINE_VERSION)
        .bind(Json(serde_json::to_value(&rules).map_err(|_| RepositoryError::InvalidData)?))
        .bind(Json(serde_json::to_value(&players).map_err(|_| RepositoryError::InvalidData)?))
        .bind(Json(snapshot))
        .execute(&mut *tx)
        .await?;
        if insert.rows_affected() != 1 {
            return Err(RepositoryError::AlreadyExists);
        }
        for player in &players {
            sqlx::query(
                "INSERT INTO nhodo_match_players (match_id, player_id, display_name) VALUES ($1, $2, $3)",
            )
            .bind(match_id)
            .bind(i64::from(player.id.0))
            .bind(&player.display_name)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Locks the match row, reconstructs its current state, applies one command,
    /// and persists the action ledger row plus checkpoint in the same transaction.
    pub async fn apply(
        &self,
        match_id: &str,
        authenticated_player: PlayerId,
        command: AuthoritativeCommand,
    ) -> Result<AuthoritativeUpdate, RepositoryError> {
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query(
            "SELECT rules, players, snapshot, last_sequence, status              FROM nhodo_matches WHERE match_id = $1 FOR UPDATE",
        )
        .bind(match_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RepositoryError::NotFound)?;

        if row.try_get::<String, _>("status")? != "in_progress" {
            return Err(RepositoryError::CommandRejected);
        }
        let rules: Value = row.try_get::<Json<Value>, _>("rules")?.0;
        let players: Value = row.try_get::<Json<Value>, _>("players")?.0;
        let checkpoint: Value = row.try_get::<Json<Value>, _>("snapshot")?.0;
        let last_sequence: i64 = row.try_get("last_sequence")?;
        if command.sequence
            != u64::try_from(last_sequence + 1).map_err(|_| RepositoryError::InvalidData)?
        {
            return Err(RepositoryError::CommandRejected);
        }

        let actions = sqlx::query(
            "SELECT sequence, action FROM nhodo_match_actions WHERE match_id = $1 ORDER BY sequence ASC",
        )
        .bind(match_id)
        .fetch_all(&mut *tx)
        .await?;
        let mut replay_actions = Vec::with_capacity(actions.len() + 1);
        for action_row in actions {
            let sequence: i64 = action_row.try_get("sequence")?;
            if sequence != replay_actions.len() as i64 {
                return Err(RepositoryError::InvalidData);
            }
            let action: Value = action_row.try_get::<Json<Value>, _>("action")?.0;
            replay_actions
                .push(serde_json::from_value(action).map_err(|_| RepositoryError::InvalidData)?);
        }

        let rules: RulesProfile =
            serde_json::from_value(rules).map_err(|_| RepositoryError::InvalidData)?;
        let players: Vec<Player> =
            serde_json::from_value(players).map_err(|_| RepositoryError::InvalidData)?;
        let session = GameSession::replay(rules, players, &replay_actions)
            .map_err(|_| RepositoryError::InvalidData)?;
        let rebuilt_checkpoint =
            serde_json::to_value(session.snapshot()).map_err(|_| RepositoryError::InvalidData)?;
        if rebuilt_checkpoint != checkpoint {
            return Err(RepositoryError::CheckpointMismatch);
        }

        let mut authority = MatchAuthority::new(session);
        let update = authority
            .apply(authenticated_player, command.clone())
            .map_err(|_| RepositoryError::CommandRejected)?;
        let action_json =
            serde_json::to_value(&command.action).map_err(|_| RepositoryError::InvalidData)?;
        let events_json =
            serde_json::to_value(&update.events).map_err(|_| RepositoryError::InvalidData)?;
        let snapshot_json =
            serde_json::to_value(&update.snapshot).map_err(|_| RepositoryError::InvalidData)?;
        sqlx::query(
            "INSERT INTO nhodo_match_actions (match_id, sequence, actor_id, expected_stage, action, events)              VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(match_id)
        .bind(i64::try_from(command.sequence).map_err(|_| RepositoryError::InvalidData)?)
        .bind(i64::from(authenticated_player.0))
        .bind(i32::try_from(command.expected_stage).map_err(|_| RepositoryError::InvalidData)?)
        .bind(Json(action_json))
        .bind(Json(events_json))
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE nhodo_matches SET snapshot = $2, last_sequence = $3,              status = CASE WHEN $4 THEN 'completed' ELSE 'in_progress' END, updated_at = now()              WHERE match_id = $1",
        )
        .bind(match_id)
        .bind(Json(snapshot_json))
        .bind(i64::try_from(command.sequence).map_err(|_| RepositoryError::InvalidData)?)
        .bind(update.snapshot.session_status == nhodo_core::SessionStatus::Completed)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(update)
    }

    /// Rebuilds the match from its immutable action ledger and verifies the
    /// stored snapshot before returning it to a reconnecting participant.
    pub async fn restore(&self, match_id: &str) -> Result<MatchAuthority, RepositoryError> {
        let row = sqlx::query(
            "SELECT rules, players, snapshot, replay_format_version, engine_version              FROM nhodo_matches WHERE match_id = $1",
        )
        .bind(match_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(RepositoryError::NotFound)?;
        let version: i32 = row.try_get("replay_format_version")?;
        if version != REPLAY_FORMAT_VERSION as i32 {
            return Err(RepositoryError::InvalidData);
        }
        let engine_version: String = row.try_get("engine_version")?;
        if engine_version != nhodo_core::ENGINE_VERSION {
            return Err(RepositoryError::InvalidData);
        }
        let rules: RulesProfile = serde_json::from_value(row.try_get::<Json<Value>, _>("rules")?.0)
            .map_err(|_| RepositoryError::InvalidData)?;
        let players: Vec<Player> =
            serde_json::from_value(row.try_get::<Json<Value>, _>("players")?.0)
                .map_err(|_| RepositoryError::InvalidData)?;
        let checkpoint: Value = row.try_get::<Json<Value>, _>("snapshot")?.0;
        let rows = sqlx::query(
            "SELECT sequence, action FROM nhodo_match_actions WHERE match_id = $1 ORDER BY sequence ASC",
        )
        .bind(match_id)
        .fetch_all(&self.pool)
        .await?;
        let mut replay_actions = Vec::with_capacity(rows.len());
        for action_row in rows {
            let sequence: i64 = action_row.try_get("sequence")?;
            if sequence != replay_actions.len() as i64 {
                return Err(RepositoryError::InvalidData);
            }
            let action: Value = action_row.try_get::<Json<Value>, _>("action")?.0;
            replay_actions
                .push(serde_json::from_value(action).map_err(|_| RepositoryError::InvalidData)?);
        }
        let replay = ReplayEnvelope::new(rules, players, replay_actions)
            .map_err(|_| RepositoryError::InvalidData)?;
        let session = replay
            .verify_and_replay()
            .map_err(|_| RepositoryError::InvalidData)?;
        if serde_json::to_value(session.snapshot()).map_err(|_| RepositoryError::InvalidData)?
            != checkpoint
        {
            return Err(RepositoryError::CheckpointMismatch);
        }
        Ok(MatchAuthority::new(session))
    }
}
