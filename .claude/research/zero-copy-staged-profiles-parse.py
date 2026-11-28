#!/usr/bin/env python3
"""Reproducible parser for the four staged zero-copy DevTools traces.

Streams each gzipped Chrome trace line-by-line (traceEvents are one JSON object per
line; the leading `metadata` block is pretty-printed and skipped by the substring
pre-filter), extracts only the events we measure, and prints a compact JSON summary.

Metrics (all from the renderer main thread unless noted):
  - frames          : FireAnimationFrame (ph X) — `dur` wall µs, `tdur` thread-CPU µs.
                      tdur is the per-frame main-thread CPU cost ("time-per-frame").
  - gc              : MajorGC / MinorGC / V8.GC* (ph X) — dur, tdur, heap before/after.
  - heap            : UpdateCounters.jsHeapSizeUsed (on-heap only; EXTERNAL/EPT buffers
                      such as the per-frame Float32Array are invisible here).
  - drawframes      : DrawFrame (compositor) ts — presented-frame cadence.

CAVEAT baked into every number: cpuThrottling=20 ⇒ CPU durations are ~20× native.
Wall-clock timestamps and the vsync/frame budget are NOT scaled. Native CPU ≈ tdur/20.

Usage:  python3 zero-copy-staged-profiles-parse.py <trace.json.gz>
"""
import sys, gzip, json, statistics

WANT = ('FireAnimationFrame', 'MajorGC', 'MinorGC', '"V8.GC', 'BlinkGC',
        'UpdateCounters', 'DrawFrame')

def quant(xs, q):
    if not xs:
        return None
    s = sorted(xs)
    i = min(len(s) - 1, int(q * (len(s) - 1) + 0.5))
    return s[i]

def summarize_us(xs):
    """Summary of a list of microsecond durations, reported in ms (trace time)."""
    if not xs:
        return None
    return {
        'n': len(xs),
        'mean_ms': round(statistics.fmean(xs) / 1000, 3),
        'median_ms': round(statistics.median(xs) / 1000, 3),
        'p95_ms': round(quant(xs, 0.95) / 1000, 3),
        'p99_ms': round(quant(xs, 0.99) / 1000, 3),
        'max_ms': round(max(xs) / 1000, 3),
        'sum_ms': round(sum(xs) / 1000, 1),
    }

def main(path):
    frames = []          # (ts, dur_us, tdur_us)  main-thread rAF callback
    gc = {}              # name -> list of dict(ts,dur,tdur,before,after)
    heap = []            # (ts, jsHeapSizeUsed bytes)
    draw_ts = []         # compositor DrawFrame ts
    throttle = None

    op = gzip.open(path, 'rt', encoding='utf-8', errors='replace')
    # cpuThrottling lives in the metadata header — scan the first ~2 KB.
    head = op.read(2048)
    for tok in head.split(','):
        if 'cpuThrottling' in tok:
            try:
                throttle = int(tok.split(':')[1])
            except Exception:
                pass
    op.close()

    with gzip.open(path, 'rt', encoding='utf-8', errors='replace') as f:
        for line in f:
            if not any(w in line for w in WANT):
                continue
            s = line.strip().rstrip(',')
            if not s.startswith('{'):
                continue
            try:
                e = json.loads(s)
            except Exception:
                continue
            name = e.get('name')
            if name == 'FireAnimationFrame':
                frames.append((e['ts'], e.get('dur', 0), e.get('tdur', 0)))
            elif name == 'DrawFrame':
                draw_ts.append(e['ts'])
            elif name == 'UpdateCounters':
                d = e.get('args', {}).get('data', {})
                if 'jsHeapSizeUsed' in d:
                    heap.append((e['ts'], d['jsHeapSizeUsed']))
            elif name and (name in ('MajorGC', 'MinorGC') or name.startswith('V8.GC') or name.startswith('BlinkGC')):
                a = e.get('args', {})
                gc.setdefault(name, []).append({
                    'ts': e['ts'], 'dur': e.get('dur', 0), 'tdur': e.get('tdur', 0),
                    'before': a.get('usedHeapSizeBefore'), 'after': a.get('usedHeapSizeAfter'),
                })

    frames.sort()
    fts = [t for t, _, _ in frames]
    span_us = (fts[-1] - fts[0]) if len(fts) > 1 else 0
    span_s = span_us / 1e6
    n = len(frames)

    # inter-frame intervals (cadence) in ms
    intervals = [(fts[i + 1] - fts[i]) / 1000 for i in range(len(fts) - 1)]

    # GC roll-up
    gc_out = {}
    gc_total_tdur = 0
    for name, evs in gc.items():
        durs = [x['dur'] for x in evs]
        tdurs = [x['tdur'] for x in evs]
        gc_total_tdur += sum(tdurs)
        reclaimed = [(x['before'] - x['after']) for x in evs if x['before'] and x['after']]
        gc_out[name] = {
            'count': len(evs),
            'per_1k_frames': round(len(evs) / n * 1000, 3) if n else None,
            'dur_ms': summarize_us(durs),
            'tdur_ms': summarize_us(tdurs),
            'reclaimed_MB_total': round(sum(reclaimed) / 1e6, 2) if reclaimed else None,
        }

    # heap series
    heap.sort()
    hv = [v for _, v in heap]
    heap_out = None
    if len(hv) > 2:
        # robust slope: (last - first) / span — on-heap growth rate
        slope_kb_s = ((hv[-1] - hv[0]) / 1024) / span_s if span_s else None
        heap_out = {
            'samples': len(hv),
            'min_MB': round(min(hv) / 1e6, 2),
            'max_MB': round(max(hv) / 1e6, 2),
            'mean_MB': round(statistics.fmean(hv) / 1e6, 2),
            'first_MB': round(hv[0] / 1e6, 2),
            'last_MB': round(hv[-1] / 1e6, 2),
            'net_growth_KB_per_s': round(slope_kb_s, 2) if slope_kb_s is not None else None,
        }

    ft = [t for _, _, t in frames]   # tdur (thread CPU) per frame
    fd = [d for _, d, _ in frames]   # dur  (wall)        per frame

    out = {
        'file': path.split('/')[-1],
        'cpuThrottling': throttle,
        'trace_span_s': round(span_s, 2),
        'frames': n,
        'fps_mean': round(n / span_s, 2) if span_s else None,
        'frame_cpu_tdur_ms': summarize_us(ft),     # the "time-per-frame" metric (native ≈ /throttle)
        'frame_wall_dur_ms': summarize_us(fd),
        'frame_interval_ms': {
            'mean': round(statistics.fmean(intervals), 3) if intervals else None,
            'median': round(statistics.median(intervals), 3) if intervals else None,
            'p95': round(quant(intervals, 0.95), 3) if intervals else None,
            'p99': round(quant(intervals, 0.99), 3) if intervals else None,
            'max': round(max(intervals), 3) if intervals else None,
        },
        'gc': gc_out,
        'gc_total_cpu_ms': round(gc_total_tdur / 1000, 1),
        'gc_cpu_pct_of_frame_cpu': round(gc_total_tdur / sum(ft) * 100, 3) if ft and sum(ft) else None,
        'heap_on_heap': heap_out,
        'drawframes': len(draw_ts),
    }
    print(json.dumps(out, indent=2))

if __name__ == '__main__':
    main(sys.argv[1])
