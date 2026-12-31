import { describe, expect, it } from "vitest";
import {
  advanceTick,
  bankedByPlayer,
  beginSweep,
  createGame,
  resolveCatch,
  sweepStone,
  tossStriker,
} from "../src/game/engine.ts";

describe("Nhodo web game engine", () => {
  it("completes a successful turn and banks a pebble", () => {
    let s = createGame();
    s = tossStriker(s, 2);
    s = beginSweep(s);
    s = sweepStone(s, 0);
    s = advanceTick(s);
    s = advanceTick(s);
    expect(s.snapshot.phase).toBe("CatchWindow");
    s = resolveCatch(s, true);
    expect(s.snapshot.lastOutcome).toBe("Success");
    expect(bankedByPlayer(s, 1)).toBe(1);
    expect(s.snapshot.activePlayer).toBe(2);
    expect(s.snapshot.stage).toBe(2);
  });

  it("returns pebbles and passes turn on missed catch", () => {
    let s = createGame();
    s = tossStriker(s, 1);
    s = beginSweep(s);
    s = sweepStone(s, 0);
    s = advanceTick(s);
    s = resolveCatch(s, false);
    expect(s.snapshot.lastOutcome).toBe("FoulMissedCatch");
    expect(bankedByPlayer(s, 1)).toBe(0);
    expect(s.snapshot.activePlayer).toBe(2);
    expect(s.stones.find((x) => x.id === 0)?.group).toBe("PlayArea");
  });
});
