# Engine plans — history

The plans in this list built `packages/wasm-engine` and `packages/engine-binding`. interactive-resume
wrote them. The comments in the engine cite them, so they were copied here on 2026-11-28, from
interactive-resume at commit `d1e54d6`. Each file is the committed text, unchanged.

This is history. Do not put these plans on `_library-extraction.md`. Their scheduling state was on the
board of interactive-resume (`.claude/tasks/_index.md` there). The **Status** column holds the status
on that board at the commit above. A status of `implemented` or `in-review` means that the review was
still open there.

| Plan | Status | What it built |
|------|--------|---------------|
| `curved-road.md` | approved | arcs in the sample table (`SegmentKind::Arc`) |
| `merge-straight-quads.md` | approved | one quad for a straight with a constant slope |
| `polyline-to-track.md` | approved | the GPS polyline → segments importer |
| `adjustable-dash.md` | approved | the dash cadence and `dash_anchor` |
| `depth-test.md` | approved | the depth buffer and `depth_ndc` |
| `hills.md` | approved | `slope` and the elevation channel |
| `slope-ramp.md` | approved | `slope_rate` (the quadratic elevation) |
| `encoded-elevation.md` | approved | `decode_elevation` |
| `roadside-field.md` | approved | the field layer |
| `zero-copy-vertex-upload.md` | approved | the reused `vbuf` and `fill_and_view` |
| `adjustable-lanes.md` | in-review | `LaneSpan`, the per-sample `half_width`, the taper |
| `roadside-objects.md` | in-review | the scenery layer |
| `scenery-object-rotation.md` | in-review | `rotation_deg` and the rotated emit |
| `object-far-cull.md` | in-review | `CULL_MAX_CZ` and `CULL_PAST_MARGIN_M` |
| `project-in-shader.md` | in-progress | the per-vertex projection moved to GLSL |
| `aspect-ratio-correction.md` | implemented | `set_aspect`; `ndc_x` divided by the aspect |
| `emit-hotpath-bounds.md` | implemented | the forward sample cursor; no per-frame field allocation |
| `engine-build-flavors.md` | implemented | the `studio` feature; `dist/` and `dist-core/` |
| `engine-config-wire.md` | implemented | `config_wire.rs` and `from_config_bytes` |
| `engine-text-wire.md` | implemented | the TEXT section of the track file |
| `config-wire-fields.md` | implemented | the FIELD section of the track file |
| `config-wire-rotation-origin.md` | implemented | the rotation origin on the wire |
| `engineconfig-decoder.md` | implemented | the hand-rolled `decode.rs` (no serde) |
| `expr-multiarg-functions.md` | implemented | the multi-argument functions `max`, `min`, `step`, `mix`, `clamp` in `expr.rs` |
| `expr-select-function.md` | implemented | `Instr::Select` |
| `lane-divider-type.md` | implemented | `DividerPattern`, the divider colour, the dash lengths |
| `quad-index-buffer.md` | implemented | `push_quad4!`; 4 corners per quad |
| `sky-cloud.md` | implemented | the sky pass |
| `text-rendering.md` | implemented | the text layer |
| `scenery-object-animation.md` | implemented | `spring.rs` |
| `scenery-animation-keyframes.md` | implemented | the keyframe chain |
| `scenery-idle-oscillation.md` | implemented | `eval_oscillation` |
| `scenery-rotation-origin.md` | implemented | `rotation_origin` |
| `scenery-shape-equation.md` | implemented | the `expr.rs` curve engine and `ShapeBinding` |
| `scenery-atlas-cells.md` | implemented | multi-cell sprites; the field atlas |

## Not copied: planned, never executed

The rule is Tiger's (2026-11-28): a plan that was never executed does not move. Their code is not in
this repository. Checked on 2026-11-28: `curvature_rate`, `SceneryRepeat`, `BranchSpec`, `ROAD_TILE_M`,
`glance_yaw`, and `with_yaw` have no match in `packages/*/src`.

| Plan | Status on that board | Note |
|------|----------------------|------|
| `static-track-buffer.md` | proposed | blocked on decision D1 |
| `batched-track-streaming.md` | proposed | blocked on decision D1 |
| `culling-strategy.md` | proposed | research only; no code |
| `render-hotpath-simd.md` | proposed (audit) | audit only; its build moved to `emit-hotpath-bounds` |
| `camera-turn-in.md` | proposed | closed by decision 53 |
| `camera-glance.md` | proposed | closed by decision 53 |
| `curvature-ramp.md` | proposed | not built |
| `scenery-repeat-primitive.md` | proposed | not built |
| `road-branching.md` | proposed | not built; its draft contract `engine-branching.v1.md` also stays |
| `road-texture.md` | proposed | not built |

These plans and that contract are still in interactive-resume, in `.claude/tasks/` and
`.claude/contracts/`.

## Other documents that stayed in interactive-resume

- `.claude/resources/` — the Tier-1 books (copyrighted) and personal files.
- `.claude/tasks/_index.md` — the feature board of interactive-resume. The surface legend and the
  clearance rule are now in `CLAUDE.md` §10.
- `.claude/beat-synthesis/`, `.claude/design-thinking/`, `.claude/prompts/`, `.claude/skills/beat-*`,
  `.claude/workflows/deep-research.js`, `.claude/settings*.json` — the app, the studio, and the harness.
- `docs/engine-library/` — the design record and the decision list (decision 54).
