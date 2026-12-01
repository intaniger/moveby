# Design notes

Facts the engine's source comments carried, moved out of the shipped code (decision 7: no spec
references there). The RFCs, contracts, reviews and measurements that decided them live in the
engine's source tree, not in this package.

## A scale of 0 is a legal, deliberate author

An object's `scale` of 0 hides the object. The validation rejects a negative or non-finite scale
only; the emit path skips a 0-scale card instead of drawing a degenerate one, so an author who wants
an object hidden by default writes `scale = 0` directly rather than a workaround value (settled
2026-08-05). A label's `height` follows the same rule.

## The engine's `.wasm` is measured by brotli

The size that matters is the compression a page ships (brotli), never a convenient one: raw and gzip
disagree with it, and the build-flag verdicts flip with the metric. The sweep that fixed the recipe
ran on 2026-06-21 with the binaryen v117 that wasm-pack bundles: `wasm-opt -O2` ships a larger raw
module that brotli compresses better than the default, `opt-level = "z"` made the binary bigger,
`strip` broke the build, and `codegen-units = 1` was the one safe rustc lever. The measurement table
is recorded in the engine's source tree.

## Section citations

The engine's source comments cite its validation rules as `E1–E6` and `O1–O13`, and cite documents
as `§N`. The documents those sections belong to live in the engine's source tree.
