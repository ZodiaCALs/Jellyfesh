// The Fluid backdrop's motion as CSS animations (ADR-0039). The core gives each glow its path
// (jf_palette::FluidGlow): `dx = travel_x · cos(2π·t/P + phase_x)`, `dy = travel_y · sin(4π·t/P +
// phase_y)` and a scale of `1 + pulse · sin(2π·t/P + phase_y)`. An `alternate` animation from +A
// to −A over half a cycle, with sine easing, draws `A · cos(2π·u / cycle)`; a negative delay starts
// it at the glow's phase. So each glow takes three such animations (across, up and down, and its
// scale), which the compositor runs. Pure, so the unit tests can check the timing.

import type { FluidGlow } from './core/types';

/** The durations (half and quarter of the period) and the delays (ms, negative) of a glow. */
export interface FluidTiming {
  half: number;
  quarter: number;
  delayX: number;
  delayY: number;
  delayScale: number;
}

/** The fractional part of `x`, in 0 ≤ … < 1. */
function frac(x: number): number {
  return x - Math.floor(x);
}

export function fluidTiming(glow: FluidGlow): FluidTiming {
  const period = Math.max(1, glow.period_ms);
  const turn = 2 * Math.PI;
  // A sine is a cosine a quarter turn later.
  const sine = frac((glow.phase_y - Math.PI / 2) / turn);
  const round = (ms: number) => Math.round(ms * 1000) / 1000;
  return {
    half: round(period / 2),
    quarter: round(period / 4),
    delayX: round(-frac(glow.phase_x / turn) * period),
    delayY: round(-sine * (period / 2)),
    delayScale: round(-sine * period),
  };
}

/**
 * Where the animations put a glow `t` ms in, as the core's formula says it is (the test checks
 * the two agree): `A · cos(2π·(t − delay)/cycle)` for each.
 */
export function fluidAt(glow: FluidGlow, t: number): { dx: number; dy: number; scale: number } {
  const timing = fluidTiming(glow);
  const period = Math.max(1, glow.period_ms);
  const wave = (cycle: number, delay: number) => Math.cos((2 * Math.PI * (t - delay)) / cycle);
  return {
    dx: glow.travel_x * wave(period, timing.delayX),
    dy: glow.travel_y * wave(period / 2, timing.delayY),
    scale: 1 + glow.pulse * wave(period, timing.delayScale),
  };
}
