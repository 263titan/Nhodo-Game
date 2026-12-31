# Persistent multiplayer storage

## Status

The PostgreSQL schema in `migrations/0001_persistent_matches.sql` establishes the durable data model. It is a migration foundation, **not yet a wired persistence implementation**: the current Axum process still uses in-memory `HashMap` state. Do not configure a production deployment on the assumption that this migration alone enables recovery.

## Data model

- `nhodo_matches`: rules profile, participants payload, latest verified snapshot, engine/replay versions, status and last accepted sequence.
- `nhodo_match_players`: explicit match membership and player display identity.
- `nhodo_match_actions`: append-only accepted command ledger, uniquely ordered by `(match_id, sequence)`.

The composite foreign key on actions prevents recording commands for non-members. Numeric player IDs are constrained to the Rust `u32` range. The sequence starts at zero in the engine; `last_sequence = -1` represents a newly created match.

## Required transaction boundary

The future PostgreSQL repository must apply each command in one database transaction:

1. Lock the match row with `SELECT ... FOR UPDATE`.
2. Confirm the authenticated player is a member.
3. Compare the submitted sequence with `last_sequence + 1` and validate the expected stage.
4. Load/rebuild the authoritative session, apply the command using `MatchAuthority`, and verify the session history.
5. Insert exactly one action row and update the match snapshot, status and `last_sequence`.
6. Commit before returning the authoritative update to the client.

A uniqueness conflict must be treated as a stale/replayed command, not retried as a new action. The in-memory engine must not be mutated as the durable source of truth before commit. Rebuild from the rules, players and ordered action ledger on process recovery; compare the rebuilt snapshot with the stored checkpoint before serving the match. A mismatch must quarantine the match for investigation rather than silently accepting play.

## Security and operations

Use a dedicated backend database role and keep its credentials server-side. Never expose a database service-role key to the browser. Restrict table privileges to the match server, use TLS for database connections, and establish backup/restore, retention and migration rollback procedures before production. If a client-facing Supabase API is later enabled, add explicit RLS policies and keep authoritative writes behind the match server.

## Next implementation step

Add a repository abstraction with a PostgreSQL implementation and transaction-level tests against an ephemeral PostgreSQL service in CI. Then switch match creation, action submission and replay reads to that repository. Only after those tests pass should the in-memory store be described as replaced.
