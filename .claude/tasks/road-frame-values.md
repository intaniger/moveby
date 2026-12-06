# Task: Road-frame scene values — `s, lateral, elevation` place an object on the road; `x, y, z` keep the world

<!-- Scheduling state (status · priority · phase · deps · writes): the board, .claude/tasks/_library-extraction.md. This doc is prose only. -->

## Summary

A `.moveby` object places itself with `x, y, z, yaw, pitch, roll`. Today the engine reads those as
world coordinates, so an object that should sit beside the road needs extra maths the moment the
road curves or rises — and the scene cannot do that maths at all, because the module compiles
before the road exists. The camera, in contrast, already rides the road. The owner asked for both
frames in one scene: "sometimes the code need relative, but sometimes there are simply absolute"
(2026-12-06). This RFC gives each object the choice, with no new syntax and no new input: **the
position words name the frame.** An object that writes `s, lateral, elevation` rides the road
alignment; an object that writes `x, y, z` stays where it is in the world. The angles pair with the
position words: the road vocabulary turns from `heading`, the world vocabulary from `yaw`; `pitch`
and `roll` keep their names in both. The engine converts, because only the engine holds `C(s)`. The accepted cost: two
property vocabularies to teach, and every sample that meant "beside the road" while writing `x, y,
z` rewrites its properties.

---

## Context

### What exists today

Two placement paths share one vertex store (`layers/scenery.rs`, `layers/text.rs`):

| Path | Rows come from | Values | Foot point | Rest basis |
|---|---|---|---|---|
| **Road-frame** | the track file (`SCENERY`/`TEXT` sections) | constant: `s, lateral, elevation_m` | `C(s) + N(s)·lateral`, `y = C(s).y + elevation` | `Basis::road` — right `N(s)`, facing `T(s)` |
| **Placed** | the scene module (`Rows`, `loadTrack`) | per frame, the value block: `x, y, z, yaw, pitch, roll, …` | `(x, y, z)` — world | `Basis::WORLD` — right `+X`, facing `+Z` |

The scene language owns the placed path. `checkScene`
(`engine-binding/src/scene-module.ts:199-204`) names the properties an object takes: `x, y, z,
yaw, pitch, roll, scale, origin_x, origin_y` for an image; `x, y, z, yaw, height, alpha, color_r,
color_g, color_b` for a sign. The engine's placed pass reads the record and builds the card
directly in world space (`layers/scenery.rs:140-185`, `layers/text.rs:185-220`).

The module **cannot** know the road. The language compiles a scene on its own
(`guide/concepts.md`: "The language gives a call name no meaning"; the grammar takes any property
name — `moveby-lang.langium:75`, `ObjectProperty: name=ID`). The road arrives later, as bytes, at
`loadTrack`. The scene's only window onto the ride is the `position` input — one number. So a scene
author who wants "a tree 8 m right of the road, 30 m along it" on a curving road has no way to
compute the world position. The library makes them do it. Today they cannot.

The samples show the trap. `launch-night.moveby:2` and `chaos/scene.moveby:1-2` say it outright:

> x is the side (lateral), y is the height above the road (elevationM), z is the distance along the road (s).

The engine does not do that. Those comments hold only because both roads are one straight 300 m
segment from the origin, where world and road frame coincide. `switchbacks` is the mountain road
(`turn: ±60…120`, `rise: 3…6`) and its scene (`switchbacks/scene.moveby:9-31`) places every bush in
the **first 100 m straight** — the only stretch where world numbers still mean road numbers. No
object exists on the switchbacks themselves. That is the workaround this RFC removes.

The docs teach the coincidence, not the rule (`apps/site/src/routes/language/+page.svelte:126`):

> Objects use metres: +x is right, +y is up and +z is forward. The route starts at the origin and faces +z.

The camera already gets the road-relative rule (`+page.svelte:111-113`): `camera_x` is "the distance
of the camera to the side of the route", `camera_y` "its height above the road" — the engine seats
it at `C(position) + N(position)·camera_x`, `C(position).y + camera_y` (`core.rs:115-117`, decisions
25–27). One rule for the camera, another for the objects. That asymmetry is the defect.

The owner then asked for both frames, per scene: objects that ride the road, and objects that
simply sit in the world. Both must be writable, side by side.

### The rise-and-fall case, drawn

Side view — one object, `elevation = 0`, `s = z₂`, on a road that rises:

```
 world y
   ▲                                C(z₂).y = 8
   │                               ┄┄┄┄┄┄●┄┄┄┄┄┄   ← road surface
   │              C(z₁).y = 4   ┄┄┄┄┄●
   │                          ●                ╲
   │                C(0).y=0 ●                   ╲
   └────────────────────┬──────────────┬───────────╲────► s
                        z₁             z₂

  WORLD (x, y, z):     foot = (6, 0, z₂)            → the object floats 8 m UNDER the risen road
  ROAD (s, lateral,    foot = C(z₂) + N(z₂)·lateral, → the object rides the road: on the surface,
       elevation):      foot.y = C(z₂).y + elevation    at the road's own side offset
```

Top view of the same object on a road that has turned:

```
              N(z₂) ↑  ← the road's right vector there
                    │
   ─────────────────●──────── road at s = z₂ (heading T(z₂))
                    │
                    ●  ← foot = C(z₂) + N(z₂)·lateral

  WORLD:   the object sits at (6, z₂) — off the road, in the void, wherever the curve put it
  ROAD:    the object sits `lateral` metres from the centreline, wherever the road goes
```

### Where the interpretation must live

```
 scene.moveby ──(moveby-lang compile)──► scene.wasm
                                             │  $fill(position, …) writes out[]
                                             ▼
                                      out[]: tree.s, tree.lateral, tree.elevation, tree.yaw, …

 road.json ──(encode_track_bytes)──► track.bin ──► Engine: Core holds the sample table C(s)
                                                            │
                                   loadTrack(track, scene) ties the two together
                                                            │
                                   Track.draw: gather out[] → value block → commit
                                                            │
                                                            ▼
                                   scenery / text emit: the placed pass, per record
                                     ┌──────────────────────────────────────────┐
                                     │ x, y, z:           foot = (x, y, z)       │ ← today's path,
                                     │                    basis = world          │   kept as-is
                                     │ s, lateral, elev.: foot = C(s) + N(s)·lat │ ← the engine
                                     │                    foot.y = C(s).y + elev │   converts;
                                     │                    basis = road frame     │   nobody else can
                                     └──────────────────────────────────────────┘
```

The conversion can only live in the engine. The module compiles before the road exists. The binding
has no sample table. The engine owns `C(s)` (`core.rs:93-108`) and already runs the identical
formula for the road-frame path (`layers/scenery.rs:231-235`).

### The fallback the owner asked for

"When the road / route is not supplied … treat what returned from `.moveby` as absolute." Under the
vocabulary rule this needs no mode switch: `x, y, z` **always** means world, on every track. What is
missing is the roadless track itself. Today the wire decoder refuses a track with no ROUTE section
(`config_wire.rs:449`, `WireError::Route`), the encoder refuses an empty segment list
(`config_wire.rs:240-242`), and `road.schema.json` marks `route` required. So the plan adds one
track form: no ROUTE section. The camera then has nothing to ride — `seek` pins to 0 (the
"non-moving camera"), the road and field draw nothing, and the road vocabulary is refused, because
it has no road to name. A roadless scene writes only `x, y, z`.

---

## Decision

**The position words name the frame.** One rule, two vocabularies, per object:

| Writes | Gets | Angles |
|---|---|---|
| `s, lateral, elevation` | the **road frame**: foot `= C(s) + N(s)·lateral`, `foot.y = C(s).y + elevation` | **`heading`** `0` faces `T(s)`, `+` clockwise; `pitch`/`roll` `0` upright in world-up |
| `x, y, z` | the **world frame**: foot `= (x, y, z)` | **`yaw`** `0` faces `+Z`, `+` clockwise — exactly today; `pitch`/`roll` as today |

- `s` — metres along the road from its start. Past the track's end it clamps to the last sample,
  `sample()`'s own rule; the object still draws (decision 61).
- `lateral` — signed metres from the centreline, `+` right (the road-frame path's own word).
- `elevation` — metres above the road surface at `s` (snake_case, the `origin_x` / `color_r`
  precedent, decision 74).
- `heading` — the road vocabulary's turning word. The difference between a world `yaw` and a road
  one is exactly a heading offset — a facing measured from `T(s)` instead of `+Z` — so the road's
  own word names it (`TrackPoint.heading`, `route/track.rs:64`; ASAM OpenDRIVE orients a road
  object with `hdg`, `pitch`, `roll`). `pitch` and `roll` keep their names in both vocabularies: the
  words name the rotation type, and the record's frame sets which right and facing axes they turn
  about.
- **The road's rise and fall is not an angle.** It is the road's slope, and the frame carries it
  into the **position**: `foot.y = C(s).y + elevation`, measured vertically. An object climbs and
  descends with the road, no maths — that was the original pain, and the position solves it. The
  angles' zero is world-upright: `pitch = 0` stands vertical, `heading = 0` faces the road's planar
  direction. This is the engine's own convention, already: the camera's eye rides the surface while
  its forward stays in the XZ plane (`camera.rs:52-67`, "forward.y = 0 is LOAD-BEARING"), and the
  road-frame rows rest the same way (`Basis::road`, `layers/scenery.rs:365-374`). One rule for the
  camera, the track rows and the scene rows.
- The trade-off, named: "vertical" and "flush with the sloped road" differ by the slope angle, and
  the scene cannot know the slope — the module compiles before the road exists. So exactly one of
  the two can be the free rest. Vertical wins: trees, posts and signs are vertical. Flush-on-road
  art (a painted patch, a flat shadow) needs a different primitive — a ground decal — a future row,
  not a pitched billboard. OQ5 holds the alternative.
- One object, one vocabulary. A mix — `s` beside `x`, or `heading` beside `x, y, z`, or `yaw`
  beside `s, lateral, elevation` — is `SCENE_PROPERTY`, fail loud. The pairing is not style: the
  road frame needs the object's own `s`, so `heading` with a world position has no meaning, and the
  refusal catches it.
- The rest of the record is frame-independent: `scale`, `origin_x`, `origin_y`, `height`, `alpha`,
  the colour parts.
- The road vocabulary needs a route. A roadless track refuses it at build and at load
  (`SCENE_TRACK`, the track/scene-fit code, extended).
- `camera_x` / `camera_y` are unchanged (OQ1 asks whether to rename them).

The frame is a property of the **row**, not of the frame's values: `checkScene` reads it from the
leaf names once, `Rows` carries it to the engine at load, and the record stays 9 `f32`. Each
layer's placed pass branches on the row's frame — the world branch is today's code, untouched. The
engine converts the road rows, per frame, feeding the same `emit_card` / `emit_label` tails.

No language change. No new dynamic or using input. No new kind. The property names are ordinary
identifiers to the compiler (`moveby-lang.langium:75`); the library assigns their meaning in
`checkScene`, as it already does for `x` and `yaw`.

---

## Architecture / Design

**Chosen — the property names carry the frame.**

- **Developer-friendly:** the words document themselves. A reader sees `s = 180` and knows "along
  the road"; sees `z = 2000` and knows "far away in the world". No mode flag to remember, no hidden
  state, no page-level switch.
- **Intuitive:** `s`, `lateral`, `elevation` are the road's own words — the engine's road-frame path
  (`SceneryObject`), the production dialect (`cell(N) { s, lateral, elevationM, … }`), and ASAM
  OpenDRIVE's `s`/`t` road frame all use them. `x, y, z` keep the meaning every developer already
  brings. No word lies.
- **Simple:** one rule. No compiler change, no host-table change, no new input, no per-frame mode.
  The record layout, the wire form and the module contract stay as they are.
- **Both frames, side by side, per object** — the owner's requirement.
- **A bonus:** production scenes become portable. The showcase's `cell(N)` excerpts (refused today
  with `SCENE_KIND`) map to `image(asset)` by a property rename; their vocabulary is already this
  vocabulary.
- Cost: two property lists to teach; every sample that meant road while writing `x, y, z` rewrites
  its properties (mechanical — their comments already say the road words); `checkScene` and `Rows`
  grow the frame; the placed passes grow a branch.

**Naming the road angles.** The road vocabulary's turning word is `heading`; `pitch` and `roll`
keep their names in both vocabularies. Three reasons. First, the frame difference between a world
`yaw` and a road one is exactly a heading offset — a facing measured from `T(s)` instead of `+Z` —
so the road's own word for a direction names it (`TrackPoint.heading`, `route/track.rs:64`), and
ASAM OpenDRIVE orients road objects with `hdg`, `pitch`, `roll` in its `s`/`t` frame. Second,
navigation calls the attitude triple `heading, pitch, roll` while aviation calls it `yaw, pitch,
roll` — two coherent, standard triples, one per vocabulary, no invented words. Third, `pitch` and
`roll` name the rotation *type* (about the card's right axis, about its facing); which axes those
are is the record's frame, which its position words already name. The dangerous mixes stay
un-writable: `heading` beside `x, y, z` matches neither property list, and it has no meaning anyway
— the road frame needs the object's own `s`.

**Rejected — `turn`, `tilt`, `bank`, `road_*` as the road angle words.** `turn` is the road file's
own word, in degrees; the scene's angles are radians (decision 115) — one word would carry two
units in two files that sit beside each other. `tilt` and `bank` are vaguer than the standard
`pitch` and `roll` (which axis? which sign?), and they trade two standard triples for two invented
words. `road_yaw`, `road_pitch`, `road_roll` are explicit but put a prefix on the common case's
three zero lines. The full-set check already refuses every dangerous combination; the words do not
need to carry the frame alone.

**Rejected — a new language syntax (a `frame road` declaration).** Costs a moveby-lang change: the
compiler, a host-table version, the guide, and two readers. A scene-level switch still cannot mix a
roadside tree with a world-fixed mountain in one scene. A per-object switch as syntax degenerates
into the property names — which the language already has. Cost for no gain over the chosen rule.

**Rejected — an injected `dynamic` variable (the road's state as an input).** A dynamic input is
one number per frame. The road point it could carry is the camera's, `C(position)`. An object's own
`s` is computed inside the scene, so no injectable number can convert it — the conversion needs
`C(s)` for arbitrary `s`, and only the engine holds the sample table. What injection could still
buy later is camera-anchored world maths (a sun that trails the camera in world terms); that is a
separate small row, if a real need appears. Cost: it cannot solve the placement problem it was
proposed for.

**Rejected — one vocabulary plus a mode flag.** A `frame` property must be a number (`frame = 0`)
— cryptic — or a named constant, which needs a language change. A mandatory flag line on every
object is noise; an optional one loosens the exact-properties rule (decision 74's discipline). Cost:
noise or a language change, and the words still lie in one of the two modes.

**Rejected — `x, y, z` reinterpreted as road-relative (the first draft of this RFC), with the world
frame spelled `world_x, world_y, world_z`.** It makes the universally-cartesian words mean
something frame-specific — a lie to every developer's prior knowledge — and gives the common case
the short words while the vocabulary still has to be taught. The chosen pairing teaches one
vocabulary (the road words) and reuses knowledge everyone already has (the world words). The first
draft's implicit rule (roaded track ⇒ road-relative, no world escape on a roaded track) is also
gone: under the vocabulary rule nothing is implicit.

**A latent inconsistency, surfaced, not fixed here.** The road-frame path passes
`rotation_deg.to_radians()` un-negated (`layers/scenery.rs:288`); the placed path negates
(`-yaw`, `layers/scenery.rs:173`). So the two paths turn **opposite** ways for the same
"clockwise-positive" value: a road card at `+90°` faces `−N(s)` (its horizontal axis runs along
`T(s)` — `scenery_test.rs:534`), while a placed card at `+π/2` faces `+X` (decision 34,
`placed_test.rs:319-324`). Both doc comments say "clockwise". This RFC keeps the placed convention
(decisions 34, 115) for the road vocabulary and leaves the road-frame path byte-identical. Aligning
the road-frame path's sign is a separate row, if the owner wants it.

---

## Implementation Plan

Five phases. Each records the base first (test counts, golden digests, `.d.ts` hashes, `.wasm`
sizes), and each proves the JS surface: the `.d.ts` diff against base is exactly the intended
`Rows` change and nothing else.

### Phase 1 — the image vocabulary and the scenery road emit

1. `scene-module.ts`: two image property lists — `s, lateral, elevation, heading, pitch, roll,
   scale, origin_x, origin_y` (road) and `x, y, z, yaw, pitch, roll, scale, origin_x, origin_y`
   (world). An object's leaves must match one list exactly; a mix names both lists in the fault,
   including the `heading`/`yaw` pairings. The row's
   frame joins `SceneObject`. `Rows.image` gains the frame (`image(asset, world: boolean)`; the
   binding passes what the vocabulary said). `PlacedObject` gains `frame`; `decode.rs`'s studio
   literals default to road.
2. `layers/scenery.rs`'s placed loop branches on the row's frame. The world branch is today's code,
   untouched. The road branch: `let lp = core.sample(s);` then
   `foot = { x: lp.center.x + lp.right_x()·lateral, y: lp.center.y + elevation, z: lp.center.z +
   lp.right_z()·lateral }` — the road-frame twin's own formula (`:231-235`); `emit_card` gets
   `Basis::road(&lp)`; `pose.yaw` stays `-yaw` (ST1). Keep the cull and sort on the converted
   foot's `cz`.
3. Tests in `placed_test.rs`: an object on a curved fixture rides the centreline offset (foot =
   `C(s)+N(s)·lateral`, numbers derived from the track constants); an object on a rising fixture
   keeps its height above the surface; an `s` past the end clamps to the last sample; `heading
   +π/2` faces `N(s)` on a straight road; a world-frame object is byte-identical to the base (the
   control).
4. **Test gate:** `cargo test` ×3 flavors green with the named tests; `cargo clippy` 0 ×3;
   `lib-baseline-gate` green and **unblessed** (its fixtures hold road-frame rows only — a digest
   change here is a defect); root `bun test` green; `.d.ts` diff = the `Rows.image` signature.
5. **Comprehension gate:** a road-frame record with `s = 250` on a 200 m track, `elevation = 3` —
   which sample does the card's basis come from, and what is the foot's world `y`?

### Phase 2 — the text vocabulary and the label road emit

1. `scene-module.ts`: the two label lists (`s, lateral, elevation, heading, height, alpha, color_r,
   color_g, color_b` / `x, y, z, yaw, height, alpha, color_r, color_g, color_b`); the frame joins
   `SceneLabel`; `Rows.text` gains it; `PlacedLabel` gains it. A label has one angle word —
   `heading` or `yaw` — so the pairing is the whole angle story for signs.
2. `layers/text.rs`'s placed loop branches. The road branch: the same foot formula; the glyph row's
   right vector becomes the yaw-rotated `N(s)` — `cos(yaw)·N(s) − sin(yaw)·T(s)`, the world row's
   `(cos yaw, 0, −sin yaw)` with the basis substituted.
3. Tests in `text_test.rs`: the label twins of Phase 1 — a sign on a curved road sits at
   `C(s)+N(s)·lateral` with its row along the road's right; the elevation rides a rise; a
   world-frame label is byte-identical to the base.
4. **Test gate:** as Phase 1 (cargo ×3, clippy 0, baselines unblessed, root `bun test`, `.d.ts` diff
   = the `Rows.text` signature).
5. **Comprehension gate:** a road-frame label at `lateral = 0`, `s = 60` on a road that turned 90°
   left by `s = 40` — which way does its glyph row run before `heading`, and why not world `+X`?

### Phase 3 — the roadless track: wire and engine

1. `config_wire.rs`: a track with no ROUTE section decodes to a roadless config; LANES and FIELD
   sections on a roadless track are refused (no road to paint); `WireError::Route` retires or
   narrows to whatever still refuses. `RouteInput` gains the roadless form. `Core::new` builds one
   origin sample (`arc_length 0`, centre `(0,0,0)`, heading 0) and an explicit roadless flag;
   `seek` pins to 0; `camera_at` seats the camera at the origin plus its offsets, facing `+z`.
2. Each placed pass's road branch refuses on a roadless core: a road-frame row with no route is a
   construction-time refusal, fail loud, mapped to the extended `SCENE_TRACK` message (the
   track/scene fit — one home for that fault). The world branch draws as today.
3. Tests: a roadless track with world-frame rows draws at world `(x, y, z)`; `seek(50)` keeps the
   camera at the origin; a roadless track with LANES is refused; a roadless track with a road-frame
   row is refused with `SCENE_TRACK`; the roadless track still needs its atlas and font sections
   for the scene's rows.
4. **Test gate:** `cargo test` ×3, `test:wasm` ×3, clippy 0, root `bun test`, `.d.ts` diff = base
   (no new export in this phase).
5. **Comprehension gate:** a roadless track, the page calls `seek(50)` — where does the camera
   stand, and which vocabulary may its objects use?

### Phase 4 — the build side: a road without a route, and the build-time frame check

1. `road.schema.json`: `route` optional. `src/road.ts`: a missing `route` reads as roadless (a new
   rule with its code); `segments: []` stays refused (OQ2). `src/encode.ts` /
   `encode_track_bytes`: a roadless road writes no ROUTE section. `moveby build` gains the frame
   check: a scene with road-frame objects against a roadless road is a build-time fault with
   `file:line` (the `checkScene` twin — it now takes the road's shape).
2. Tests in `moveby-build`: a `road.json` without `route` builds a `track.bin` that loads and draws
   its scene's world objects; the reader's new refusal; the build-time vocabulary fault; the
   existing samples unchanged.
3. **Test gate:** `bun test` at root green, `moveby-build` tests green, both `tsc` legs green.
4. **Comprehension gate:** a `road.json` with no `route` key but with `lanes` — what does the
   reader say, and what does the build write?

### Phase 5 — docs, samples and the demonstration

1. The `/language` page: the objects section teaches both vocabularies — one table, the rule ("the
   position words name the frame"), the angle rule, and the roadless note. The camera bullet
   already says the road rule.
2. Every sample that meant road while writing `x, y, z` rewrites its properties:
   `quick-start`, `language/objects`, `launch-night`, `chaos`, `switchbacks`, the showcase
   variants. Mechanical — each comment already says the road words. A world-frame object joins one
   of them (a mountain or a far sign) so the docs show both frames in one scene.
3. The demonstration: one bush and one sign on a **risen, turned** stretch of `switchbacks` — the
   thing no sample could do before. A test pins the claim (the built sample's values, derived from
   the road's own constants). A `no-road` sample shows the roadless fallback.
4. `packages/moveby` docs where they name the coordinates.
5. **Test gate:** site `build` + `test` green, `check-types` 0; root `bun test` green; the Chrome
   `check` once, after all phases (the slow-check-once rule), with the new objects visible.
6. **Comprehension gate:** on `switchbacks`, a bush at `s = 180`, `elevation = 0`, where the road
   has risen 8 m — what is the bush's world `y`, and what was it before this RFC?

---

## Requirements

### Functional

- [ ] An image that writes `s, lateral, elevation` draws with foot `C(s)+N(s)·lateral`,
      `foot.y = C(s).y+elevation` — proven by a derived-numbers test on a curved and a rising fixture.
- [ ] A label with the road vocabulary sits at the same foot, its glyph row along the yaw-rotated
      `N(s)`.
- [ ] Road-vocabulary angles: `heading = 0` faces `T(s)`; `heading = +π/2` faces `N(s)`;
      `pitch`/`roll` measured from the road frame — a rotated-card corner test.
- [ ] On a rising fixture, an all-zero road-frame object stands vertical — its foot rides the
      surface (`foot.y = C(s).y`), its up is world-up, its facing is planar — a corner test.
- [ ] An object that writes `x, y, z` draws exactly as today — byte-identical control tests, per
      layer.
- [ ] A mixed-vocabulary object is refused (`SCENE_PROPERTY`, both lists named) — including
      `heading` beside `x, y, z` and `yaw` beside `s, lateral, elevation`.
- [ ] A road-frame `s` past the end clamps to the last sample; the object still draws.
- [ ] A track with no ROUTE section loads: camera pinned at the origin with its offsets, road and
      field draw nothing, world-frame rows draw, road-frame rows are refused (`SCENE_TRACK`).
- [ ] LANES or FIELD sections on a roadless track are refused, fail-loud, with a stable code.
- [ ] A `road.json` without `route` builds a loadable roadless `track.bin`; `moveby build` refuses
      road-vocabulary objects against it at build time, with `file:line`.
- [ ] `camera_x` / `camera_y` behave exactly as before (no test change beyond the base).
- [ ] The `/language` page, the samples and the package docs state both vocabularies and the rule.

### Non-functional

- [ ] Deterministic: a placed frame is a pure function of `(track, values, row frames)`; no clock,
      no iteration-order input (CP13).
- [ ] No new allocation in the frame path: `sample()` returns by value; the order `Vec` is
      pre-existing; the branch is per row, not per vertex.
- [ ] `lib-baseline-gate` digests unchanged — no bless (the fixtures hold no placed rows).
- [ ] The 60-frame GL golden unchanged (its track holds road-frame rows only).
- [ ] `.d.ts` diff against base = the `Rows.image` / `Rows.text` frame parameters, and nothing else.
- [ ] Straight-road world objects keep their frames bit-identical (the control tests prove it); the
      rewritten road samples move by ≤ 1 ulp (the sample-table interpolation, `route/sample.rs:39-52`).

---

## Non-goals

- **The road-frame path does not change.** `SceneryObject` / `RoadLabel` rows, their wire form and
  their bytes stay identical.
- **No language change.** No new syntax, no new reserved word, no host-table version, no new input.
  moveby-lang and ride's guide are untouched.
- **No per-scene mode.** The frame is per object, named by its properties. A scene-level switch is
  a rejected option, not deferred work.
- **No injected road state.** The camera-anchored world maths it could serve is a separate row, if
  a real need appears.
- **No extrapolation past the track's end.** The clamped last sample is the rule (OQ3 may reverse
  this).
- **No flush-on-road decal.** A pitched billboard cannot lie in a sloped road plane without the
  slope angle, which the scene cannot compute. That look is a future ground-decal primitive, not an
  angle convention (OQ5 names the trade-off).
- **No value-block, wire-record or record-count change.** 9 `f32` per row; `check_values` rules
  stay.
- **No publish, no pin move.** Publishing is the owner's act (R6). The site's pin move is a
  follow-on row, the `site-radians` precedent; the Phase 5 site prose may land ahead of the pin,
  marked as such.
- **The studio JS-object path keeps requiring a route.** The roadless form enters through the track
  bytes; `decode.rs` does not grow a roadless reader.
- **The production dialect is not ported.** The `cell(N)` excerpts could now map over; that is a
  follow-on, not this RFC.
- **The road-frame path's yaw sign is not aligned.** It is the surfaced inconsistency above; a
  separate row decides it.

---

## Open Questions

- **OQ1 — the camera fields' names.**
  - (a) Keep `camera_x` / `camera_y` (recommended). They are documented as the camera's seat on the
    route, they predate this RFC, and no scene changes. Cost: `x` in `camera_x` does not follow the
    vocabulary rule — one documented exception.
  - (b) Rename to `camera_lateral` / `camera_height`. Cost: every scene's two camera lines change;
    consistent vocabulary, no exception.
- **OQ2 — how is a roadless road written?**
  - (a) `road.json` omits `route`; `segments: []` stays refused; the track writes no ROUTE section
    (recommended — the wire's own rule, "an empty list is written as no section"). Cost: the schema
    moves `route` from required to optional, plus one reader rule.
  - (b) `route: { segments: [] }` becomes legal. Cost: a second byte form of one config and a new
    ROUTE version.
- **OQ3 — where does a road-frame `s` past the track's end sit?**
  - (a) Clamp to the last sample (recommended — `sample()`'s own rule, decision 61 preserved: the
    object still draws). Cost: an object moving past the end piles up at the road's end.
  - (b) Extrapolate the end heading and elevation — the road "continues". Cost: new maths outside
    the tested sample seam, and a fictional road.
- **OQ4 — the road angles' names** (the owner asked for a name, 2026-12-06; this is the proposal).
  - (a) `heading`, with `pitch` and `roll` shared between the vocabularies (recommended). The road's
    own word; ASAM OpenDRIVE's object orientation; two standard triples — `heading, pitch, roll`
    and `yaw, pitch, roll`. Cost: `pitch` and `roll` do not self-mark their frame; the record's
    position words do.
  - (b) `heading, tilt, bank` — every angle word self-marks. Cost: two invented words, vaguer than
    the standard `pitch` and `roll`.
  - (c) `road_yaw, road_pitch, road_roll`. Cost: a prefix on the common case's three zero lines.
- **OQ5 — the angles' rest on a slope** (the owner asked "the road can be rise or fall which is not
  heading?", 2026-12-06).
  - (a) World-upright (recommended — the engine's own convention: the camera's `forward.y = 0`
    while its eye rides the surface, `camera.rs:52-67`; the road-frame rows rest the same way).
    Trees, posts and signs stand vertical on a climb, and their feet ride the surface for free.
    Cost: "flush with the road" is not expressible as a pitched billboard on a slope — it needs the
    slope angle, which the scene cannot compute. That look is a future ground-decal primitive.
  - (b) Slope-following rest — the card leans with the road (`pitch = 0` aligned to the road plane).
    Cost: every vertical thing on a hill leans unless the author writes the slope angle, which the
    scene cannot compute; and the camera and the road-frame path rest differently today, so this
    changes them too — outside this RFC's byte-identical scope, a re-plan if chosen.

Resolved by the owner's message of 2026-12-06: both frames must be writable (the first draft's
implicit roaded-track rule and its "no world escape" question are dissolved).

---

## Constraints

- **Record the base before the first edit** — test counts, golden digests, `.d.ts` hashes, `.wasm`
  sizes (CLAUDE.md §10, "Record the base first").
- **Never bless `lib-baseline-gate` here.** Its fixtures hold road-frame rows only; a digest change
  is a defect (CLAUDE.md §10; `baseline_test.rs`).
- **Prove the JS surface:** the `.d.ts` diff is exactly the intended `Rows` change (CLAUDE.md §10;
  `.claude/DO_AND_DONTS.md`).
- **Determinism:** no clock and no iteration order may enter the vertex path; the conversion is a
  pure function of `(track, values, row frames)` (PRINCIPLES §11, CP13; ENGINE_FOUNDATIONS §1–§2).
- **No layer reads another layer.** The conversion lives inside each layer's own placed pass; shared
  state stays in `core.rs` (CLAUDE.md §10, commitment 4).
- **Raw WASM + raw WebGL, no library** (commitment 1). **One crate** (commitment 4).
- **`test ✓` is never deferrable; T5 comprehension gates are the owner's** (CLAUDE.md §4.2 R2/R3).
- **Clearance:** the row parks on the in-flight holders (`projection`, `decode`, `build`, `site`
  are held by `implemented` rows); the owner's executive order overrides the park, the rows 3–13
  precedent (CLAUDE.md §10, the scheduling rule).
- **This prose follows ASD-STE100** (CLAUDE.md §5).

---

## Sub-tasks

### The two vocabularies (Phase 1, `scene-module.ts`)

```ts
const IMAGE_ROAD_PROPERTIES = ["s", "lateral", "elevation", "heading", "pitch", "roll", "scale", "origin_x", "origin_y"];
const IMAGE_WORLD_PROPERTIES = ["x", "y", "z", "yaw", "pitch", "roll", "scale", "origin_x", "origin_y"];
// readRows tries the road list first; a full match sets the row's frame, a partial match of either
// names both lists in the SCENE_PROPERTY fault — so heading-with-x/y/z and yaw-with-s/lateral/
// elevation are refused with both spellings in the message. The gather map is the same shape
// either way: the first three slots are the position triple, the fourth the turning angle,
// whatever their words.
```

### The branch, scenery (Phase 1)

```rust
// layers/scenery.rs, the placed loop — the row knows its frame:
let foot = match placed.frame {
    Frame::World => Vec3 { x, y, z },                                   // today's code, untouched
    Frame::Road => {
        let lp = core.sample(s_position);                               // the record's first slot
        Vec3 {
            x: lp.center.x + lp.right_x() * lateral,
            y: lp.center.y + elevation,
            z: lp.center.z + lp.right_z() * lateral,
        }
    }
};
// the basis follows the frame: Basis::WORLD stays; Basis::road(&lp) for road rows.
// The record's angle slot is the leaf `heading` (road) or `yaw` (world) — the same slot, and
// pose.yaw stays negated in both frames (ST1, decisions 34 and 115).
```

### The branch, text (Phase 2)

```rust
// layers/text.rs, the placed loop — the road branch's right vector:
let lp = core.sample(s_position);
let right = Vec3 {
    x: yaw.cos() * lp.right_x() - yaw.sin() * lp.tangent_x(),
    y: 0.0,
    z: yaw.cos() * lp.right_z() - yaw.sin() * lp.tangent_z(),
};
```

### The row's frame through the seam

```
checkScene (leaf names) → GatherPlan rows → loadTrack → Rows.image(asset, world) / Rows.text(text, world)
→ PlacedObject { asset, frame } / PlacedLabel { text, frame } → the placed emit's branch
```

The frame is read once, at load. It never crosses the seam per frame, and the value block's 9 slots
per row are unchanged.

---

## References

| Topic | File / URL |
|-------|-----------|
| The reference line `C(s)`, `N(s)`, `T(s)`; edges as `C(s) ± N(s)·halfWidth` | `.claude/ENGINE_FOUNDATIONS.md` §3 |
| The `(s, lateral)` model; `worldPos = C(s) + N(s)·lateral`; derive, never store | `.claude/ENGINE_FOUNDATIONS.md` §4 |
| Coordinate spaces; the M/V/P chain | `.claude/ENGINE_FOUNDATIONS.md` §1–§2 |
| The value block and the seam | `.claude/ENGINE_FOUNDATIONS.md` §6 |
| The placed world pass today | `packages/wasm-engine/src/layers/scenery.rs:140-185`, `:355-375`; `packages/wasm-engine/src/layers/text.rs:185-220` |
| The road-frame twin formula | `packages/wasm-engine/src/layers/scenery.rs:231-235`, `layers/text.rs:257-262` |
| `sample()` and the end clamp | `packages/wasm-engine/src/core.rs:93-108`; `route/sample.rs:39-66` |
| The property lists and `checkScene` | `packages/engine-binding/src/scene-module.ts:199-204`, `:251-270` |
| Property names are free identifiers — no language change | `~/works/ride/src/moveby-lang.langium:75` (`ObjectProperty: name=ID`); `~/works/ride/guide/concepts.md` ("the language gives a call name no meaning") |
| ROUTE required today | `packages/wasm-engine/src/config_wire.rs:389-458`; `packages/moveby-build/road.schema.json` |
| The road's own direction word, and OpenDRIVE's road-object orientation | `packages/wasm-engine/src/route/track.rs:64` (`TrackPoint.heading`); ASAM OpenDRIVE `hdg`/`pitch`/`roll` (Tier 2, via ENGINE_FOUNDATIONS §4's `s`/`t` frame) |
| The engine's planar-orientation convention (position rides the 3D road, angles stay world-up) | `packages/wasm-engine/src/camera.rs:52-67` ("forward.y = 0 is LOAD-BEARING"), `:84-92` (right vector "holds under hills"); `layers/scenery.rs:365-374` (`Basis::road`, planar from heading) |
| The camera's road-relative seat | `packages/wasm-engine/src/core.rs:115-117`; decisions 25–27 |
| The samples that already claim road-relative meaning | `apps/site/samples/showcase/launch-night/launch-night.moveby:2`; `apps/site/samples/showcase/chaos/scene.moveby:1-2`; `apps/site/samples/playground/switchbacks/{scene.moveby,road.json}` |
| The production dialect's road words | `apps/site/samples/showcase/curves/crossing.moveby` (`cell(N) { s, lateral, elevationM, … }`) |
| The docs' current wording | `apps/site/src/routes/language/+page.svelte:111-126` |
| Decisions 25–27, 34, 35, 36, 58, 59, 60, 61, 74, 75, 76, 77, 115 | `~/works/interactive-resume/docs/engine-library/10-decisions.md` |
| The yaw-sign inconsistency (surfaced) | `layers/scenery.rs:173` vs `:288`; `tests/scenery_test.rs:534`; `tests/placed_test.rs:319-324` |
| The owner's both-frames requirement (2026-12-06) | this session's log, `session_log_20261206_road_frame_values_rfc.md` |
