// The /benchmark/ page's data: one snapshot of a bench run, and the numbers the page derives from it. Read by the
// page and by tests/benchmark.test.mts, so every number on the page has one home (benchmark-page, row 19).
//
// The snapshot is written by the bench's analysis, not by hand:
//   bun .claude/research/frame-bench-20261202/analyze.mts run-20261202 --site apps/site/src/lib/benchmark.json
import snapshot from './benchmark.json';

export const bench = snapshot;

/// A time in milliseconds, as the home page's fact prints it: two decimals.
export const ms = (value: number) => value.toFixed(2);

/// A time the snapshot holds in milliseconds, as the benchmark page prints it: whole microseconds, with thousands
/// separators. The snapshot keeps three decimals of a millisecond, so the rounding drops nothing.
export const us = (valueMs: number) => Math.round(valueMs * 1000).toLocaleString('en');

/// A count with thousands separators, as the page prints it.
export const count = (value: number) => value.toLocaleString('en');

/// The numbers the page derives. Each one is a plain function of the snapshot.
export const derived = {
  /// The main thread left for the page's own code in one frame, after the library's p99.
  headroomMs: bench.budgetMs - bench.measures.cpu.p99,
  /// The whole frame's p99 as a share of the budget, in percent.
  wholeShare: Math.round((100 * bench.whole.library.p99) / bench.budgetMs),
  /// What the library adds to a frame that only clears the canvas: a difference of two medians.
  libraryAddsMs: bench.whole.library.p50 - bench.whole.clear.p50,
  /// What the median whole frame leaves free of the budget.
  freeMs: bench.budgetMs - bench.whole.library.p50,
  /// The frames each of the four page measures pooled: scenes × launches × frames per pass.
  frames: bench.scenes.length * bench.launches * bench.framesPerPass
};
