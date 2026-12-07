# llms-txt acceptance run — 2026-12-07

Evidence for the review of `llms-txt` Phase 2 (step 4 of the plan). Not a gate. The question: can a
fresh agent do the request's tasks from `docs/llms-full.txt` alone?

## The setup

- The agent ran in `/tmp/llms-acceptance`. Its only inputs: `llms-full.txt` (copied from the build
  of 2026-12-07, 84 347 B) and the installed package `@i7r.tech/moveby@0.0.0-dev` from the packed
  tarball of this branch (29 members, both agent files aboard). Reading the installed package's own
  files was allowed. No repository, no site, no web.
- The tasks are a **reconstruction**: the request letter of the YWC21 gacha project is not in this
  repository. Task 1 exercises authoring (`dynamic`/`out field`/`let`/`interpolate`/`WHEN`/`delta`);
  tasks 2–4 are the plan's corrected claims (the `-x^2` precedence, the pivot and the foot, the near
  cull and the foot sort); task 5 is the build; task 6 is a typed page. The road file was supplied in
  the prompt (as a request letter would supply its specifics).

## The judges

| Judge | Command | Result |
|---|---|---|
| `moveby build` | `npx moveby build scene.moveby road.json --out build` | exit 0 (`track.bin` 22 B, `scene.wasm` 12 445 B, `track.d.ts` 407 B) |
| `tsc` | `npx tsc --noEmit` (strict, DOM + ES2022, bundler resolution) | exit 0 |

Both re-run by the orchestrating session after the agent finished — same results.

## The answers (the agent's, verbatim in `/tmp/llms-acceptance/ANSWERS.md`)

1. **delta on the turn-on frame is 0** — the `WHEN` turns on at the first frame whose condition
   holds; the scene stores `time` there; the difference is 0. ✓ (correction 1 of the plan's Context)
2. **`-position^2` at 3 is 9** — the minus binds before `^`; `(-3)^2 = 9`; `-(position^2)` would be
   −9. ✓ (the corrected precedence)
3. **B's foot: `y = A_foot_y + A_height − B_height/2` = 0 m.** Right number for the task's numbers,
   with one imprecision: the agent folded the task's `origin_y = 1` into "`A_height`" and wrote that
   the pivot matters only while a card turns. The text's general rule is
   `foot_b.y = foot_a.y + origin_y_a·h_a·s_a − h_b·s_b/2`; the agent's form holds only at
   `origin_y_a = 1`. Candidate prose improvement: one worked example with `origin_y` between 0 and 1.
4. **The second card draws** (an image card drops whole when any corner dips inside 0.25 m; a corner
   at 0.2 m drops the first card) and **the sort key is the camera depth of the foot**. ✓
   (corrections 2 and 3)

## Findings

1. **The text carries no `road.json` schema.** The supplied road file failed `ROAD_SCHEMA` twice
   (a `version: 1` field is required; `fields` is an object `{ tiles, along }`, not an array). The
   agent read the fault lines and fixed both — the build's fail-loud diagnostics did their job — but
   an agent with no schema and no site needs those two attempts. The site's `/reference/road-file/`
   page holds the schema; the index links there. A future row could add a minimal road-file example
   to the full text's build section.
2. The pivot nuance of answer 3 above.
3. Everything else held: a fresh agent authored a compiling scene (the exact `let`/`WHEN`/curve
   syntax, checked against the shipped compiler's grammar), wired a strict-tsc page
   (`loadTrack` → `createScene<SceneDynamic>` → `scene.draw` in a rAF loop), and answered the
   corrected claims correctly — with `llms-full.txt` as its only documentation.
