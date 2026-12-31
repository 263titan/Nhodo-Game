use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use nhodo_core::{
    AuthoritativeCommand, GameAction, GameSession, MatchAuthority, Player, PlayerId,
    ReplayEnvelope, RulesProfile,
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, env, net::SocketAddr, sync::Arc};
use tokio::sync::RwLock;

pub mod postgres;

#[derive(Clone)]
struct AppState {
    matches: Arc<RwLock<HashMap<String, MatchAuthority>>>,
    player_tokens: Arc<HashMap<String, PlayerId>>,
    admin_token: Arc<String>,
}

#[derive(Debug)]
struct ApiError(StatusCode, &'static str);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, self.1).into_response()
    }
}

#[derive(Deserialize)]
struct CreateMatchRequest {
    match_id: String,
    rules: RulesProfile,
    players: Vec<Player>,
}

#[derive(Deserialize)]
struct ActionSubmission {
    sequence: u64,
    expected_stage: u32,
    action: GameAction,
}

#[derive(Serialize)]
struct MatchCreated {
    match_id: String,
    replay_format_version: u32,
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    value.strip_prefix("Bearer ")
}

fn require_admin(headers: &HeaderMap, state: &AppState) -> Result<(), ApiError> {
    let supplied =
        bearer(headers).ok_or(ApiError(StatusCode::UNAUTHORIZED, "missing bearer token"))?;
    if supplied != state.admin_token.as_str() {
        return Err(ApiError(
            StatusCode::FORBIDDEN,
            "admin authentication failed",
        ));
    }
    Ok(())
}

fn authenticated_player(headers: &HeaderMap, state: &AppState) -> Result<PlayerId, ApiError> {
    let supplied =
        bearer(headers).ok_or(ApiError(StatusCode::UNAUTHORIZED, "missing bearer token"))?;
    state
        .player_tokens
        .get(supplied)
        .copied()
        .ok_or(ApiError(StatusCode::UNAUTHORIZED, "unknown player token"))
}

async fn health() -> &'static str {
    "nhodo-match-server:ok"
}

async fn create_match(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<CreateMatchRequest>,
) -> Result<(StatusCode, Json<MatchCreated>), ApiError> {
    require_admin(&headers, &state)?;
    if request.match_id.trim().is_empty() || request.match_id.len() > 80 {
        return Err(ApiError(StatusCode::BAD_REQUEST, "invalid match id"));
    }
    if request
        .players
        .iter()
        .any(|player| !state.player_tokens.values().any(|id| *id == player.id))
    {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "every match player must have a configured authentication token",
        ));
    }
    let session = GameSession::new(request.rules, request.players)
        .map_err(|_| ApiError(StatusCode::BAD_REQUEST, "invalid match configuration"))?;
    let match_id = request.match_id;
    let mut matches = state.matches.write().await;
    if matches.contains_key(&match_id) {
        return Err(ApiError(StatusCode::CONFLICT, "match already exists"));
    }
    matches.insert(match_id.clone(), MatchAuthority::new(session));
    Ok((
        StatusCode::CREATED,
        Json(MatchCreated {
            match_id,
            replay_format_version: nhodo_core::REPLAY_FORMAT_VERSION,
        }),
    ))
}

async fn submit_action(
    State(state): State<AppState>,
    Path(match_id): Path<String>,
    headers: HeaderMap,
    Json(submission): Json<ActionSubmission>,
) -> Result<Json<nhodo_core::AuthoritativeUpdate>, ApiError> {
    let player = authenticated_player(&headers, &state)?;
    let mut matches = state.matches.write().await;
    let authority = matches
        .get_mut(&match_id)
        .ok_or(ApiError(StatusCode::NOT_FOUND, "match not found"))?;
    let command = AuthoritativeCommand {
        sequence: submission.sequence,
        expected_stage: submission.expected_stage,
        actor: player,
        action: submission.action,
    };
    let update = authority.apply(player, command).map_err(|_| {
        ApiError(
            StatusCode::CONFLICT,
            "command rejected by authoritative game state",
        )
    })?;
    Ok(Json(update))
}

async fn get_replay(
    State(state): State<AppState>,
    Path(match_id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<ReplayEnvelope>, ApiError> {
    let player = authenticated_player(&headers, &state)?;
    let matches = state.matches.read().await;
    let authority = matches
        .get(&match_id)
        .ok_or(ApiError(StatusCode::NOT_FOUND, "match not found"))?;
    if !authority
        .session()
        .players()
        .iter()
        .any(|member| member.id == player)
    {
        return Err(ApiError(
            StatusCode::FORBIDDEN,
            "player is not a match member",
        ));
    }
    let replay = authority
        .export_replay()
        .map_err(|_| ApiError(StatusCode::INTERNAL_SERVER_ERROR, "could not export replay"))?;
    Ok(Json(replay))
}

fn parse_player_tokens(raw: &str) -> Result<HashMap<String, PlayerId>, String> {
    let mut tokens = HashMap::new();
    for item in raw.split(',').filter(|item| !item.trim().is_empty()) {
        let (player, token) = item
            .split_once('=')
            .ok_or("expected PLAYER_ID=TOKEN entries")?;
        let id = player.parse::<u32>().map_err(|_| "invalid player id")?;
        let token = token.trim();
        if token.len() < 32 {
            return Err("player tokens must contain at least 32 characters".into());
        }
        if tokens.insert(token.to_owned(), PlayerId(id)).is_some() {
            return Err("duplicate player token".into());
        }
    }
    Ok(tokens)
}

#[tokio::main]
async fn main() {
    let admin_token = env::var("NHODO_ADMIN_TOKEN").expect("NHODO_ADMIN_TOKEN must be configured");
    assert!(
        admin_token.len() >= 32,
        "NHODO_ADMIN_TOKEN must contain at least 32 characters"
    );
    let player_tokens = parse_player_tokens(
        &env::var("NHODO_PLAYER_TOKENS").expect("NHODO_PLAYER_TOKENS must be configured"),
    )
    .expect("invalid NHODO_PLAYER_TOKENS");
    let state = AppState {
        matches: Arc::new(RwLock::new(HashMap::new())),
        player_tokens: Arc::new(player_tokens),
        admin_token: Arc::new(admin_token),
    };
    let app = app(state);
    let address: SocketAddr = env::var("NHODO_BIND")
        .unwrap_or_else(|_| "127.0.0.1:8080".into())
        .parse()
        .expect("NHODO_BIND must be a valid socket address");
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .expect("bind match server");
    axum::serve(listener, app)
        .await
        .expect("serve match server");
}

fn app(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(health))
        .route("/matches", post(create_match))
        .route("/matches/{match_id}/actions", post(submit_action))
        .route("/matches/{match_id}/replay", get(get_replay))
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use nhodo_core::RemainingStonePolicy;
    use tower::ServiceExt;

    const ADMIN: &str = "admin-token-with-at-least-32-characters";
    const PLAYER_ONE: &str = "player-one-token-with-at-least-32-characters";
    const PLAYER_TWO: &str = "player-two-token-with-at-least-32-characters";
    const OUTSIDER: &str = "outsider-token-with-at-least-32-characters";

    fn test_state() -> AppState {
        AppState {
            matches: Arc::new(RwLock::new(HashMap::new())),
            player_tokens: Arc::new(HashMap::from([
                (PLAYER_ONE.to_owned(), PlayerId(7)),
                (PLAYER_TWO.to_owned(), PlayerId(9)),
                (OUTSIDER.to_owned(), PlayerId(11)),
            ])),
            admin_token: Arc::new(ADMIN.to_owned()),
        }
    }

    fn profile() -> RulesProfile {
        RulesProfile {
            id: "integration-test".into(),
            display_name: "Integration test profile".into(),
            description: "A test-only profile.".into(),
            starting_stones: 12,
            minimum_sweep: 1,
            stage_targets: vec![1],
            remaining_policy: RemainingStonePolicy::Unrestricted,
            require_striker_catch: true,
            max_stages: None,
        }
    }

    fn players() -> Vec<Player> {
        vec![
            Player {
                id: PlayerId(7),
                display_name: "Player One".into(),
            },
            Player {
                id: PlayerId(9),
                display_name: "Player Two".into(),
            },
        ]
    }

    async fn send(
        router: Router,
        method: &str,
        uri: &str,
        token: Option<&str>,
        body: Option<serde_json::Value>,
    ) -> StatusCode {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(token) = token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let body = if let Some(value) = body {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(value.to_string())
        } else {
            Body::empty()
        };
        router
            .oneshot(builder.body(body).unwrap())
            .await
            .unwrap()
            .status()
    }

    #[tokio::test]
    async fn health_endpoint_is_public() {
        assert_eq!(
            send(app(test_state()), "GET", "/healthz", None, None).await,
            StatusCode::OK
        );
    }

    #[tokio::test]
    async fn match_creation_requires_admin_and_rejects_duplicates() {
        let router = app(test_state());
        let request = serde_json::json!({
            "match_id": "integration-match",
            "rules": profile(),
            "players": players()
        });
        assert_eq!(
            send(
                router.clone(),
                "POST",
                "/matches",
                None,
                Some(request.clone())
            )
            .await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            send(
                router.clone(),
                "POST",
                "/matches",
                Some(ADMIN),
                Some(request.clone())
            )
            .await,
            StatusCode::CREATED
        );
        assert_eq!(
            send(router, "POST", "/matches", Some(ADMIN), Some(request)).await,
            StatusCode::CONFLICT
        );
    }

    #[tokio::test]
    async fn action_identity_is_bound_to_the_authenticated_player() {
        let router = app(test_state());
        let created = serde_json::json!({
            "match_id": "identity-match",
            "rules": profile(),
            "players": players()
        });
        assert_eq!(
            send(
                router.clone(),
                "POST",
                "/matches",
                Some(ADMIN),
                Some(created)
            )
            .await,
            StatusCode::CREATED
        );

        let spoofed = serde_json::json!({
            "sequence": 0,
            "expected_stage": 1,
            "action": { "TossStriker": { "actor": 9, "airtime_ticks": 2 } }
        });
        assert_eq!(
            send(
                router.clone(),
                "POST",
                "/matches/identity-match/actions",
                Some(PLAYER_ONE),
                Some(spoofed)
            )
            .await,
            StatusCode::CONFLICT
        );

        let valid = serde_json::json!({
            "sequence": 0,
            "expected_stage": 1,
            "action": { "TossStriker": { "actor": 7, "airtime_ticks": 2 } }
        });
        assert_eq!(
            send(
                router,
                "POST",
                "/matches/identity-match/actions",
                Some(PLAYER_ONE),
                Some(valid)
            )
            .await,
            StatusCode::OK
        );
    }

    #[tokio::test]
    async fn replay_is_available_only_to_authenticated_match_members() {
        let router = app(test_state());
        let created = serde_json::json!({
            "match_id": "replay-match",
            "rules": profile(),
            "players": players()
        });
        assert_eq!(
            send(
                router.clone(),
                "POST",
                "/matches",
                Some(ADMIN),
                Some(created)
            )
            .await,
            StatusCode::CREATED
        );
        assert_eq!(
            send(
                router.clone(),
                "GET",
                "/matches/replay-match/replay",
                None,
                None
            )
            .await,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            send(
                router.clone(),
                "GET",
                "/matches/replay-match/replay",
                Some(OUTSIDER),
                None
            )
            .await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            send(
                router,
                "GET",
                "/matches/replay-match/replay",
                Some(PLAYER_TWO),
                None
            )
            .await,
            StatusCode::OK
        );
    }
}
