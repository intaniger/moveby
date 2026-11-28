# Task: EngineConfig decoder — serde → hand-rolled (protobuf evaluated, declined)

<!-- Scheduling state (status · prio · phase · deps · writes): .claude/tasks/_index.md (the board). -->
<!-- FULL measurements (footprint + wire + font + repeats): .claude/research/engineconfig-decoder-sizing-20260621.md -->

## Summary

Goal: shrink the engine's network footprint. The lever is the **config decoder's permanent WASM size**, not the config's wire bytes. Verified-in-code premise corrections: the decoder is **`serde_wasm_bindgen`, not `serde_json`** (`engine.rs:221`); the config is a **live JS object, never fetched** (studio builds it; `apps/resume` unwired). **Measured (built 2026-06-21):** dropping serde + serde-wasm-bindgen and hand-rolling the decoder shrinks the release `.wasm` **63,941 → 44,604 B brotli (−30%, −19.3 KB)**. (serde's true cost is **24.3 KB brotli**; the engine+validators floor is 39.7 KB and the hand-rolled decoder adds 4.9 KB — see **Outcome** for why the plan's earlier ~33 KB / −48% projection was optimistic.)

## Decision

Replace the serde decode with a **hand-rolled `js-sys` decoder** (`EngineConfig::decode(&JsValue) → EngineConfig`, `decode.rs`), de-serde the `contract.rs` structs, and **drop both serde crates**. Keeps the JS-object delivery (no producer/wire change). Result: **≈ −30% brotli WASM (−19.3 KB), zero deps** (Core Principle 1). **Do not add a protobuf library.**

## Why protobuf loses (measured — full tables in the research file)

| | now (serde) | hand-rolled (built) | protobuf lib |
|---|---|---|---|
| WASM, brotli | 63.9 KB | **44.6 KB** (−30%) | *not built* — adds a dep + a producer/bytes change (see below) |
| wire, 3,405 regular-repeat objs | JSON 3.4 KB | delta-varint **76 B** / compact-repeat **109 B** | 3.5 KB — *worse than JSON* |

- **Footprint:** removing serde saves **24.3 KB br**; the hand-rolled decoder costs **4.9 KB**, net **−19.3 KB (−30%)**. A protobuf *library* was **not built** — but it (a) adds a runtime dependency (against Core Principle 1) and (b) forces the producer to emit *bytes* (the studio builds a JS object today; the js-sys decoder reads that object unchanged). The case for hand-rolled is **zero-deps + no producer/wire change**, not a raw footprint edge (the earlier "protobuf costs more on footprint" claim was a probe artifact — never built, dropped).
- **Wire:** brotli erases binary's edge for geometry; for *regular* repeat objects flat protobuf is *worse* than JSON, and where binary helps (font float-UVs, jitter) a bespoke delta-varint beats it **4–45×**.
- Protobuf's one real edge = schema-driven structural fail-loud → folded into the decoder (**OQ1-B**).

## Implementation Plan

**K = 1** (OQ1 → B folds fail-loud into the decoder; no separate unknown-key phase).

- **Phase 1 — hand-rolled decoder + drop serde.** `EngineConfig::decode` (`decode.rs`) replaces `serde_wasm_bindgen::from_value` (`engine.rs:221`); reads each field via js-sys, **throwing a `JsError` (the failing key as the message) on a missing required field or wrong type** (OQ1-B); ignores extra keys. De-serde the `contract.rs` structs; drop both deps. Value validators unchanged. **Gate (as built):** native `cargo test` green (105, core/validators) + `cargo clippy` clean + **`wasm-pack test --node`** green (11 decoder tests: struct round-trip + defaults + fail-loud + end-to-end — `bun` can't load the bundler dist, so this is the gate, not a bun round-trip) + `.d.ts` signatures byte-identical + recorded `.wasm` brotli **44.6 KB** (the original ≤35 KB target was a mis-projection → propose **≤48 KB, pending Tiger ratification**) + a ≤3-line comprehension Q (deferred → debt **D**).

## Outcome (built + measured 2026-06-21)

Built `src/decode.rs` (hand-rolled js-sys decoder, parallel to `polyline.rs`), de-serde'd every `contract.rs` struct, dropped both serde crates. All gates green (above). `.d.ts` public signatures byte-identical (only the `new`/`Side` doc-comments changed — the allowed delta).

| brotli | bytes |
|---|---|
| serde build (before) | 63,941 |
| engine + validators floor (serde out, decoder stubbed) | 39,691 |
| **hand-rolled decoder (shipped)** | **44,604** |

→ **−30% (−19,337 B).** serde's true cost = 24.3 KB br; the decoder adds 4.9 KB. (All at wasm-pack's
default `wasm-opt -O`, isolating the decoder change. A SEPARATE, orthogonal build-flag change the same
session — `wasm-opt = ['-O2']`, `build-flags-diff-plan-20260613.md` 2026-06-21 addendum — then took the
shipped artifact to **44,213 br**; both clear the proposed ≤48 KB. Commit the two separately at Ship.)

**Deviations from the plan — surfaced for Tiger, not silently absorbed:**
1. **Win is −30%, not the projected −48%.** The projection's ~33 KB floor was a *stub* `new` that DCE'd ~6.6 KB of validators (only reachable via `from_parts`←`new`), and the +0.4 KB decoder probe under-measured the real 12-struct decoder (4.9 KB) by ~4.5 KB. **The decision is unchanged** (zero deps, no producer/wire change, real 19 KB win) — only the magnitude was optimistic. Lesson → `feedback_measure_full_impl_not_probe_for_footprint.md`.
2. **Size threshold ≤35 KB → propose ≤48 KB** (built 44.6). The gate's *intent* (serde removal meaningfully shrinks the binary) is met; the *number* was a bad prediction. **Pending Tiger ratification** (a fact I corrected autonomously; a pass-criterion I do not rewrite alone).
3. **Gate tool `bun` round-trip → `wasm-bindgen-test`.** bun can't wire the bundler-target dist (`__wbindgen_start` undefined — proven); `wasm-pack test --node` is canonical + working (new **dev-dep** `wasm-bindgen-test`, dev-only ⇒ off the shipped `.wasm`).
4. **Gate-persistence gap (durability):** `wasm-pack test --node` is new and NOT in turbo/the project test flow; `decode.rs` is **wasm-only** tested (native `cargo test` doesn't reach it), so a future `decode.rs`/`contract.rs` edit won't be auto-caught. → wire into the flow, or require on any boundary change. **Tiger's call.**
5. **`Cargo.lock` still lists serde** (transitive dev-dep of `wasm-bindgen-test`) — excluded from the release build (the −30% proves it); no shipped-`.wasm` cost.

## Non-goals

Textures (the larger ~98 KB asset, own path). A protobuf / any decode library. Re-encoding the config *wire* here — a binary wire helps only many repeat objects, which is OQ2/OQ4 and delivery-agnostic to the decoder.

## Open Questions

1. ✅ **RESOLVED (Tiger, 2026-06-21) → B "required + types".** The decoder throws on a missing required field or wrong type; ignores extra keys. A typo'd *required* key surfaces as missing → caught; only extra / optional-typo keys slip (acceptable — `EngineConfig` is machine-generated, not hand-authored). Drops serde's `deny_unknown_fields` net. Folds into Phase 1 ⇒ **K = 1**. Value validators unchanged. (Precedent: [[feedback-build-time-input-not-untrusted]].)
2. ✅ **RESOLVED (Tiger, 2026-06-21) → inline in the bundle.** When `apps/resume` is wired, the build emits the config as a JS object literal bundled + brotli'd with the app — no extra fetch/round-trip — and the **js-sys-object decoder reads it directly** (so the bytes decoder is *not* needed now). Pairs with OQ4: keep the inline config small by **not** expanding repeats.
3. ✅ **RESOLVED (Tiger, 2026-06-21) → `text-rendering` + `roadside-objects` are considered LANDED.** Their `contract.rs` config structs already exist, so the `EngineConfig` shape is **frozen** — write the decoder against the current `contract.rs` now; no wait, no rebase churn.
4. **(Forward pointer — not an OQ for this RFC) Engine-side scatter primitive.** The real fix for "lots of repeats" / a too-long config: carry a repeat *compact* (`{s, interval, count, …}`) + expand it in-engine (~109 B, readable) instead of a flat thousand-row list — Foundations §5 ("merge in data": a straight = 1 segment). A **future scenery/segments RFC**; pairs with OQ2's inline delivery to keep the bundled config small. Flagged so this decoder isn't over-built for a payload that should shrink at the source.

**OQ = ∅** (all resolved / reclassified 2026-06-21) → ready for **T3** (Tiger's explicit approve).

## References

| Topic | File |
|---|---|
| Full measurements (footprint · wire · font · repeats) | `.claude/research/engineconfig-decoder-sizing-20260621.md` |
| serde site · constructor · core | `engine.rs:221`, `:462` (`from_parts`) |
| `EngineConfig` + fail-loud §5 | `contract.rs:69`, `:52` (`deny_unknown_fields`) |
| varint primitive (bytes option) | `polyline.rs:17` (`read_varint`), `:32` (`zigzag`) |
| seam + fail-loud | Foundations §6, PRINCIPLES §7 |
| precedents | [[feedback-build-time-input-not-untrusted]], [[feedback-construction-time-config-over-builder]] |
