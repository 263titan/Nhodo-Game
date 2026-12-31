"use client";

import dynamic from "next/dynamic";
import { useEffect, useMemo, useRef, useState } from "react";
import {
  advanceTick,
  bankedByPlayer,
  beginSweep,
  createGame,
  defaultRules,
  type GameState,
  resolveCatch,
  sweepStone,
  targetForStage,
  tossStriker,
} from "@/game/engine";
import { loadNhodoWasm, type WasmSessionHandle } from "@/game/wasm";

const Arena = dynamic(() => import("@/components/Arena").then((m) => m.Arena), {
  ssr: false,
});

type RustSnapshot = {
  phase: GameState["snapshot"]["phase"];
  stage: number;
  active_player: number;
  swept_this_turn: number;
  ticks_until_catch_window: number;
  last_outcome: string | null;
  session_status: GameState["snapshot"]["sessionStatus"];
};

type RustPebble = {
  id: number;
  group: GameState["stones"][number]["group"];
  banked_by: number | null;
};

type RustPhysicsStone = {
  id: number;
  x: number;
  z: number;
  active: boolean;
};

function phaseLabel(phase: GameState["snapshot"]["phase"]) {
  switch (phase) {
    case "AwaitingToss":
      return "Awaiting toss";
    case "StrikerAirborne":
      return "Striker airborne";
    case "Sweeping":
      return "Sweeping";
    case "CatchWindow":
      return "Catch window";
    case "Resolved":
      return "Resolved";
  }
}

function toSnapshot(value: RustSnapshot): GameState["snapshot"] {
  return {
    phase: value.phase,
    stage: value.stage,
    activePlayer: value.active_player,
    sweptThisTurn: value.swept_this_turn,
    ticksUntilCatchWindow: value.ticks_until_catch_window,
    lastOutcome: value.last_outcome,
    sessionStatus: value.session_status,
  };
}

function toStones(
  pebbles: RustPebble[],
  positions: RustPhysicsStone[],
  previous: GameState["stones"],
): GameState["stones"] {
  const byId = new Map(previous.map((stone) => [stone.id, stone]));
  const posById = new Map(positions.map((stone) => [stone.id, stone]));
  return pebbles.map((pebble) => {
    const old = byId.get(pebble.id);
    const pos = posById.get(pebble.id);
    return {
      id: pebble.id,
      group: pebble.group,
      bankedBy: pebble.banked_by,
      x: pos?.x ?? old?.x ?? 0,
      z: pos?.z ?? old?.z ?? 0,
    };
  });
}

function configForRules() {
  return {
    rules: {
      id: defaultRules.id,
      display_name: defaultRules.displayName,
      description:
        "Development example profile used by the web vertical slice.",
      starting_stones: defaultRules.startingStones,
      minimum_sweep: defaultRules.minimumSweep,
      stage_targets: defaultRules.stageTargets,
      remaining_policy: "Unrestricted",
      require_striker_catch: defaultRules.requireStrikerCatch,
      max_stages: defaultRules.maxStages,
    },
    players: [
      { id: 1, display_name: "Player 1" },
      { id: 2, display_name: "Player 2" },
    ],
  };
}

function outcomeMessage(snapshot: GameState["snapshot"]) {
  switch (snapshot.lastOutcome) {
    case "Success":
      return snapshot.sessionStatus === "Completed"
        ? "Success! Pebbles banked. Session completed."
        : "Success! Pebbles banked and stage advanced.";
    case "FoulMissedCatch":
      return "Foul: missed catch. Swept pebbles returned. Turn passes.";
    case "FoulInsufficientSweep":
      return "Foul: insufficient sweep. Pebbles returned. Turn passes.";
    case "FoulWrongRemainingCount":
      return "Foul: wrong remaining pebble count. Turn passes.";
    default:
      return undefined;
  }
}

function withLog(
  state: GameState,
  message?: string,
): Pick<GameState, "log" | "logSeq"> {
  if (!message) return { log: state.log, logSeq: state.logSeq };
  const id = Math.max(state.logSeq, state.log[0]?.id ?? 0) + 1;
  return {
    log: [{ id, text: message }, ...state.log].slice(0, 20),
    logSeq: id,
  };
}

function syncFromSession(
  session: WasmSessionHandle,
  previous: GameState,
  logEntry?: string,
): GameState {
  const snapshot = toSnapshot(
    JSON.parse(session.snapshot_json()) as RustSnapshot,
  );
  const pebbles = JSON.parse(session.pebbles_json()) as RustPebble[];
  const positions = JSON.parse(
    session.physics_stones_json(),
  ) as RustPhysicsStone[];
  const synced: GameState = {
    ...previous,
    snapshot,
    stones: toStones(pebbles, positions, previous.stones),
  };
  return {
    ...synced,
    ...withLog(synced, outcomeMessage(snapshot) ?? logEntry),
  };
}

export function GameClient() {
  const [state, setState] = useState<GameState>(() => createGame(defaultRules));
  const [engineMode, setEngineMode] = useState<"ts" | "wasm">("ts");
  const wasmRef = useRef<WasmSessionHandle | null>(null);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      const mod = await loadNhodoWasm();
      if (cancelled || !mod) return;
      try {
        const session = new mod.WasmSession(JSON.stringify(configForRules()));
        wasmRef.current = session;
        setEngineMode("wasm");
        setState((prev) => {
          const synced = syncFromSession(session, prev);
          return {
            ...synced,
            ...withLog(synced, "Rust/WASM engine connected."),
          };
        });
      } catch {
        // Keep TypeScript fallback when the WASM bundle is unavailable.
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  function applyWasm(
    action: unknown,
    fallback: (s: GameState) => GameState,
    label: string,
  ) {
    const session = wasmRef.current;
    if (!session) {
      setState(fallback);
      return;
    }
    try {
      session.apply_action_json(JSON.stringify(action));
      setState((prev) => syncFromSession(session, prev, label));
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      setState((prev) => ({
        ...prev,
        ...withLog(prev, message.replace("Action rejected: ", "Rejected: ")),
      }));
    }
  }

  function reset() {
    wasmRef.current = null;
    setEngineMode("ts");
    setState(createGame(defaultRules));
    void (async () => {
      const mod = await loadNhodoWasm();
      if (!mod) return;
      try {
        const session = new mod.WasmSession(JSON.stringify(configForRules()));
        wasmRef.current = session;
        setEngineMode("wasm");
        setState((prev) => {
          const synced = syncFromSession(session, {
            ...createGame(defaultRules),
            logSeq: prev.logSeq,
          });
          return {
            ...synced,
            ...withLog(synced, "New game (Rust/WASM engine)."),
          };
        });
      } catch {
        // Fallback state is already active.
      }
    })();
  }

  const target = targetForStage(state.rules, state.snapshot.stage);

  const statusTone = useMemo(() => {
    if (state.snapshot.lastOutcome === "Success") return "badge-ok";
    if (state.snapshot.lastOutcome?.startsWith("Foul")) return "badge-danger";
    return "badge-warn";
  }, [state.snapshot.lastOutcome]);

  const canToss =
    state.snapshot.sessionStatus === "InProgress" &&
    state.snapshot.phase === "AwaitingToss";
  const canBeginSweep =
    state.snapshot.sessionStatus === "InProgress" &&
    state.snapshot.phase === "StrikerAirborne";
  const canTick =
    state.snapshot.sessionStatus === "InProgress" &&
    (state.snapshot.phase === "StrikerAirborne" ||
      state.snapshot.phase === "Sweeping");
  const canCatch =
    state.snapshot.sessionStatus === "InProgress" &&
    state.snapshot.phase === "CatchWindow";
  const active = state.snapshot.activePlayer;

  return (
    <main className="shell">
      <section className="stage" aria-label="Nhodo arena">
        <div className="hud">
          <span className="pill">
            Phase: {phaseLabel(state.snapshot.phase)}
          </span>
          <span className="pill">Stage: {state.snapshot.stage}</span>
          <span className="pill">Target: {target}</span>
          <span className="pill">
            Active: Player {state.snapshot.activePlayer}
          </span>
          <span className="pill">
            Engine: {engineMode === "wasm" ? "Rust/WASM" : "TS fallback"}
          </span>
        </div>
        <div className="canvas-wrap">
          <Arena
            state={state}
            sweepEnabled={state.snapshot.phase === "Sweeping"}
            onSweep={(id) =>
              applyWasm(
                { Sweep: { actor: active, pebble_ids: [id] } },
                (s) => sweepStone(s, id),
                `Swept pebble ${id}.`,
              )
            }
          />
        </div>
      </section>

      <aside className="panel">
        <p className="eyebrow">Nhodo / playable vertical slice</p>
        <h1>Play Nhodo</h1>
        <p className="lead">
          Toss the striker, sweep pebbles while it is airborne, then catch it.
          Rules and pebble physics are enforced by the Rust engine (WASM when
          available; TypeScript fallback for local preview).
        </p>

        <div className="grid">
          <div className="card">
            <span className="label">Turn</span>
            <div className="value">Player {state.snapshot.activePlayer}</div>
          </div>
          <div className="card">
            <span className="label">Swept this turn</span>
            <div className="value">
              {state.snapshot.sweptThisTurn} / {target}
            </div>
          </div>
          <div className="card">
            <span className="label">Catch timer</span>
            <div className="value">
              {state.snapshot.ticksUntilCatchWindow} tick(s)
            </div>
          </div>
          <div className="card">
            <span className="label">Session</span>
            <div className={`value ${statusTone}`}>
              {state.snapshot.sessionStatus}
            </div>
          </div>
        </div>

        <div className="grid" style={{ marginTop: 12 }}>
          {state.players.map((player) => (
            <div className="card" key={player.id}>
              <span className="label">{player.name}</span>
              <div className="value">
                {bankedByPlayer(state, player.id)} banked
              </div>
            </div>
          ))}
        </div>

        <div className="row">
          <button
            type="button"
            className="btn"
            onClick={() =>
              applyWasm(
                { TossStriker: { actor: active, airtime_ticks: 2 } },
                (s) => tossStriker(s, 2),
                "Striker tossed.",
              )
            }
            disabled={!canToss}
          >
            Toss striker
          </button>
          <button
            type="button"
            className="btn secondary"
            onClick={() =>
              applyWasm(
                { BeginSweep: { actor: active } },
                (s) => beginSweep(s),
                "Sweep window open.",
              )
            }
            disabled={!canBeginSweep}
          >
            Begin sweep
          </button>
          <button
            type="button"
            className="btn secondary"
            onClick={() => {
              const pebble = state.stones.find((s) => s.group === "PlayArea");
              if (pebble) {
                applyWasm(
                  { Sweep: { actor: active, pebble_ids: [pebble.id] } },
                  (s) => sweepStone(s, pebble.id),
                  `Swept pebble ${pebble.id}.`,
                );
              }
            }}
            disabled={state.snapshot.phase !== "Sweeping"}
          >
            Sweep pebble
          </button>
          <button
            type="button"
            className="btn secondary"
            onClick={() =>
              applyWasm(
                { AdvanceAirborneTick: { actor: active } },
                (s) => advanceTick(s),
                "Tick advanced.",
              )
            }
            disabled={!canTick}
          >
            Advance tick
          </button>
        </div>
        <div className="row">
          <button
            type="button"
            className="btn"
            onClick={() =>
              applyWasm(
                { CatchStriker: { actor: active, caught: true } },
                (s) => resolveCatch(s, true),
                "Catch resolved.",
              )
            }
            disabled={!canCatch}
          >
            Catch
          </button>
          <button
            type="button"
            className="btn secondary"
            onClick={() =>
              applyWasm(
                { CatchStriker: { actor: active, caught: false } },
                (s) => resolveCatch(s, false),
                "Catch missed.",
              )
            }
            disabled={!canCatch}
          >
            Miss catch
          </button>
          <button type="button" className="btn secondary" onClick={reset}>
            New game
          </button>
        </div>

        <div className="status" aria-live="polite">
          <strong>Status:</strong> {state.log[0]?.text}
        </div>
        <ul className="log" aria-label="Game log">
          {state.log.slice(0, 6).map((entry) => (
            <li key={entry.id}>{entry.text}</li>
          ))}
        </ul>

        <p className="footer-note">
          Rules note: Nhodo has regional and household variations. This profile
          is a labelled development example, not a universal ruleset.{" "}
          <a href="./docs/">Engineering docs</a> ·{" "}
          <a href="https://github.com/263titan/Nhodo-Game">Source</a>
        </p>
      </aside>
    </main>
  );
}
