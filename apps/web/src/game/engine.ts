export type PlayerId = number;
export type Phase =
  | "AwaitingToss"
  | "StrikerAirborne"
  | "Sweeping"
  | "CatchWindow"
  | "Resolved";
export type StoneGroup = "PlayArea" | "Swept" | "Banked";

export interface Stone {
  id: number;
  group: StoneGroup;
  bankedBy: PlayerId | null;
  x: number;
  z: number;
}

export interface LogEntry {
  id: number;
  text: string;
}

export interface Rules {
  id: string;
  displayName: string;
  startingStones: number;
  minimumSweep: number;
  stageTargets: number[];
  maxStages: number | null;
  requireStrikerCatch: boolean;
}

export interface Snapshot {
  phase: Phase;
  stage: number;
  activePlayer: PlayerId;
  sweptThisTurn: number;
  ticksUntilCatchWindow: number;
  lastOutcome: string | null;
  sessionStatus: "InProgress" | "Completed";
}

export interface GameState {
  rules: Rules;
  players: { id: PlayerId; name: string }[];
  stones: Stone[];
  snapshot: Snapshot;
  log: LogEntry[];
  logSeq: number;
}

export const defaultRules: Rules = {
  id: "development-example",
  displayName: "Development example",
  startingStones: 12,
  minimumSweep: 1,
  stageTargets: [1, 2, 3],
  maxStages: null,
  requireStrikerCatch: true,
};

export function targetForStage(rules: Rules, stage: number): number {
  const idx = Math.max(0, stage - 1);
  return (
    rules.stageTargets[idx] ??
    rules.stageTargets[rules.stageTargets.length - 1] ??
    rules.minimumSweep
  );
}

function placeStones(n: number): Stone[] {
  const stones: Stone[] = [];
  for (let i = 0; i < n; i++) {
    const angle = (i / n) * Math.PI * 2;
    const r = 1.4 + (i % 3) * 0.35;
    stones.push({
      id: i,
      group: "PlayArea",
      bankedBy: null,
      x: Math.cos(angle) * r,
      z: Math.sin(angle) * r,
    });
  }
  return stones;
}

export function createGame(
  rules: Rules = defaultRules,
  players = [
    { id: 1, name: "Player 1" },
    { id: 2, name: "Player 2" },
  ],
): GameState {
  return {
    rules,
    players,
    stones: placeStones(rules.startingStones),
    snapshot: {
      phase: "AwaitingToss",
      stage: 1,
      activePlayer: players[0].id,
      sweptThisTurn: 0,
      ticksUntilCatchWindow: 0,
      lastOutcome: null,
      sessionStatus: "InProgress",
    },
    log: [{ id: 1, text: "Match ready. Toss the striker to begin." }],
    logSeq: 1,
  };
}

function clone(s: GameState): GameState {
  return JSON.parse(JSON.stringify(s)) as GameState;
}

function prependLog(s: GameState, text: string) {
  s.logSeq += 1;
  s.log.unshift({ id: s.logSeq, text });
  s.log = s.log.slice(0, 20);
}

function nextPlayer(s: GameState): PlayerId {
  const idx = s.players.findIndex((p) => p.id === s.snapshot.activePlayer);
  return s.players[(idx + 1) % s.players.length].id;
}

function resetTurnStones(s: GameState) {
  for (const stone of s.stones) {
    if (stone.group === "Swept") {
      stone.group = "PlayArea";
      stone.bankedBy = null;
    }
  }
}

function bankSwept(s: GameState) {
  for (const stone of s.stones) {
    if (stone.group === "Swept") {
      stone.group = "Banked";
      stone.bankedBy = s.snapshot.activePlayer;
    }
  }
}

export function tossStriker(state: GameState, airtimeTicks = 2): GameState {
  const s = clone(state);
  if (s.snapshot.sessionStatus !== "InProgress") {
    prependLog(s, "Session is complete.");
    return s;
  }
  if (s.snapshot.phase !== "AwaitingToss") {
    prependLog(s, "Toss is only allowed before a turn starts.");
    return s;
  }
  s.snapshot.phase = "StrikerAirborne";
  s.snapshot.ticksUntilCatchWindow = Math.max(1, Math.min(8, airtimeTicks));
  s.snapshot.sweptThisTurn = 0;
  prependLog(
    s,
    `Player ${s.snapshot.activePlayer} tossed the striker (${s.snapshot.ticksUntilCatchWindow} ticks).`,
  );
  return s;
}

export function beginSweep(state: GameState): GameState {
  const s = clone(state);
  if (s.snapshot.phase !== "StrikerAirborne") {
    prependLog(s, "Begin sweep while the striker is airborne.");
    return s;
  }
  s.snapshot.phase = "Sweeping";
  prependLog(s, "Sweeping window open. Select pebbles to sweep.");
  return s;
}

export function sweepStone(state: GameState, stoneId: number): GameState {
  const s = clone(state);
  if (s.snapshot.phase !== "Sweeping") {
    prependLog(s, "You can only sweep during the sweeping phase.");
    return s;
  }
  const stone = s.stones.find((st) => st.id === stoneId);
  if (stone?.group !== "PlayArea") {
    prependLog(s, "That pebble cannot be swept.");
    return s;
  }
  stone.group = "Swept";
  s.snapshot.sweptThisTurn += 1;
  prependLog(
    s,
    `Swept pebble ${stoneId}. Swept this turn: ${s.snapshot.sweptThisTurn}.`,
  );
  return s;
}

export function advanceTick(state: GameState): GameState {
  const s = clone(state);
  if (
    s.snapshot.phase !== "StrikerAirborne" &&
    s.snapshot.phase !== "Sweeping"
  ) {
    prependLog(s, "Ticks advance only while the striker is airborne.");
    return s;
  }
  if (s.snapshot.ticksUntilCatchWindow > 0)
    s.snapshot.ticksUntilCatchWindow -= 1;
  if (s.snapshot.ticksUntilCatchWindow === 0) {
    s.snapshot.phase = "CatchWindow";
    prependLog(s, "Catch window! Decide: catch or miss.");
  } else {
    prependLog(
      s,
      `Striker airborne... ${s.snapshot.ticksUntilCatchWindow} tick(s) left.`,
    );
  }
  return s;
}

export function resolveCatch(state: GameState, caught: boolean): GameState {
  const s = clone(state);
  if (s.snapshot.phase !== "CatchWindow") {
    prependLog(s, "Catch can only be resolved in the catch window.");
    return s;
  }
  const target = targetForStage(s.rules, s.snapshot.stage);
  const swept = s.snapshot.sweptThisTurn;
  if (!caught && s.rules.requireStrikerCatch) {
    resetTurnStones(s);
    s.snapshot.lastOutcome = "FoulMissedCatch";
    s.snapshot.phase = "AwaitingToss";
    s.snapshot.activePlayer = nextPlayer(s);
    s.snapshot.sweptThisTurn = 0;
    prependLog(s, "Foul: missed catch. Swept pebbles returned. Turn passes.");
    return s;
  }
  if (swept < target || swept < s.rules.minimumSweep) {
    resetTurnStones(s);
    s.snapshot.lastOutcome = "FoulInsufficientSweep";
    s.snapshot.phase = "AwaitingToss";
    s.snapshot.activePlayer = nextPlayer(s);
    s.snapshot.sweptThisTurn = 0;
    prependLog(s, "Foul: insufficient sweep. Pebbles returned. Turn passes.");
    return s;
  }
  bankSwept(s);
  s.snapshot.lastOutcome = "Success";
  const completedStage = s.snapshot.stage;
  const maxStages = s.rules.maxStages;
  const isComplete = maxStages !== null && completedStage >= maxStages;
  if (isComplete) {
    s.snapshot.sessionStatus = "Completed";
    s.snapshot.phase = "Resolved";
    prependLog(s, "Success! Pebbles banked. Session completed.");
  } else {
    s.snapshot.stage += 1;
    s.snapshot.phase = "AwaitingToss";
    s.snapshot.activePlayer = nextPlayer(s);
    s.snapshot.sweptThisTurn = 0;
    prependLog(s, "Success! Pebbles banked and stage advanced.");
  }
  return s;
}

export function bankedByPlayer(s: GameState, playerId: PlayerId): number {
  return s.stones.filter(
    (st) => st.group === "Banked" && st.bankedBy === playerId,
  ).length;
}
