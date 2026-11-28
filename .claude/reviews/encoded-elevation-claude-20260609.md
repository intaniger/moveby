---
reviewer: claude
subject: encoded-elevation (RFC changeset, committed 6e7ece4)
date: 2026-06-09
verdict: SHIP
paired_with: — (track-T waived, t_skip — Tier 1–2: external build-time producer + a decode addition, no core-engine impact)
---

# track-C review — `encoded-elevation`

**Verdict: SHIP** — zero findings. Headline: none; the changeset is clean across all five reviewed
files, both suites reproduced green, and every load-bearing correctness claim was reproduced
numerically.

## Scope

Files reviewed (the encoded-elevation RFC changeset, committed `6e7ece4`):

- `packages/wasm-engine/src/polyline.rs` — new `pub fn decode_elevation(&str) -> Vec<f32>` (after
  `decode`) + the rewritten `read_varint` doc-comment (build-time threat model).
- `packages/wasm-engine/tests/polyline_test.rs` — `CONFORMANCE_PROFILE`/`_STRING` consts, the
  test-only `encode_elevation` inverse, `assert_profile`, and 8 new `#[test]`s.
- `apps/web/scripts/encoded-elevation.mts` — the build-time elevation-channel producer
  (`encodeElevation`, pure `chunk`, batching `fetchElevations`, inline conformance self-check,
  `import.meta.main`-guarded `main`).
- `apps/web/tests/encoded-elevation.test.mts` — the 9-test producer suite (7 codec + 2 batching).
- Plus a **§8 cross-cutting** test-seam/coverage pass over both suites.

~260 LOC in scope (Rust src ~20 + Rust tests ~120 + TS producer ~75 + TS tests ~50). **Excluded** (not
subject / pre-landed): `apps/web/package.json`, `bun.lock`, the RFC/board `.md` docs, the `@googlemaps`
SDK `.d.ts` (read only as a contract reference), and all pre-existing landed `polyline`/`track`/`camera`
code. PDFs (`.claude/resources/{1,2,3}.pdf`) were available but **not needed** — no BLOCKING/borderline
candidate survived triage to require an adversarial book re-read.

## Methodology

Hybrid track-C (CODE_REVIEW.md Part I/II): 4 per-file reviewers (ownership-by-location) + 1 §8
cross-cutting agent → synthesizer; each reproduced its §7/§18/§20/§8 calls directly against source
(both suites re-run green). Part 0 calibration applied throughout — book sets severity/existence,
CLAUDE.md sets what-to-flag. **Track-T waived (`t_skip`, Tier 1–2).** Per the manufactured-thoroughness
guard (Part V), a clean curated changeset returns zero findings, not synthetic noise.

The two settled calibration decisions were **honored, not re-litigated**:
- The 5 catalogued `read_varint`/`zigzag`/accumulator panic/silent-garbage paths (workflow `w0ak2fl2y`)
  are **ADVISORY / not-hardened by decision** (build-time-baked input, no runtime user — RFC Threat
  model). Not re-raised as BLOCKING §7.
- Part IV idioms (tests-in-`tests/` as separate crates ⇒ `pub`-for-cross-crate; positional variant
  tuples; test-context panics exempt from §7) — not flagged.

## Findings

**None.** (Empty by honest result, not omission.)

| Principle | Reasoning | Proposed diff |
|---|---|---|
| — | — | — |

Load-bearing clears (all FROM SOURCE):
- `decode_elevation` is a faithful **§20 DRY** reuse of `read_varint`+`zigzag` (no re-spelled varint
  loop); **§11** deterministic; **§7** truncation→`None`→drop (`"?_" → [0.0]`, `"_" → []` traced
  by-byte); the rewritten `read_varint` comment is **§18/§21-honest** (claims build-time hygiene, names
  the unfixed pathological paths).
- The 8 Rust tests + 9 TS tests cover the **riskiest** codec behaviour (**§8**): conformance,
  round-trip, truncation, decimetre half-ULP, batching split+order. The conformance fixture
  `[0,4.4,4.4,2.0] ↔ "?wA?n@"` is **pinned on both languages**, and the encoder-pin / mirror-pin tests
  defeat a matched-inverse-bug that round-trip alone would miss — the cross-language contract made
  executable.
- The TS producer's pure seam (`encodeElevation`, `chunk`) is importable without firing fetch/key (the
  `import.meta.main` guard); batching `decode → chunk → concat` preserves 1:1 vertex alignment; fail-loud
  on non-OK / short-count chunk + conformance drift.

## Working-tree note (out of scope — NOT a finding)

The live working tree carries an **uncommitted** edit to `apps/web/scripts/encoded-elevation.mts` on top
of `6e7ece4` (a separate dev-convenience change, zero shipped-codec/contract impact): prettier reformat,
`ELEVATION_MAX_LOCATIONS` 512→**256**, and `main`'s `process.argv[2]` replaced by `atob(<hardcoded
base64 route>)`. If committed, three one-line cleanups (at commit time, not review findings):
1. The file doc-comment (L4-9, documents the `<encodedPolyline>` CLI usage) goes stale.
2. The `if (!polyline)` usage guard goes dead — `atob` of a non-empty literal is always truthy.
3. The `ELEVATION_MAX_LOCATIONS` comment still says "512 points … 512 decoded pairs fit" while the value
   is now 256 (§18/§21 stale comment).

## Fidelity ledger

No findings to attribute. All CLEAR decisions are **FROM SOURCE** (reproduced against the live tree, not
cache): Rust `cargo test --test polyline_test` 17/17 + TS `bun test` 9/9 both re-run; the conformance
fixture derived by hand both directions; truncation traced by-byte through `read_varint`'s
`bytes.get(*i)?` → `None`; the decimetre f32 round-trip error (<0.051 m near 8800 m) numerically
reproduced. The settled A–E recalibration and the Part IV do-not-flag idioms are **FROM CACHE** (CLAUDE.md
/ PRINCIPLES.calibrated.md / CODE_REVIEW.md Part IV) and were honored, not re-derived. The working-tree
`atob` observation is FROM SOURCE (`git show HEAD` vs `git diff HEAD` + reproduced `atob`-of-literal
truthiness).
