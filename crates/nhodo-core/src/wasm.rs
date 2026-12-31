//! Narrow JavaScript-facing WebAssembly API. Gameplay rules and physics remain in the Rust core.
use crate::game::{GameAction, GameSession};
use crate::protocol::{REPLAY_FORMAT_VERSION, ReplayEnvelope, SessionSummary};
use crate::rules::RulesProfile;
use crate::{PhysicsConfig, Pit, Simulation, Stone, StoneId, Vec2};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;

const ABI_VERSION: u32 = 2;

#[derive(serde::Serialize)]
struct PhysicsStoneView {
    id: u32,
    x: f32,
    z: f32,
    active: bool,
}

#[wasm_bindgen]
pub fn nhodo_abi_version() -> u32 {
    ABI_VERSION
}

#[wasm_bindgen]
pub fn nhodo_replay_format_version() -> u32 {
    REPLAY_FORMAT_VERSION
}

/// Validates and replays a versioned JSON envelope, returning a JSON session summary.
#[wasm_bindgen]
pub fn nhodo_verify_replay(json: &str) -> Result<String, JsValue> {
    let replay = ReplayEnvelope::decode_json(json)
        .map_err(|error| JsValue::from_str(&format!("Replay decode failed: {error:?}")))?;
    let session = replay
        .verify_and_replay()
        .map_err(|error| JsValue::from_str(&format!("Replay verification failed: {error:?}")))?;
    let summary = SessionSummary::from_session(&session);
    serde_json::to_string(&summary)
        .map_err(|error| JsValue::from_str(&format!("Summary encoding failed: {error}")))
}

/// JS-facing session handle pairing authoritative turn rules with the fixed-step physics simulation.
/// Physics impulses are only applied for actions accepted by the rules engine.
#[derive(Clone)]
#[wasm_bindgen]
pub struct WasmSession {
    inner: Rc<RefCell<GameSession>>,
    physics: Rc<RefCell<Simulation>>,
}

impl WasmSession {
    fn physics_view(&self) -> Result<String, JsValue> {
        let physics = self.physics.borrow();
        let stones: Vec<PhysicsStoneView> = physics
            .stones()
            .iter()
            .map(|stone| PhysicsStoneView {
                id: stone.id.0,
                x: stone.position.x,
                z: stone.position.y,
                active: stone.is_active,
            })
            .collect();
        serde_json::to_string(&stones)
            .map_err(|error| JsValue::from_str(&format!("Physics encoding failed: {error}")))
    }
}

#[wasm_bindgen]
impl WasmSession {
    /// Creates a session from JSON: { "rules": <RulesProfile>, "players": [<Player>...] }
    #[wasm_bindgen(constructor)]
    pub fn new(config_json: &str) -> Result<WasmSession, JsValue> {
        #[derive(serde::Deserialize)]
        struct Cfg {
            rules: RulesProfile,
            players: Vec<crate::game::Player>,
        }
        let cfg: Cfg = serde_json::from_str(config_json)
            .map_err(|error| JsValue::from_str(&format!("Invalid session config: {error}")))?;
        let session = GameSession::new(cfg.rules, cfg.players)
            .map_err(|error| JsValue::from_str(&format!("Could not create session: {error:?}")))?;

        let mut physics = Simulation::new(PhysicsConfig {
            pit: Some(Pit {
                center: Vec2::ZERO,
                radius: 0.55,
            }),
            ..PhysicsConfig::default()
        });
        let count = session.pebbles().len() as f32;
        for id in 0..session.pebbles().len() as u32 {
            let angle = (id as f32 / count) * 2.0 * std::f32::consts::PI;
            let radius = 1.4 + (id % 3) as f32 * 0.35;
            physics.add_stone(Stone::new(
                StoneId(id),
                Vec2::new(angle.cos() * radius, angle.sin() * radius),
                0.18,
            ));
        }

        Ok(Self {
            inner: Rc::new(RefCell::new(session)),
            physics: Rc::new(RefCell::new(physics)),
        })
    }

    /// Returns the current snapshot as JSON.
    pub fn snapshot_json(&self) -> Result<String, JsValue> {
        let session = self.inner.borrow();
        serde_json::to_string(session.snapshot())
            .map_err(|error| JsValue::from_str(&format!("Snapshot encoding failed: {error}")))
    }

    /// Returns players as JSON.
    pub fn players_json(&self) -> Result<String, JsValue> {
        let session = self.inner.borrow();
        serde_json::to_string(session.players())
            .map_err(|error| JsValue::from_str(&format!("Players encoding failed: {error}")))
    }

    /// Returns pebbles as JSON.
    pub fn pebbles_json(&self) -> Result<String, JsValue> {
        let session = self.inner.borrow();
        serde_json::to_string(session.pebbles())
            .map_err(|error| JsValue::from_str(&format!("Pebbles encoding failed: {error}")))
    }

    /// Returns the rules profile as JSON.
    pub fn rules_json(&self) -> Result<String, JsValue> {
        let session = self.inner.borrow();
        serde_json::to_string(session.profile())
            .map_err(|error| JsValue::from_str(&format!("Rules encoding failed: {error}")))
    }

    /// Returns fixed-step physics stone positions as JSON.
    pub fn physics_stones_json(&self) -> Result<String, JsValue> {
        self.physics_view()
    }

    /// Advances the fixed-step physics simulation and returns updated stone positions as JSON.
    pub fn step_physics_json(&self, seconds: f32) -> Result<String, JsValue> {
        self.physics.borrow_mut().advance(seconds);
        self.physics_view()
    }

    /// Applies a GameAction JSON value. Returns events as JSON array.
    pub fn apply_action_json(&self, action_json: &str) -> Result<String, JsValue> {
        let action: GameAction = serde_json::from_str(action_json)
            .map_err(|error| JsValue::from_str(&format!("Invalid action: {error}")))?;
        let events = {
            let mut session = self.inner.borrow_mut();
            session
                .apply(action.clone())
                .map_err(|error| JsValue::from_str(&format!("Action rejected: {error:?}")))?
        };
        {
            let mut physics = self.physics.borrow_mut();
            match &action {
                GameAction::Sweep { pebble_ids, .. } => {
                    for id in pebble_ids {
                        let angle = (*id as f32) * 0.7;
                        physics.apply_impulse(
                            StoneId(*id),
                            Vec2::new(angle.cos() * 2.2, angle.sin() * 2.2),
                        );
                    }
                }
                GameAction::AdvanceAirborneTick { .. } | GameAction::CatchStriker { .. } => {
                    physics.advance(1.0 / 60.0);
                }
                _ => {}
            }
        }
        serde_json::to_string(&events)
            .map_err(|error| JsValue::from_str(&format!("Events encoding failed: {error}")))
    }

    /// Returns a full session summary JSON.
    pub fn summary_json(&self) -> Result<String, JsValue> {
        let session = self.inner.borrow();
        let summary = SessionSummary::from_session(&session);
        serde_json::to_string(&summary)
            .map_err(|error| JsValue::from_str(&format!("Summary encoding failed: {error}")))
    }

    /// Returns the action history length.
    pub fn history_len(&self) -> u32 {
        self.inner.borrow().history().len() as u32
    }
}

/// JS-facing handle for the dedicated two-phase Nhodo round model.
#[derive(Clone)]
#[wasm_bindgen]
pub struct WasmNhodoRound {
    inner: Rc<RefCell<crate::nhodo_round::NhodoRound>>,
}

#[wasm_bindgen]
impl WasmNhodoRound {
    /// Creates a round from JSON: { "starting_vana": 12, "stage_limit": null }.
    #[wasm_bindgen(constructor)]
    pub fn new(config_json: &str) -> Result<WasmNhodoRound, JsValue> {
        #[derive(serde::Deserialize)]
        struct Config {
            starting_vana: u32,
            stage_limit: Option<u32>,
        }
        let config: Config = serde_json::from_str(config_json)
            .map_err(|error| JsValue::from_str(&format!("Invalid Nhodo round config: {error}")))?;
        let round = crate::nhodo_round::NhodoRound::new(config.starting_vana, config.stage_limit)
            .map_err(|error| {
            JsValue::from_str(&format!("Could not create Nhodo round: {error:?}"))
        })?;
        Ok(Self {
            inner: Rc::new(RefCell::new(round)),
        })
    }

    /// Returns the authoritative round snapshot as JSON.
    pub fn snapshot_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.inner.borrow().snapshot())
            .map_err(|error| JsValue::from_str(&format!("Snapshot encoding failed: {error}")))
    }

    /// Returns all vana and their current physical ledger location as JSON.
    pub fn vana_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(self.inner.borrow().vana())
            .map_err(|error| JsValue::from_str(&format!("Vana encoding failed: {error}")))
    }

    /// Applies a RoundAction JSON value and returns emitted events as JSON.
    pub fn apply_action_json(&self, action_json: &str) -> Result<String, JsValue> {
        let action: crate::nhodo_round::RoundAction = serde_json::from_str(action_json)
            .map_err(|error| JsValue::from_str(&format!("Invalid Nhodo action: {error}")))?;
        let events = self
            .inner
            .borrow_mut()
            .apply(action)
            .map_err(|error| JsValue::from_str(&format!("Nhodo action rejected: {error:?}")))?;
        serde_json::to_string(&events)
            .map_err(|error| JsValue::from_str(&format!("Events encoding failed: {error}")))
    }

    /// Returns the number of accepted actions.
    pub fn history_len(&self) -> u32 {
        self.inner.borrow().history().len() as u32
    }
}
