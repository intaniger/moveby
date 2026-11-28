---
artifact: review (abandoned)
subject: wasm-engine
date: 2026-06-07
reviewer: claude
status: abandoned
superseded_by: wasm-batch-review-20260608.md
---

# ABANDONED — merged into the consolidated batch review

This independent-mode track-C review of `packages/wasm-engine` (1 BLOCKING + 6 ADVISORY) has been
**folded into** [`wasm-batch-review-20260608.md`](./wasm-batch-review-20260608.md), the single
consolidated batch of findings + fixes for the package.

- Its **BLOCKING** varint-panic finding (old *Fix 3*) is the batch review's **Mode 2 / `①-b`** —
  the same fix, now **applied** on the working tree (`polyline.rs` `read_varint` + `*bytes.get(*i)?`;
  drafted in the diff-plan as `decode_varint`).
- Its six ADVISORY findings (old *Fix 1, 2, 4, 5, 6, 7*) live in the batch review's **Part B**,
  each status-annotated (LIVE / overlaps / appears-resolved) against the post-refactor source.

The original full text remains in git history (this file before this revision). Read the batch
review; do not act on this file.
