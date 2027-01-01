"use client";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import dynamic from "next/dynamic";

const NhodoScene = dynamic(
  () => import("@/components/NhodoScene").then((module) => module.NhodoScene),
  {
    ssr: false,
    loading: () => (
      <div className="scene-loading">Preparing the playing ground…</div>
    ),
  },
);
import {
  applyRoundAction,
  createRound,
  type FoulReason,
  type RoundAction,
  type RoundState,
} from "@/game/round-engine";
import { loadNhodoWasm, type WasmNhodoRoundHandle } from "@/game/wasm";
import { playStoneContact } from "@/game/stone-audio";

type WasmSnapshot = {
  phase: RoundState["phase"];
  stage: number;
  pit_count: number;
  held_count: number;
  banked_count: number;
  stage_banked_count: number;
  bank_target: number;
  ticks_until_catch: number;
  last_foul: FoulReason | null;
  completed_stages: number;
};
type WasmVana = { id: number; location: RoundState["vana"][number]["location"] };

const tutorialSteps = [
  { title: "Scoop out", body: "Lift amai. While it is airborne, gather vana from the pit with the same hand." },
  { title: "Catch amai", body: "Keep your eye on the heavy stone and close your hand around it before it falls." },
  { title: "Sweep in and bank", body: "Toss again, return the loose vana, and leave exactly the stage target outside." },
] as const;

function readWasm(session: WasmNhodoRoundHandle, previous: RoundState): RoundState {
  const snapshot = JSON.parse(session.snapshot_json()) as WasmSnapshot;
  const vana = JSON.parse(session.vana_json()) as WasmVana[];
  return {
    ...previous,
    phase: snapshot.phase,
    stage: snapshot.stage,
    pitCount: snapshot.pit_count,
    heldCount: snapshot.held_count,
    bankedCount: snapshot.banked_count,
    stageBankedCount: snapshot.stage_banked_count,
    bankTarget: snapshot.bank_target,
    ticksUntilCatch: snapshot.ticks_until_catch,
    lastFoul: snapshot.last_foul,
    completedStages: snapshot.completed_stages,
    vana,
    pendingBankIds: [],
  };
}

function foulCopy(reason: FoulReason | null) {
  switch (reason) {
    case "MissedAmai": return "The amai slipped. Your loose vana returned to the pit.";
    case "EmptyExtraction": return "No vana were scooped before the catch.";
    case "WrongBankCount": return "That sweep left the wrong number outside. Try the exact bank target.";
    default: return "";
  }
}

function phaseCopy(phase: RoundState["phase"]) {
  switch (phase) {
    case "AwaitingExtractionToss": return "Toss the amai, then scoop vana from the pit.";
    case "ExtractionAirborne": return "Scoop the vana while the amai is in the air.";
    case "ExtractionCatch": return "Catch the amai with the same hand.";
    case "AwaitingSweepToss": return "Toss again. This time, choose the vana to keep.";
    case "SweepAirborne": return "Select exactly the stage target to bank. Return the rest.";
    case "SweepCatch": return "Catch the amai to complete your sweep.";
    case "SessionComplete": return "The round is complete. Well played.";
  }
}

export function GameClient() {
  const [state, setState] = useState<RoundState>(() => createRound(12));
  const [selectedBankIds, setSelectedBankIds] = useState<number[]>([]);
  const [airtimeTicks, setAirtimeTicks] = useState(8);
  const [tutorialOpen, setTutorialOpen] = useState(false);
  const [tutorialStep, setTutorialStep] = useState(0);
  const [notice, setNotice] = useState("Amai ready. Your first scoop starts the round.");
  const [engine, setEngine] = useState<"loading" | "wasm" | "typescript">("loading");
  const wasmRef = useRef<WasmNhodoRoundHandle | null>(null);

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      const mod = await loadNhodoWasm();
      if (cancelled) return;
      if (!mod?.WasmNhodoRound) {
        setEngine("typescript");
        setNotice("Practice round ready.");
        return;
      }
      try {
        const session = new mod.WasmNhodoRound(JSON.stringify({ starting_vana: 12, stage_limit: null }));
        wasmRef.current = session;
        setState((previous) => readWasm(session, previous));
        setEngine("wasm");
        setNotice("Nhodo rules engine ready.");
      } catch {
        setEngine("typescript");
        setNotice("Practice round ready.");
      }
    })();
    return () => { cancelled = true; };
  }, []);

  const dispatch = useCallback((action: RoundAction) => {
    try {
      const session = wasmRef.current;
      if (session) {
        session.apply_action_json(JSON.stringify(action));
        setState((previous) => readWasm(session, previous));
      } else {
        setState((previous) => applyRoundAction(previous, action));
      }
      if (typeof action === "string") setNotice("Keep your eye on the amai.");
      else if ("TossAmai" in action) setNotice("Amai up. Move with purpose.");
      else if ("Extract" in action) {
        playStoneContact(action.Extract.vana_ids[0] ?? 0);
        setNotice("Good scoop. Keep your eye on the amai.");
      } else if ("ReturnAndBank" in action) {
        playStoneContact(action.ReturnAndBank.banked_ids[0] ?? 1);
        setNotice("Bank choice locked. Prepare to catch.");
      } else if ("CatchAmai" in action) {
        playStoneContact(13);
        setNotice("Catch complete.");
      }
    } catch (error) {
      setNotice(error instanceof Error ? error.message : "That move is not available now.");
    }
  }, []);

  useEffect(() => {
    if (!tutorialOpen) return;
    const timer = window.setInterval(() => setTutorialStep((step) => (step + 1) % 3), 3600);
    return () => window.clearInterval(timer);
  }, [tutorialOpen]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: reschedule the airborne tick when the remaining tick count changes
  useEffect(() => {
    if (tutorialOpen || (state.phase !== "ExtractionAirborne" && state.phase !== "SweepAirborne")) return;
    const timer = window.setTimeout(() => dispatch("AdvanceAirborneTick"), 420);
    return () => window.clearTimeout(timer);
  }, [state.phase, state.ticksUntilCatch, dispatch, tutorialOpen]);

  useEffect(() => {
    if (tutorialOpen || (state.phase !== "ExtractionCatch" && state.phase !== "SweepCatch")) return;
    const timer = window.setTimeout(() => {
      dispatch({ CatchAmai: { caught: false } });
    }, 1100);
    return () => window.clearTimeout(timer);
  }, [state.phase, dispatch, tutorialOpen]);

  useEffect(() => {
    if (state.lastFoul) setNotice(foulCopy(state.lastFoul));
  }, [state.lastFoul]);

  const pitVana = useMemo(() => state.vana.filter((item) => item.location === "Pit"), [state.vana]);
  const heldVana = useMemo(() => state.vana.filter((item) => item.location === "Held"), [state.vana]);
  const bankedVana = useMemo(() => state.vana.filter((item) => item.location === "Banked"), [state.vana]);
  const airborne = !tutorialOpen && (state.phase === "ExtractionAirborne" || state.phase === "SweepAirborne");
  const canExtract = !tutorialOpen && state.phase === "ExtractionAirborne";
  const canChooseBank = !tutorialOpen && state.phase === "SweepAirborne";
  const exactBankSelection = selectedBankIds.length === state.bankTarget;
  const catchReady = !tutorialOpen && (state.phase === "ExtractionCatch" || state.phase === "SweepCatch");

  const demoPhase: RoundState["phase"] = tutorialStep === 0
    ? "ExtractionAirborne"
    : tutorialStep === 1
      ? "ExtractionCatch"
      : "SweepAirborne";
  const demoVana = useMemo<RoundState["vana"]>(() => {
    const heldCount = tutorialStep === 2 ? 3 : 2;
    return Array.from({ length: 12 }, (_, id) => ({
      id,
      location: (id >= 12 - heldCount ? "Held" : "Pit") as RoundState["vana"][number]["location"],
    }));
  }, [tutorialStep]);
  const demoSelectedBankIds = tutorialStep === 2 ? [11] : [];

  function toss(airtime: number) {
    playStoneContact(13);
    setAirtimeTicks(airtime);
    dispatch({ TossAmai: { airtime_ticks: airtime } });
  }

  function toggleBank(id: number) {
    playStoneContact(id);
    setSelectedBankIds((current) => current.includes(id)
      ? current.filter((value) => value !== id)
      : [...current, id]);
  }

  function startFreshRound() {
    wasmRef.current = null;
    setState(createRound(12));
    setSelectedBankIds([]);
    setNotice("Amai ready. Your first scoop starts the round.");
    setEngine("loading");
    void (async () => {
      const mod = await loadNhodoWasm();
      if (!mod?.WasmNhodoRound) return;
      try {
        const session = new mod.WasmNhodoRound(JSON.stringify({ starting_vana: 12, stage_limit: null }));
        wasmRef.current = session;
        setState((previous) => readWasm(session, previous));
        setEngine("wasm");
      } catch { /* The deterministic TypeScript rules adapter remains available. */ }
    })();
  }

  return (
    <main className="game-shell">
      <header className="topbar">
        <a className="brand" href="/" aria-label="Nhodo home">
          <span className="brand-mark" aria-hidden="true">N</span>
          <span>NHODO<small>THE PEBBLE GAME</small></span>
        </a>
        <div className="top-meta">
          <span className="rules-tag">PLAY PROFILE · SCOOP & SWEEP</span>
          <span className={engine === "wasm" ? "engine-state live" : "engine-state"}>
            <i /> {engine === "wasm" ? "RUST ENGINE" : engine === "loading" ? "LOADING ENGINE" : "PRACTICE MODE"}
          </span>
        </div>
      </header>

      <section className="game-layout">
        <div className="play-column">
          <div className="round-heading">
            <div>
              <p className="kicker">THE PLAYING GROUND</p>
              <h1>Find your <em>rhythm.</em></h1>
            </div>
            <div className="stage-mark"><span>STAGE</span><strong>{String(state.stage).padStart(2, "0")}</strong></div>
          </div>

          <section className="earth-board scene-board" aria-label="Nhodo playing ground">
            <NhodoScene
              phase={tutorialOpen ? demoPhase : state.phase}
              airtimeTicks={tutorialOpen ? 8 : airtimeTicks}
              vana={tutorialOpen ? demoVana : state.vana}
              selectedBankIds={tutorialOpen ? demoSelectedBankIds : selectedBankIds}
              onToss={tutorialOpen ? () => undefined : toss}
              onExtract={tutorialOpen ? () => undefined : (id) => dispatch({ Extract: { vana_ids: [id] } })}
              onSelectBank={tutorialOpen ? () => undefined : toggleBank}
              tutorialMode={tutorialOpen}
            />
            <div className="board-topline">
              <span>VANA · THE SMALL STONES</span>
              <span>
                {tutorialOpen
                  ? demoVana.filter((item) => item.location === "Pit").length
                  : pitVana.length}{" "}
                IN THE PIT
              </span>
            </div>
            <div className="board-bottomline">
              <span>AMAI · THE TOSSING STONE</span>
              <span>
                {tutorialOpen
                  ? "DEMONSTRATION · LIVE ROUND PAUSED"
                  : airborne
                    ? `CATCH IN ${state.ticksUntilCatch}`
                    : "ONE HAND · TWO TOSSES"}
              </span>
            </div>
          </section>
          <section className="tutorial-card" aria-label="Animated Nhodo demonstrations">
            {!tutorialOpen ? (
              <button className="tutorial-trigger" type="button" onClick={() => { setTutorialStep(0); setTutorialOpen(true); }}>
                <span>Learn the two-toss rhythm</span><span aria-hidden="true">↗</span>
              </button>
            ) : (
              <>
                <div className="tutorial-overline">
                  <span>SCENE DEMONSTRATION · {String(tutorialStep + 1).padStart(2, "0")} / 03</span>
                  <button type="button" onClick={() => setTutorialOpen(false)}>CLOSE ×</button>
                </div>
                <h3>{tutorialSteps[tutorialStep].title}</h3>
                <p>{tutorialSteps[tutorialStep].body}</p>
                <div className="tutorial-progress" aria-hidden="true">
                  <span style={{ width: `${((tutorialStep + 1) / 3) * 100}%` }} />
                </div>
                <div className="tutorial-controls">
                  <button type="button" onClick={() => setTutorialStep((step) => (step + 2) % 3)}>← BACK</button>
                  <button type="button" onClick={() => setTutorialStep((step) => (step + 1) % 3)}>NEXT DEMONSTRATION →</button>
                </div>
              </>
            )}
          </section>

          <div className="stone-zones">
            <section className="stone-zone pit-zone">
              <div className="zone-heading"><span>00 / IN THE PIT</span><strong>{pitVana.length}</strong></div>
              <div className="loose-stones">
                {pitVana.map((item, index) => (
                  <button
                    key={item.id}
                    type="button"
                    className={`vana-stone stone-${index % 6} ${canExtract ? "selectable" : ""}`}
                    disabled={!canExtract}
                    aria-label={`Scoop vana ${item.id + 1}`}
                    onClick={() => dispatch({ Extract: { vana_ids: [item.id] } })}
                  />
                ))}
                {!pitVana.length && <span className="zone-empty">The pit is clear.</span>}
              </div>
            </section>
            <section className="stone-zone held-zone">
              <div className="zone-heading"><span>01 / IN HAND</span><strong>{heldVana.length}</strong></div>
              <div className="loose-stones">
                {heldVana.length ? heldVana.map((item, index) => (
                  <button
                    key={item.id}
                    type="button"
                    className={[
                      "vana-stone",
                      "held-stone",
                      `stone-${index % 6}`,
                      canChooseBank && "selectable",
                      selectedBankIds.includes(item.id) && "chosen",
                    ]
                      .filter(Boolean)
                      .join(" ")}
                    disabled={!canChooseBank}
                    aria-pressed={selectedBankIds.includes(item.id)}
                    aria-label={`Select vana ${item.id + 1} to bank`}
                    onClick={() => toggleBank(item.id)}
                  />
                )) : <span className="zone-empty">Your scooped stones appear here.</span>}
              </div>
            </section>
            <section className="stone-zone bank-zone">
              <div className="zone-heading"><span>02 / BANKED</span><strong>{bankedVana.length}</strong></div>
              <div className="loose-stones">
                {bankedVana.length ? bankedVana.map((item, index) => (
                  <span key={item.id} className={`vana-stone held-stone stone-${index % 6}`} />
                )) : <span className="zone-empty">Keep the stones you earn here.</span>}
              </div>
            </section>
          </div>
        </div>

        <aside className="play-panel">
          <div className="panel-overline"><span>YOUR ROUND</span><span className="live-dot" /></div>
          <div className="score-line">
            <div>
              <span className="metric-label">BANK TARGET</span>
              <strong>
                {state.bankTarget}
                <small> stones</small>
              </strong>
            </div>
            <div>
              <span className="metric-label">PIT LEFT</span>
              <strong>
                {state.pitCount}
                <small> stones</small>
              </strong>
            </div>
          </div>
          <div className="progress-track">
            <span
              style={{
                width: `${Math.max(
                  0,
                  Math.min(
                    100,
                    (state.stageBankedCount /
                      Math.max(
                        1,
                        state.stageBankedCount + state.pitCount + state.heldCount,
                      )) *
                      100,
                  ),
                )}%`,
              }}
            />
          </div>
          <p className="phase-label">
            {state.phase === "AwaitingSweepToss" ||
            state.phase === "SweepAirborne" ||
            state.phase === "SweepCatch"
              ? "SWEEP IN"
              : "SCOOP OUT"}
          </p>
          <h2>
            {state.phase === "SessionComplete"
              ? "Beautifully played."
              : state.phase === "ExtractionCatch" || state.phase === "SweepCatch"
                ? "Catch the amai."
                : state.phase === "AwaitingExtractionToss" ||
                    state.phase === "AwaitingSweepToss"
                  ? "Ready when you are."
                  : "Keep it moving."}
          </h2>
          <p className="phase-copy">{phaseCopy(state.phase)}</p>

          <div className="action-area">
            {(state.phase === "AwaitingExtractionToss" || state.phase === "AwaitingSweepToss") && (
              <button className="primary-action" type="button" onClick={() => toss(8)} disabled={engine === "loading" || tutorialOpen}>
                <span>↑</span> TOSS THE AMAI
              </button>
            )}
            {canExtract && <div className="instruction-chip"><span className="pulse-dot" /> Tap vana in the pit to scoop them out.</div>}
            {canChooseBank && (
              <>
                <div className="selection-count"><strong>{selectedBankIds.length} / {state.bankTarget}</strong><span>selected to bank</span></div>
                <button
                  className="primary-action"
                  type="button"
                  disabled={!exactBankSelection}
                  onClick={() => {
                    dispatch({ ReturnAndBank: { banked_ids: selectedBankIds } });
                    setSelectedBankIds([]);
                  }}
                >
                  RETURN THE REST · BANK {state.bankTarget}
                </button>
                <p className="microcopy">Choose exactly {state.bankTarget}. Every other held stone goes back into the pit.</p>
              </>
            )}
            {catchReady && (
              <button className="primary-action catch-action" type="button" onClick={() => dispatch({ CatchAmai: { caught: true } })}>
                <span>●</span> CATCH THE AMAI
              </button>
            )}
            {state.phase === "SessionComplete" && <button className="primary-action" type="button" onClick={startFreshRound}>PLAY AGAIN</button>}
            {airborne && <div className="airtime-meter"><span style={{ width: `${(state.ticksUntilCatch / 8) * 100}%` }} /></div>}
          </div>

          <div className="notice" role="status" aria-live="polite">{notice}</div>
          <div className="round-stats">
            <div><span>STAGE</span><strong>{state.stage}</strong></div>
            <div><span>STONES SCOOPED</span><strong>{state.heldCount}</strong></div>
            <div><span>STAGES CLEARED</span><strong>{state.completedStages}</strong></div>
          </div>
          <button className="quiet-reset" type="button" onClick={startFreshRound}>Restart practice round</button>
        </aside>
      </section>

      <footer className="game-footer">
        <span>NHODO · A PLAYABLE INTERPRETATION OF A LIVING TRADITION</span>
        <span>Rules vary by community. <a href="./docs/nhodo-gameplay-foundation/">Learn about this profile ↗</a></span>
      </footer>
    </main>
  );
}
