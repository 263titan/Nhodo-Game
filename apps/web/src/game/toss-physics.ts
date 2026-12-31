export const MIN_AIRTIME_TICKS = 3;
export const MAX_AIRTIME_TICKS = 12;

/** Maps a vertical one-finger pull to a stable, replayable amai hang-time. */
export function airtimeTicksFromDrag(distancePx: number): number {
  if (!Number.isFinite(distancePx)) return MIN_AIRTIME_TICKS;
  const lift = Math.max(0, Math.min(180, distancePx));
  return Math.max(MIN_AIRTIME_TICKS, Math.min(MAX_AIRTIME_TICKS, Math.round(MIN_AIRTIME_TICKS + lift / 20)));
}

/** Deterministic ballistic preview in normalized board units. */
export function sampleAmaiTrajectory(airtimeTicks: number, samples = 17): Array<{ x: number; y: number; t: number }> {
  const ticks = Math.max(MIN_AIRTIME_TICKS, Math.min(MAX_AIRTIME_TICKS, Math.round(airtimeTicks)));
  const count = Math.max(2, Math.floor(samples));
  return Array.from({ length: count }, (_, index) => {
    const t = index / (count - 1);
    return { t, x: 0.18 * Math.sin(Math.PI * t), y: 4 * (t * (1 - t)) * (ticks / MAX_AIRTIME_TICKS) };
  });
}


/** Shared clock for the scene arc and the round engine's 420ms tick. */
export function amaiFlightDurationSeconds(airtimeTicks: number): number {
  const ticks = Number.isFinite(airtimeTicks)
    ? Math.max(MIN_AIRTIME_TICKS, Math.min(MAX_AIRTIME_TICKS, Math.round(airtimeTicks)))
    : MIN_AIRTIME_TICKS;
  return ticks * 0.42;
}

export type AmaiFlightSample = {
  x: number;
  y: number;
  progress: number;
  landingWeight: number;
};

/** Ballistic arc with a small, visible deceleration cue as the catch approaches. */
export function sampleAmaiFlight(airtimeTicks: number, elapsedSeconds: number): AmaiFlightSample {
  const duration = amaiFlightDurationSeconds(airtimeTicks);
  const progress = Number.isFinite(elapsedSeconds)
    ? Math.max(0, Math.min(1, elapsedSeconds / duration))
    : 0;
  const ticks = Number.isFinite(airtimeTicks)
    ? Math.max(MIN_AIRTIME_TICKS, Math.min(MAX_AIRTIME_TICKS, Math.round(airtimeTicks)))
    : MIN_AIRTIME_TICKS;
  const peakHeight = 0.95 + ticks * 0.12;
  const landingProgress = Math.max(0, Math.min(1, (progress - 0.78) / 0.22));
  const landingWeight = landingProgress * landingProgress * (3 - 2 * landingProgress);
  return {
    x: 0.24 * Math.sin(Math.PI * progress),
    y: peakHeight * 4 * progress * (1 - progress),
    progress,
    landingWeight,
  };
}
