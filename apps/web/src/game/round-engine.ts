export type VanaLocation = "Pit" | "Held" | "Banked";
export type RoundPhase =
  | "AwaitingExtractionToss"
  | "ExtractionAirborne"
  | "ExtractionCatch"
  | "AwaitingSweepToss"
  | "SweepAirborne"
  | "SweepCatch"
  | "SessionComplete";
export type FoulReason = "MissedAmai" | "EmptyExtraction" | "WrongBankCount";

export type Vana = { id: number; location: VanaLocation };
export type RoundState = {
  stage: number;
  phase: RoundPhase;
  vana: Vana[];
  pitCount: number;
  heldCount: number;
  bankedCount: number;
  stageBankedCount: number;
  bankTarget: number;
  ticksUntilCatch: number;
  lastFoul: FoulReason | null;
  completedStages: number;
  startingVana: number;
  stageLimit: number | null;
  pendingBankIds: number[];
};

export type RoundAction =
  | { TossAmai: { airtime_ticks: number } }
  | { Extract: { vana_ids: number[] } }
  | { ReturnAndBank: { banked_ids: number[] } }
  | "AdvanceAirborneTick"
  | { CatchAmai: { caught: boolean } };

function targetForStage(stage: number) {
  return Math.min(stage, 10);
}

function vanaCountForStage(startingVana: number, stage: number) {
  const target = targetForStage(stage);
  const roundedUp = Math.ceil(startingVana / target) * target;
  return roundedUp <= 20 ? roundedUp : Math.floor(20 / target) * target;
}

export function createRound(startingVana = 12, stageLimit: number | null = null): RoundState {
  if (!Number.isInteger(startingVana) || startingVana < 10 || startingVana > 20) {
    throw new Error("Starting vana must be between 10 and 20.");
  }
  return {
    stage: 1,
    phase: "AwaitingExtractionToss",
    vana: Array.from({ length: startingVana }, (_, id) => ({ id, location: "Pit" })),
    pitCount: startingVana,
    heldCount: 0,
    bankedCount: 0,
    stageBankedCount: 0,
    bankTarget: 1,
    ticksUntilCatch: 0,
    lastFoul: null,
    completedStages: 0,
    startingVana,
    stageLimit,
    pendingBankIds: [],
  };
}

function unique(ids: number[]) {
  return new Set(ids).size === ids.length;
}

function foul(state: RoundState, reason: FoulReason): RoundState {
  const vana = state.vana.map((item) =>
    item.location === "Held" ? { ...item, location: "Pit" as const } : item,
  );
  return {
    ...state,
    vana,
    pitCount: vana.filter((item) => item.location === "Pit").length,
    heldCount: 0,
    pendingBankIds: [],
    phase: "AwaitingExtractionToss",
    ticksUntilCatch: 0,
    lastFoul: reason,
  };
}

export function applyRoundAction(state: RoundState, action: RoundAction): RoundState {
  if (typeof action === "string") {
    if (action !== "AdvanceAirborneTick" || (state.phase !== "ExtractionAirborne" && state.phase !== "SweepAirborne")) {
      throw new Error("Amai is not airborne.");
    }
    const ticksUntilCatch = Math.max(0, state.ticksUntilCatch - 1);
    return {
      ...state,
      ticksUntilCatch,
      phase: ticksUntilCatch === 0
        ? state.phase === "SweepAirborne" ? "SweepCatch" : "ExtractionCatch"
        : state.phase,
    };
  }
  if ("TossAmai" in action) {
    const sweepIn = state.phase === "AwaitingSweepToss";
    if (!sweepIn && state.phase !== "AwaitingExtractionToss") throw new Error("Wrong phase for toss.");
    const ticks = action.TossAmai.airtime_ticks;
    if (!Number.isInteger(ticks) || ticks < 1) throw new Error("Invalid amai airtime.");
    return { ...state, phase: sweepIn ? "SweepAirborne" : "ExtractionAirborne", ticksUntilCatch: ticks, lastFoul: null };
  }
  if ("Extract" in action) {
    if (state.phase !== "ExtractionAirborne") throw new Error("Extraction is only allowed while amai is airborne.");
    const ids = action.Extract.vana_ids;
    if (ids.length === 0) throw new Error("Choose at least one vana to scoop.");
    if (!unique(ids)) throw new Error("A vana cannot be selected twice.");
    if (ids.some((id) => !state.vana.some((item) => item.id === id && item.location === "Pit"))) {
      throw new Error("Only vana in the pit can be scooped.");
    }
    const selected = new Set(ids);
    return {
      ...state,
      vana: state.vana.map((item) => selected.has(item.id) ? { ...item, location: "Held" } : item),
      pitCount: state.pitCount - ids.length,
      heldCount: state.heldCount + ids.length,
    };
  }
  if ("ReturnAndBank" in action) {
    if (state.phase !== "SweepAirborne") throw new Error("Sweep-in is only allowed while amai is airborne.");
    const ids = action.ReturnAndBank.banked_ids;
    if (ids.length === 0) throw new Error("Choose the vana to bank.");
    if (!unique(ids)) throw new Error("A vana cannot be selected twice.");
    if (ids.some((id) => !state.vana.some((item) => item.id === id && item.location === "Held"))) {
      throw new Error("Only extracted vana can be banked.");
    }
    return { ...state, pendingBankIds: ids };
  }
  if ("CatchAmai" in action) {
    if (state.phase === "ExtractionCatch") {
      if (!action.CatchAmai.caught) return foul(state, "MissedAmai");
      if (state.heldCount === 0) return foul(state, "EmptyExtraction");
      return { ...state, phase: "AwaitingSweepToss", lastFoul: null };
    }
    if (state.phase !== "SweepCatch") throw new Error("Amai is not ready to catch.");
    if (!action.CatchAmai.caught) return foul(state, "MissedAmai");
    if (state.pendingBankIds.length !== state.bankTarget) return foul(state, "WrongBankCount");
    const selected = new Set(state.pendingBankIds);
    const banked = state.pendingBankIds.length;
    const returned = state.heldCount - banked;
    const vana = state.vana.map((item) => item.location !== "Held"
      ? item
      : selected.has(item.id) ? { ...item, location: "Banked" as const } : { ...item, location: "Pit" as const });
    const pitCount = state.pitCount + returned;
    const bankedCount = state.bankedCount + banked;
    const next = {
      ...state, vana, pitCount, heldCount: 0, bankedCount, stageBankedCount: state.stageBankedCount + banked,
      pendingBankIds: [], lastFoul: null,
    };
    if (pitCount !== 0) return { ...next, phase: "AwaitingExtractionToss" };
    const completedStages = state.stage;
    if (state.stageLimit !== null && completedStages >= state.stageLimit) {
      return { ...next, phase: "SessionComplete", completedStages };
    }
    const stage = state.stage + 1;
    return {
      ...next,
      stage,
      phase: "AwaitingExtractionToss",
      vana: [
        ...vana,
        ...Array.from({ length: vanaCountForStage(state.startingVana, stage) }, (_, offset) => ({
          id: Math.max(-1, ...vana.map((item) => item.id)) + 1 + offset,
          location: "Pit" as const,
        })),
      ],
      pitCount: vanaCountForStage(state.startingVana, stage),
      heldCount: 0,
      bankedCount,
      stageBankedCount: 0,
      bankTarget: targetForStage(stage),
      completedStages,
    };
  }
  return state;
}
