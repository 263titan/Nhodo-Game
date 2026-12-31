import { describe, expect, it } from "vitest";
import {
  advanceTick,
  beginSweep,
  createGame,
  resolveCatch,
  sweepStone,
  tossStriker,
} from "../src/game/engine.ts";

describe("engine edge cases", () => {
  it("rejects sweep before begin sweep", () => {
    let s = createGame();
    s = tossStriker(s, 2);
    s = sweepStone(s, 0);
    expect(s.snapshot.sweptThisTurn).toBe(0);
    expect(s.snapshot.phase).toBe("StrikerAirborne");
  });

  it("insufficient sweep is a foul when caught", () => {
    let s = createGame();
    s = tossStriker(s, 1);
    s = beginSweep(s);
    s = advanceTick(s);
    s = resolveCatch(s, true);
    expect(s.snapshot.lastOutcome).toBe("FoulInsufficientSweep");
    expect(s.snapshot.activePlayer).toBe(2);
  });
});
