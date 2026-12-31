-- Durable storage foundation for authoritative Nhodo matches.
-- The match server connects with a trusted backend role; browser clients must never
-- receive database credentials or write directly to these tables.

CREATE TABLE IF NOT EXISTS nhodo_matches (
    match_id TEXT PRIMARY KEY,
    replay_format_version INTEGER NOT NULL CHECK (replay_format_version > 0),
    engine_version TEXT NOT NULL CHECK (length(engine_version) BETWEEN 1 AND 64),
    rules JSONB NOT NULL,
    players JSONB NOT NULL,
    snapshot JSONB NOT NULL,
    status TEXT NOT NULL DEFAULT 'in_progress'
        CHECK (status IN ('in_progress', 'completed', 'abandoned')),
    last_sequence BIGINT NOT NULL DEFAULT -1 CHECK (last_sequence >= -1),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS nhodo_match_players (
    match_id TEXT NOT NULL REFERENCES nhodo_matches(match_id) ON DELETE CASCADE,
    player_id BIGINT NOT NULL CHECK (player_id BETWEEN 0 AND 4294967295),
    display_name TEXT NOT NULL CHECK (length(trim(display_name)) > 0),
    joined_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (match_id, player_id)
);

CREATE TABLE IF NOT EXISTS nhodo_match_actions (
    match_id TEXT NOT NULL REFERENCES nhodo_matches(match_id) ON DELETE CASCADE,
    sequence BIGINT NOT NULL CHECK (sequence >= 0),
    actor_id BIGINT NOT NULL CHECK (actor_id BETWEEN 0 AND 4294967295),
    expected_stage INTEGER NOT NULL CHECK (expected_stage > 0),
    action JSONB NOT NULL,
    events JSONB NOT NULL DEFAULT '[]'::jsonb,
    accepted_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (match_id, sequence),
    FOREIGN KEY (match_id, actor_id)
        REFERENCES nhodo_match_players(match_id, player_id)
);

CREATE INDEX IF NOT EXISTS nhodo_matches_status_updated_idx
    ON nhodo_matches (status, updated_at DESC);

CREATE INDEX IF NOT EXISTS nhodo_match_actions_actor_time_idx
    ON nhodo_match_actions (match_id, actor_id, accepted_at);

-- Append-only action history: application role may insert and select, but should
-- not update or delete accepted commands. Match deletion is an explicit retention action.
COMMENT ON TABLE nhodo_matches IS
    'Authoritative match metadata and latest verified state checkpoint.';
COMMENT ON TABLE nhodo_match_players IS
    'Membership boundary for authenticated participants in each match.';
COMMENT ON TABLE nhodo_match_actions IS
    'Ordered, append-only authoritative command ledger; sequence is unique per match.';
