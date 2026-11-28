---
artifact: diff-plan (abandoned)
subject: from-polyline-hardening
date: 2026-06-07
source_review: adjustable-dash-claude-20260607.md
status: abandoned
superseded_by: wasm-batch-review-20260608.md
applied_via: wasm-batch-diff-plan-20260608.md   # where this plan's fixes actually landed — APPLIED 2026-06-08
governance: new RFC per CODE_REVIEW.md I.2g (out-of-diff for adjustable-dash)
---

# ABANDONED — folded into the batch review, then reconciled + APPLIED via the diff-plan

This `settle` diff-plan for hardening `Engine::from_polyline` was **folded into**
[`wasm-batch-review-20260608.md`](./wasm-batch-review-20260608.md) (the consolidated track-C batch),
which was then reconciled with track-T and **settled** into
[`wasm-batch-diff-plan-20260608.md`](./wasm-batch-diff-plan-20260608.md) — **the live record. All of
this plan's content is now APPLIED there** (working tree, 2026-06-08; gate green 22/22).

- **Mode 1 / `①-a`** (`from_polyline → Result<Engine, JsError>`) and **`①-c`** (JS caller `try/catch`):
  **APPLIED** (were OPEN when this file was written; ruled `fix` by Tiger, R1).
- **Mode 2 / `①-b`** (make `decode` total): **APPLIED** as `read_varint` (`polyline.rs:17`).
- Its tests (truncated-varint guard, `encoded_to_segments_empty_input_yields_no_segments`,
  `empty_segment_list_yields_empty_table`): **APPLIED** in `tests/`.

The original full text remains in git history. Read the diff-plan; do not act on this file.
