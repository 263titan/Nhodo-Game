import { describe, expect, it } from "vitest";
import { airtimeTicksFromDrag, amaiFlightDurationSeconds, sampleAmaiFlight, sampleAmaiTrajectory } from "./toss-physics";

describe("deterministic amai toss profile", () => {
  it("maps a stronger upward pull to a longer catch window", () => {
    expect(airtimeTicksFromDrag(0)).toBe(3);
    expect(airtimeTicksFromDrag(80)).toBe(7);
    expect(airtimeTicksFromDrag(500)).toBe(12);
  });
  it("clamps invalid input and produces a repeatable arc", () => {
    expect(airtimeTicksFromDrag(Number.NaN)).toBe(3);
    expect(sampleAmaiTrajectory(8)).toEqual(sampleAmaiTrajectory(8));
    expect(sampleAmaiTrajectory(8)).toHaveLength(17);
    expect(sampleAmaiTrajectory(8)[8].y).toBeGreaterThan(0);
  });
});

describe("amai flight timing", () => {
  it("keeps the visual flight clock aligned with the round tick duration", () => {
    expect(amaiFlightDurationSeconds(3)).toBe(1.26);
    expect(amaiFlightDurationSeconds(8)).toBe(3.36);
    expect(sampleAmaiFlight(8, 3.36)).toMatchObject({ progress: 1, y: 0, landingWeight: 1 });
  });

  it("rises, peaks, descends and cues the landing without changing the catch deadline", () => {
    const early = sampleAmaiFlight(8, 0.84);
    const apex = sampleAmaiFlight(8, 1.68);
    const late = sampleAmaiFlight(8, 2.94);
    expect(apex.y).toBeGreaterThan(early.y);
    expect(apex.y).toBeGreaterThan(late.y);
    expect(late.landingWeight).toBeGreaterThan(0);
    expect(late.landingWeight).toBeLessThan(1);
  });

  it("clamps invalid flight inputs to the minimum safe toss", () => {
    expect(sampleAmaiFlight(Number.NaN, 0).progress).toBe(0);
    expect(amaiFlightDurationSeconds(Number.NaN)).toBe(1.26);
  });
});
