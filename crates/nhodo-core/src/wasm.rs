//! Narrow JavaScript-facing WebAssembly API. Gameplay rules remain in the Rust core.
use crate::protocol::{REPLAY_FORMAT_VERSION, ReplayEnvelope, SessionSummary};
use wasm_bindgen::prelude::*;

const ABI_VERSION: u32 = 1;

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
