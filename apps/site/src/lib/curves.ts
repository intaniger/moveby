// The showcase's eight curves: one home for what the sampler runs and what a card says. Each curve is an
// excerpt of the production ride in `samples/showcase/curves/<id>.moveby`, with the text unchanged. The
// build samples the excerpt's compiled module (`scripts/curves.mts`) and writes `src/lib/generated/curves.json`.
// Three of the curves also have a row on the home page (`ROWS`, below), with a variant of their own that the
// build samples into `rows.json`.
// A card's prose holds no measured number: every number on a plot comes from that file.
//
// This file is read by Bun (the build and the tests) and by the page, so it imports nothing.

export interface CurveSeries {
  /// The key of this series in `curves.json`.
  name: string;
  /// The object of the excerpt, and its property, that the sampler reads.
  object: string;
  prop: string;
  /// A plotted value is the sampled value times `scale`: a roll in degrees plotted as turns.
  scale?: number;
}

/// A labelled point that the plot marks, found in the data: the first `count` local maxima, the largest value,
/// or the last one.
export interface CurveMark {
  series: string;
  kind: 'peaks' | 'max' | 'last';
  count?: number;
  digits: number;
  unit?: string;
}

export interface CurveDef {
  /// Also the excerpt's file name: `samples/showcase/curves/<id>.moveby`.
  id: string;
  title: string;
  prose: string;
  without: string;
  /// Where the text is in the production ride (the beats-corpus scenes).
  source: { file: string; line: number };
  /// The lines of the excerpt (1-based, both included) that the card shows, and a token that must be among them.
  show: [number, number];
  needle: string;
  /// The sampler's sweep. `position`: the rider moves from `from` to `to` metres with the clock at 0.
  /// `time`: the clock runs from `from` to `to` seconds, and the rider moves at `speed` metres per second.
  sweep: { axis: 'position' | 'time'; from: number; to: number; steps: number; speed?: number };
  series: CurveSeries[];
  plot: { mode: 'lines' | 'path'; xLabel: string; yLabel: string; marks: CurveMark[] };
}

export interface SampledCurve {
  /// The sweep's axis: metres of position, or seconds.
  x: number[];
  series: Record<string, number[]>;
}
/// `curves.json`: the sampled curves by id.
export type SampledCurves = Record<string, SampledCurve>;

export const CURVES: CurveDef[] = [
  {
    id: 'log_1',
    title: 'Gravity on a spring-driven clock',
    prose:
      'The fall uses real gravity, motion_projectile. Its clock is a spring, and the spring slows to a stop at a fixed time. The fall lasts exactly as long as the clock runs. The constant of the spring is chosen so that the log reaches the road at that moment, with no speed left. Change the constant, and the log either stops short of the road or goes through it.',
    without: 'a fixed-step physics loop, a separate easing tween, and a landing check tuned by hand',
    source: { file: '18.architecture.moveby', line: 591 },
    show: [17, 19],
    needle: 'motion_projectile(10, 0, spring(',
    sweep: { axis: 'position', from: 205, to: 225, steps: 400 },
    series: [
      { name: 'lateral', object: 'log_1', prop: 'lateral' },
      { name: 'elevationM', object: 'log_1', prop: 'elevationM' }
    ],
    plot: { mode: 'lines', xLabel: 'rider position (m)', yLabel: 'metres', marks: [{ series: 'elevationM', kind: 'last', digits: 3, unit: ' m' }] }
  },
  {
    id: 'chaos',
    title: 'Chaos you can reproduce',
    prose:
      'Three deploy boxes swerve across the road at "random" moments. The moment is a sum of sines of a seed. The same seed gives the same moment on every reload and at every frame rate, so every viewer sees the same chaos.',
    without: 'Math.random(), so each reload and each frame rate gives a different ride',
    source: { file: '12.chaos.moveby', line: 296 },
    show: [63, 64],
    needle: 'let swerve_at_random',
    sweep: { axis: 'position', from: 0, to: 90, steps: 400 },
    series: [
      { name: 'deploy_1', object: 'deploy_1', prop: 'lateral' },
      { name: 'deploy_2', object: 'deploy_2', prop: 'lateral' },
      { name: 'deploy_3', object: 'deploy_3', prop: 'lateral' }
    ],
    plot: { mode: 'lines', xLabel: 'rider position (m)', yLabel: 'lateral (m)', marks: [] }
  },
  {
    id: 'tiger_teaching',
    title: 'One hop, a damped bounce, then the drop',
    prose:
      'A projectile hop to a chosen height, then an exponential envelope times the absolute value of a sine, then a free drop that the plot cuts short. The bounces decay. The hop ends higher than the bounce starts, so the plot has a step at the seam.',
    without: 'a keyframe track with many hand-placed keys, which drift when the timing changes',
    source: { file: '6.TA-duty.taDuty.moveby', line: 228 },
    show: [46, 49],
    needle: 'let jump_game_right',
    sweep: { axis: 'position', from: 0, to: 56, steps: 560 },
    series: [{ name: 'elevationM', object: 'tiger_teaching', prop: 'elevationM' }],
    plot: { mode: 'lines', xLabel: 'rider position (m)', yLabel: 'elevationM', marks: [{ series: 'elevationM', kind: 'peaks', count: 4, digits: 1 }] }
  },
  {
    id: 'rust_lang',
    title: 'A logarithmic spiral, seen from above',
    prose:
      'The logo spirals out from its spot, dashes across, spirals in around the road, and then orbits just ahead of the rider. The plot shows the path across the road and along it. Gravity pulls it down at the same time, in a third property that the plot does not show.',
    without: 'polar-to-Cartesian code in the update loop, and a state machine for the phases',
    source: { file: '10.languages-selection.moveby', line: 121 },
    show: [18, 24],
    needle: 'motion_circling_s',
    sweep: { axis: 'position', from: 0, to: 75, steps: 900 },
    series: [
      { name: 'lateral', object: 'rust_lang', prop: 'lateral' },
      { name: 's', object: 'rust_lang', prop: 's' }
    ],
    plot: { mode: 'path', xLabel: 'lateral (m)', yLabel: 's along the road (m)', marks: [] }
  },
  {
    id: 'light',
    title: 'A double jump, chained at the apex',
    prose:
      'The first projectile rises to its apex. The second starts at that point with a fresh kick and rises further. These are two pure pieces joined by one if.',
    without: 'a jump counter, a grounded flag, and a velocity reset in an event handler',
    source: { file: '2.academy-objectives.moveby', line: 107 },
    show: [22, 25],
    needle: 'motion_projectile(16.4082, 20,',
    sweep: { axis: 'position', from: 20, to: 50, steps: 400 },
    series: [{ name: 'elevationM', object: 'light', prop: 'elevationM' }],
    plot: { mode: 'lines', xLabel: 'rider position (m)', yLabel: 'elevationM', marks: [{ series: 'elevationM', kind: 'max', digits: 1, unit: ' m' }] }
  },
  {
    id: 'parcel_1',
    title: 'Ask for the peak, get the launch speed',
    prose:
      'calc_projectile_v_to_peak_at turns a wanted peak into the launch speed. The parcel lobs across the road and tops out at the start height plus the height that the call asked for.',
    without: 'tuning an initial velocity by trial until the arc looks right',
    source: { file: '19.impact.moveby', line: 59 },
    show: [24, 26],
    needle: 'calc_projectile_v_to_peak_at(20)',
    sweep: { axis: 'position', from: 15, to: 40, steps: 400 },
    series: [{ name: 'elevationM', object: 'parcel_1', prop: 'elevationM' }],
    plot: { mode: 'lines', xLabel: 'rider position (m)', yLabel: 'elevationM', marks: [{ series: 'elevationM', kind: 'max', digits: 3, unit: ' m' }] }
  },
  {
    id: 'minutes_hand',
    title: 'Twelve turns on a spring',
    prose:
      'A clock hand spins many full turns on a spring. The noWobble spring settles it exactly on the end angle, so it stops on a whole turn. The road drives the spin: ride slower, and the clock runs slower.',
    without: 'a rotation tween, plus code that stops it on a whole turn',
    source: { file: '10.languages-selection.moveby', line: 221 },
    show: [26, 27],
    needle: '[noWobble]',
    sweep: { axis: 'position', from: 60, to: 320, steps: 400 },
    series: [{ name: 'rollDeg', object: 'minutes_hand', prop: 'rollDeg', scale: 1 / 360 }],
    plot: { mode: 'lines', xLabel: 'rider position (m)', yLabel: 'turns', marks: [{ series: 'rollDeg', kind: 'last', digits: 2, unit: ' turns' }] }
  },
  {
    id: 'crossing',
    title: 'Armed by the road, paced by the clock',
    prose:
      'Two groups start to cross when the rider is close. After that the crossing runs in seconds, not in metres: delta time is zero on the frame where the condition becomes true. This is the one form that depends on the frames before it.',
    without: 'an IntersectionObserver, a start-time variable, and cleanup when the reader scrolls back',
    source: { file: '3.beat-iii.moveby', line: 115 },
    show: [40, 43],
    needle: 'interpolate delta time',
    sweep: { axis: 'time', from: 0, to: 10, steps: 600, speed: 12 },
    series: [
      { name: 'men', object: 'men_crossing_the_road', prop: 'lateral' },
      { name: 'art', object: 'art_crossing_the_road', prop: 'lateral' }
    ],
    plot: { mode: 'lines', xLabel: 'time (s), riding at a fixed speed', yLabel: 'lateral (m)', marks: [] }
  }
];

/// The curve with this id. An id that no curve has is a fault, not an empty card.
export function curveOf(id: string): CurveDef {
  const def = CURVES.find((entry) => entry.id === id);
  if (!def) throw new Error(`no curve has the id "${id}"`);
  return def;
}

/// A curve of the home page that has a canvas of its own. It is a `CURVES` entry, written again in the library's
/// object dialect in `samples/showcase/<id>/` (landing-page Phase 5): x is the excerpt's `lateral`, y its
/// `elevationM`, z its `s`. The formulas do not change, and a test compares the numbers of the two files.
export interface RowDef {
  /// The id of the `CURVES` entry. It is also the folder of the variant and the variant's id.
  id: string;
  /// The lines of the variant's `scene.moveby` that the row shows (1-based, both included), and a token among them.
  show: [number, number];
  needle: string;
  /// The curve's series, read from the variant's own property names. A series is named by its property, so the plot
  /// says `x` where the code says `x`.
  series: CurveSeries[];
  /// The plot of the row: the curve's, with the series' names of this row.
  plot: CurveDef['plot'];
  /// One sweep of the canvas, from `sweep.from` to `sweep.to` of the curve, takes this many seconds.
  seconds: number;
}

export const ROWS: RowDef[] = [
  {
    id: 'log_1',
    show: [16, 18],
    needle: 'motion_projectile(10, 0, spring(',
    series: [
      { name: 'x', object: 'log_1', prop: 'x' },
      { name: 'y', object: 'log_1', prop: 'y' }
    ],
    plot: { mode: 'lines', xLabel: 'rider position (m)', yLabel: 'metres', marks: [{ series: 'y', kind: 'last', digits: 3, unit: ' m' }] },
    seconds: 6
  },
  {
    id: 'chaos',
    show: [43, 44],
    needle: 'let swerve_at_random',
    series: [
      { name: 'deploy_1', object: 'deploy_1', prop: 'x' },
      { name: 'deploy_2', object: 'deploy_2', prop: 'x' },
      { name: 'deploy_3', object: 'deploy_3', prop: 'x' }
    ],
    plot: { mode: 'lines', xLabel: 'rider position (m)', yLabel: 'x (m)', marks: [] },
    seconds: 10
  },
  {
    id: 'tiger_teaching',
    show: [39, 41],
    needle: 'let jump_game_right',
    series: [{ name: 'y', object: 'tiger_teaching', prop: 'y' }],
    plot: { mode: 'lines', xLabel: 'rider position (m)', yLabel: 'y', marks: [{ series: 'y', kind: 'peaks', count: 4, digits: 1 }] },
    seconds: 9
  }
];
