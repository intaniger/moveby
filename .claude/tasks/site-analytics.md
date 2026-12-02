# Task: site-analytics — PostHog on `apps/site`, with a consent banner and a small event dictionary

<!-- Scheduling state (status · priority · phase · deps · writes): .claude/tasks/_library-extraction.md (the moveby extraction board), row 20. -->

## Status — latest (2026-12-02)

`in-progress:3`, with one Open Question reopened (OQ7). Tiger ordered the build on 2026-12-02 ("TAKE OFF CLEARANCE with an
EXECUTIVE ORDER … EVERY phases CONTINUOUSLY WITHOUT T5 gates interruption"). The plan had OQ = ∅, so R8 holds: T3 and T4 are
one event. Every comprehension question is deferred into the debt D (D62 for phase 1, D63 for phase 2, D64 for phase 3). The
order did not waive the test gate. It did not waive the E7 reopen trigger either. No commit. No deploy.

**Built.** Phase 1 and Phase 2 pass their test gates. Phase 3 passes its test gate for E2–E6. **E7 is not built.** Its reopen
trigger fired, so the plan stops there and returns OQ7 to Tiger. The plan cannot reach `implemented` until Tiger answers it.

**The reopen trigger, with numbers** (measured 2026-12-02, `posthog-js` `1.417.1`, brotli):

| Build | All built JS | The client, lazy |
|-------|-------------|------------------|
| Without E7 | 143,894 B | one chunk, 36,280 B |
| With E7 | 176,066 B (+32,172 B) | two chunks, 36,888 B and 36,325 B |

- The size rule of the trigger holds: +32,172 B is below the 36,280 B of the client without E7. It is 89 % of it.
- The second rule fails. With E7 the client loads `https://us-assets.i.posthog.com/static/1.417.1/web-vitals.js` at run time.
  It loads that script **before the visitor chooses**, so "0 requests before a choice" is no longer true. The bundler dropped none
  of the extensions: the whole extension bundle is in the second chunk.
- The code for E7 was written and measured, then taken out. `$web_vitals` is not on `/privacy/`.

**Where the build differs from the plan** (each one is a new fact for Tiger's line-by-line read):

1. The client loads with a dynamic `import()` inside `init`, not a static import. A page off the production origin never
   fetches it, and no page pays for it before the idle init. The plan said "static". Cost: `init` is asynchronous.
2. The buffer keeps the **first** 16 events and drops the later ones. The Decision said "loses the oldest", and the phase 1 test
   said "replays the first 16". The two lines disagreed. The build follows the test line, as the precedent does.
3. `advanced_disable_flags: true`. Without it, `init` asks PostHog for its remote config. With it, a visitor who has not chosen
   causes no request, no cookie and no stored key (proved, below).
4. `createAnalytics` takes an optional `context` function. A buffered `$pageview` keeps the URL of the page it was for, and not
   the URL of the page where the visitor chose.
5. E6 is sent from a timer, and only when the code changes. The frame loop calls `report()` again in every frame once `draw`
   throws, so a send inside `report()` would send one event per frame.
6. The proof of the three states is a standing part of `check`, not a one-time hand edit. `check` serves
   `https://moveby.i7r.tech` from `build/` with DevTools `Fetch` answers, so the gate opens for real with no source edit. Every
   request to a PostHog host is answered in the check and never leaves the machine.
7. The standing step `checkGateClosed` fails if a page on `127.0.0.1` shows the banner or the "Privacy choices" button. This is
   the gate's test: the plan's request counter alone cannot see an open gate, because an undecided visitor sends nothing.
8. The banner sits in the page flow under the top bar, and not over the page. Cost: it appears after the idle init (up to 4 s
   after load), and it pushes the page down once, for a first-time visitor only. The home page's hero moves with it. Option
   not taken: a fixed bar at the bottom. It would cause no shift, and it would cover part of what the visitor reads.
9. After Accept then Reject, the cookie and the stored id go, but PostHog keeps two window-id keys in `sessionStorage` until
   the tab closes (`ph_<key>_window_id`, `ph_<key>_primary_window_exists`). The first form of `/privacy/` said a rejecting
   visitor keeps "nothing else". That was false for this path. The page now says it, and `check` names the two keys.

**Measured results.**

- Base: 65 pass, 5 fail (`showcase` ×2, `landing` ×3, all outside this plan); `check-types` 0 errors, 0 warnings; the three
  base `ok` lines; built JS 104,767 B brotli.
- Now (the last run of each command): 82 pass, 7 fail. The 7 are the 5 base failures and 2 more in `landing` ("the first three
  curve rows are …", "the formulas test bites"), which appeared when another session committed a change to the
  `tiger_teaching` sample (`5f14670`). No file of this plan is in them. `check-types` 0 errors, 0 warnings. Built JS
  143,733 B brotli. The rise over the base holds the client chunk (36,280 B) and the work of other rows.
- `check` (once, at the end, with no other `check` running): exit 0. It printed `analytics: 0 requests ok`, the four
  `consent:` lines, `consent: ok`, and the base `showcase`, `playground` and `no WebGL` lines. It ran several times during the
  build, because each phase added proofs to it. A run takes about 4 minutes.
- The three states, against the real client, on the production origin: before a choice, 0 requests, no cookie, no stored key.
  After Reject, 2 `$pageview` events with `distinct_id: $posthog_cookieless`, no cookie, and one stored key (the consent
  record). After Accept, 2 events with a device id and the PostHog cookie, and no `$opt_in` event. Each event keeps its own URL.
- **The gate bites.** With the gate opened by hand (`production: location.origin`), `check` failed: "the analytics gate is open
  off the production origin: the page shows privacy-open,consent". The request counter bites too: on the production origin, an
  accepted visitor made `noAnalyticsRequests` throw ("sent 1 request(s) to PostHog"). The source was restored after each run.
- **The test bites.** With the `code_copy` call out of `Code.svelte`, the build was green, and `analytics: every site event
  reaches the built JS` failed on `code_copy`. The first form of this test did not bite: it excluded the privacy chunk by a
  heading that `meta.ts` shares, so a shared chunk hid the name. It now excludes by a heading only `/privacy/` has.
- Real sends, in `check`, on the production origin with PostHog stubbed: `code_copy`, `install_copy`, `playground_layers` and
  `playground_variant` each arrive after Accept, with their own properties. A refused layer list sends nothing (the sky is
  the layer that every track lets go). **`playground_fault` (E6) was not observed at run time.** Its builder, the one-event
  rule and the frame-path guard are tested, and no test makes the playground fail.
- Before a choice, a leaving page (`pagehide`) sends no beacon and stores no PostHog key (cookie, `localStorage` and
  `sessionStorage` all read). After a choice, a leaving page sends one beacon (`$pageleave`). The beacon body is not decoded.
- Not done: no test presses the banner buttons with the keyboard. They are native `<button>` elements.

**Self-review** (`CODE_REVIEW.md` Part III, with `PRINCIPLES.md` §7, §8, §10, §18, §19, §20, §21, §25; the checklist is written for
the Rust renderer, so it applies here by analogy). Seam (§8): the core has no vendor and no DOM, and the thin file is the only
importer of `posthog-js`. Swallowed `catch` (§7): deliberate and written in Constraints, and `guard` turns analytics off after
a failure, so it does not retry. Command and query (§19): `status()` only reads, and `accept`, `reject` and `init` are commands
that return the new state. Names and comments (§18, §21): three comments were false or stale, and were fixed: `decided` said
"a choice is final" while a visitor can choose again, the top comment of `check.mts` did not list the new steps, and the note
of `checkGateClosed` said that a chunk "was never fetched", which nothing asserts. The 4000 ms
timeout has a comment now. Nothing was found in §10, §20 or §25 that is worth a change. The `check` code for the consent proof
is long (`checkConsent`, about 60 lines); it was left as one function because its two halves differ in what they assert.

**The diff of this plan** is `.claude/tasks/site-analytics.patch`: 18 files, against the tree as it was before the first edit.
Hunks of other rows are left out (`eyebrowBelow` in `meta.ts`, the benchmark link and the 8.33 ms figure in `+page.svelte`,
and the rest of `site.css`). The card `static/og/privacy.jpg` is binary and is not in it.

**Hazards found in the shared tree.** Row 19 builds in the same `apps/site` tree, and its `vite dev` shares `.svelte-kit/` with
every build. One `check` run failed on a stale build output (`Cannot read properties of undefined (reading 'data')`) and passed
after a fresh build. One build of mine failed on row 19's unfinished `benchmark/+page.svelte`. A build of the open-gate bite may
have been baked into `build/` by that row's own build. A fresh build followed each case. Row 19 also booked D60 and D61, so
this plan's questions are D62, D63 and D64.

---

## Summary

The site at `https://moveby.i7r.tech` has no measurement. We do not know which pages people read, whether they copy the
install command, or how often the playground fails for them. This plan adds PostHog to the site, in a new project, with
one pure core, one thin vendor file, a consent banner and a short event dictionary. It follows the PostHog integration
of interactive-resume. The accepted costs: a third-party client of about 37 kB brotli (the resume's measure, to measure
again here), a banner with its own page, and ad blockers that hide part of the audience. Web vitals can raise the
client size a lot (Architecture, "The cost of E7").

---

## Context

### What exists today

- The site is static. `adapter-static` prerenders every page (`apps/site/svelte.config.js:9-11`,
  `apps/site/src/routes/+layout.ts`). It runs no server code (docs-site, Requirements). Vercel serves it from
  `apps/site/build/` (`apps/site/.vercel/project.json`).
- Navigation after the first load is client-side (the SvelteKit router).
- The site has no analytics, no cookie, no banner and no `vercel.json`.
- Three interactions show intent:
  - The hero's copy button for the install command (`apps/site/src/routes/+page.svelte:26-34`).
  - The copy button of each code block (`apps/site/src/lib/Code.svelte:8-17`). Each block has a `name`.
  - The playground: a variant pick, the layer boxes, play and pause, and a fault report
    (`apps/site/src/lib/Playground.svelte:90-94`). The fault holds a `MovebyError` code, or `PLAYGROUND`.
- The playground runs on two pages: `/playground/`, and the home page in a compact form.

### The precedent

interactive-resume ships PostHog (`~/works/interactive-resume/apps/resume/src/lib/metrics/analytics.ts`). Its shape:

```
  +layout.svelte                       analytics.ts  (the only file that knows the vendor)
  ──────────────                       ────────────────────────────────────────────────
  onMount ─► requestIdleCallback ────► initAnalytics()    posthog.init(slim, no replay, no autocapture)
  afterNavigate ─────────────────────► capturePageview()  ─┐
  a click handler ───────────────────► captureDirect(e)   ─┼─► ready? ── yes ─► posthog.capture
                                                           │           └─ no ──► buffer (≤ 16), replayed at init
                                                           └─ never throws into the caller
```

Two lessons from that build are memory leaves:
- An event that a child emits in its own `onMount` runs before the parent's idle init. Buffer it. Do not drop it
  (`feedback_idle_init_drops_pre_ready_events.md`).
- A once-flag must live as long as the thing it dedupes. SvelteKit reuses a route component across navigations
  (`feedback_dedup_flag_scoped_to_reused_component.md`).

### Where the site differs from the precedent

- The resume captures on load with no banner. The site has a banner (OQ3 = c), so the site has a third visitor state:
  undecided.
- The site has a local Chrome check (`apps/site/scripts/check.mts`) that opens the production build on `127.0.0.1`.
  The resume has no such check. With no gate, every `check` run would send events to the live project.
- The site's audience is developers, and developers block trackers the most (`resume-analytics.md` §8). The site sends
  direct to PostHog (OQ2 = b), so the count is a lower bound.

---

## Decision

Tiger's answers, 2026-12-02:

- **Project (OQ1 = a).** A new PostHog project on the US cloud (`us.posthog.com`). The public key
  `phc_BjSfsjToLyDS6tdt4oY6jnWdYEPxu8sUw77URkv3uxNY` is committed in `analytics.ts`, as the resume commits its key. The
  host is `https://us.i.posthog.com`.
- **Ingest (OQ2 = b).** Direct to PostHog. No `vercel.json`, no proxy.
- **Consent (OQ3 = c).** `cookieless_mode: 'on_reject'` with a banner. A visitor who accepts gets cookies and local
  storage. A visitor who rejects is counted with no cookie and no local id. Tiger turns on cookieless mode in the
  project settings, or PostHog ignores every cookieless event (`@posthog/types` `posthog-config.d.ts:1944`).
- **Bundle (OQ4 = a).** `posthog-js/dist/module.slim`. No autocapture, no session replay, no surveys, no feature flags.
- **Gate (OQ5 = a).** The client initializes only when `location.origin` equals `ORIGIN` of `$lib/meta.ts`.
- **Events (OQ6).** E1–E6 of the dictionary below.
- **Web vitals (OQ7).** Open again. Tiger chose b (E7 ships, with the reopen trigger of Phase 3). The trigger fired (Status).
- **Version (OQ8 = a).** `posthog-js` `1.417.1`, exact, the version the resume checked.
- **Events before the choice (OQ9 = a).** The core buffers at most 16 events while the visitor is undecided. It sends
  them after Accept or after Reject. The cost: a visitor who reads past 16 events loses every event after the 16th, and a replayed
  event carries its old timestamp.
- **The banner (OQ10 = a, i).** The banner and `/privacy/` are Phase 2 of this plan. A link in the top bar's note area,
  on every page, opens the choice again. The cost: a permanent link in the header, and a third phase.
- **The opt-in event (OQ11 = a).** Skipped: `opt_in_capturing({ captureEventName: false })`. The cost: no count of
  accepts, so the accept-to-reject ratio is unknown.

The code is a pure core, `apps/site/src/lib/analytics-core.ts`, and a thin `apps/site/src/lib/analytics.ts`. The thin
file is the only file that imports `posthog-js`. The core holds the origin gate, the consent state, the buffer and the
no-throw rule. The init runs at idle from `+layout.svelte`, as in the precedent.

---

## Architecture / Design

### The data path

```
   reader's browser (https://moveby.i7r.tech)
   ┌──────────────────────────────────────────────────────┐
   │ page ─► analytics.ts ─► posthog-js (slim)            │
   │             ▲                                        │
   │   consent banner (accept / reject)                   │
   └──────────────────────────────┬───────────────────────┘
                                  │ POST batch (direct)
                                  ▼
                       https://us.i.posthog.com  ──►  the site's PostHog project
```

### The consent states

```
   visitor state     our call                      what PostHog does                    what we send
   ─────────────     ───────────────────────────   ─────────────────────────────────    ────────────────────
   undecided         none                          nothing                              nothing; the core buffers ≤ 16
   accepted          opt_in_capturing(...)         cookie + localStorage id             events with a person id
   rejected          opt_out_capturing()           cookieless: no cookie, no id         events, hashed on the server
```

The `on_reject` rule is in `posthog-config.d.ts:1941-1942`: it "enable[s] cookieless mode only if the user rejects
cookies", and an accepting user gets "cookies and local storage as usual". The vendor's getter for the state is
`get_explicit_consent_status()` (`'granted' | 'denied' | 'pending'`, `posthog-js@1.417.1` `dist/module.d.ts:4695`).
The vendor stores the choice in `localStorage` by default (`posthog-config.d.ts:1417`). The site keeps no second copy.

The vendor build also treats an undecided visitor under `on_reject` as opted out (`dist/module.slim.js`, `isOptedOut`,
read 2026-12-02). The plan does not depend on that line. The core makes no `capture` call while the state is undecided.
Phase 2 proves the three states with the real client.

### Where the init runs

PostHog's SvelteKit page puts `posthog.init` in `src/routes/+layout.js`, behind `if (browser)` (Tier 2). That init runs
before the first paint. This plan uses the precedent's idle init in `+layout.svelte` `onMount` instead. The client
then stays off the first paint, and off the playground's WebGL start. The cost: an event can arrive before the init.
The pre-init buffer is therefore required, not optional.

### The seam

The module has two parts, so that the tests never load `posthog-js` or a DOM:

```
  analytics-core.ts  (pure)                         analytics.ts  (thin)
  ──────────────────────────                        ─────────────────────────────────
  createAnalytics({ origin, production,     ◄────── binds: origin = location.origin,
                    transport })                            production = ORIGIN ($lib/meta.ts),
    .init() .capture(e) .pageview()                         transport = posthog (module.slim)
    .accept() .reject() .status()
    gate · consent state · buffer ≤ 16 · no throw
```

The tests call `createAnalytics` with a fake transport and any origin. `PRINCIPLES.md` §8 asks for this split.

### The event dictionary

Every event carries the page path. `posthog.capture` adds `$current_url` and `$pathname` itself (Tier 3, the resume's
`analytics.ts`, `capturePageview` comment). No event carries free text, an error message or an input value.

| # | Event | Sent from | Properties | What it answers |
|---|-------|-----------|------------|-----------------|
| E1 | `$pageview`, `$pageleave` | `+layout.svelte` `afterNavigate`; `capture_pageleave: true` | — | which pages people read, and for how long |
| E2 | `install_copy` | the hero copy button (`+page.svelte`) | `outcome`: `copied` or `fallback` | how many visitors take the first step |
| E3 | `code_copy` | `Code.svelte` `copy()` | `block`: the block's `name`; `outcome` | which samples people use |
| E4 | `playground_variant` | the variant pick (`Playground.svelte`) | `variant`: the id | which tracks interest people |
| E5 | `playground_layers` | a layer box change | `layers`: the list | whether people explore the layer model |
| E6 | `playground_fault` | `report()` (`Playground.svelte:90`) | `code` only | how often the playground fails (`WEBGL_UNSUPPORTED` is the main case) |
| E7 | `$web_vitals` | PostHog's web-vitals extension | LCP, INP, CLS, FCP | page load quality |

E6 can fire during mount, before the idle init, and before any decision. The buffer holds it.

Not in the dictionary: real-user frame time. The playground's frame loop makes no allocation of its own (docs-site,
Non-functional). A per-frame measure needs a ring outside the loop, as the resume built (`rideMetrics.ts`). That is a
plan of its own.

### The cost of E7

In the `1.417.1` slim build, web vitals is an extension. It sits in `dist/extension-bundles.js`, which is about 43 kB
gzip on its own and holds every extension (measured 2026-12-02 with `gzip -c`, the resume's `node_modules`). The slim
client is about 43 kB gzip. The vitals code is a third file, `dist/web-vitals.js`, about 3.6 kB gzip for the soft-nav
flavor. The bundler can drop the extensions that the site does not name, and Phase 3 measures how much it drops. If it
drops little, E7 about doubles the client. The same slim bundle is what OQ4 (a) chose for its small size. So Phase 3
carries a reopen trigger (below). The vitals also need the project's web-vitals setting, which Tiger turns on in the
PostHog app (Tier 2, the web-vitals page).

### The consent banner

A banner needs a notice that the visitor can read. The banner links to a new `/privacy/` page. The page lists what is
collected and what is not, for each of the three states. Constraints on the banner:

- Accept and Reject have the same size, weight and reach. Reject is not a smaller link.
- The banner does not cover the playground canvas, and it does not block reading.
- A visitor can change the choice later. A link in the top bar's note area, on every page, opens the banner again.
- The banner is a Svelte component with no new dependency.

---

## Implementation Plan

Record the base before the first edit: `bun run --cwd apps/site test` (the count of pass and fail), the three `ok` lines
of `bun run --cwd apps/site check`, and the brotli size of `apps/site/build/_app/immutable/**/*.js`. This plan writes
nothing under `packages/`.

### Phase 1 — the pure core, the pin and the request counter

- `apps/site/package.json` + `apps/site/bun.lock`: `posthog-js` `1.417.1`, exact.
- New `apps/site/src/lib/analytics-core.ts` (pure): `createAnalytics({ origin, production, transport })`. It holds the
  gate of OQ5, the three consent states, a buffer of at most 16 events, and a no-throw rule. A failed `init` empties
  the buffer and makes every later call a no-op.
- New `apps/site/src/lib/analytics.ts` (thin): the one file that imports `posthog-js/dist/module.slim`. It binds the
  core to `location.origin`, `ORIGIN` and `posthog`, with the `init` options of the Decision.
- `apps/site/tests/analytics.test.mts`, and one more test in `tests/published.test.mts`.
- `apps/site/scripts/check.mts` turns on the DevTools `Network` domain and counts requests to `posthog.com` hosts.

**Test gate.** `bun run --cwd apps/site build && bun run --cwd apps/site test`. The base passes stay, the base
failures are the only failures, and these new tests pass:
- `analytics: no init off the production origin` — `createAnalytics` with a fake transport and origin
  `http://127.0.0.1:4173` makes no call to the transport. The same call with the production origin calls `init` once.
- `analytics: no capture while undecided` — events before `accept()` or `reject()` do not reach the transport.
- `analytics: accept calls opt_in_capturing, reject calls opt_out_capturing` — each once, then events flow.
- `analytics: the buffer replays in order, at most 16` — 20 events before the decision; the decision replays the first
  16, in order.
- `analytics: a failed init drops the buffer and every later capture` — the fake `init` throws; no capture reaches it,
  and no call throws.
- `published: posthog-js is one exact version` — the same rule as `@i7r.tech/moveby`.
Then `bun run --cwd apps/site check-types` reports 0 errors and 0 warnings. Then `bun run --cwd apps/site check` prints
its base `ok` lines and a new `analytics: 0 requests ok`.

**The gate bites.** Once, before the phase exits, open the gate by hand (make the core treat `127.0.0.1` as
production) and run `check` after Phase 2 exists, or load a page that calls `init`. The request counter must report the
requests and fail. Revert. Record both runs in the status.

**Comprehension gate.** One question, three lines or fewer, asked at the phase boundary.

### Phase 2 — the banner, the privacy page and the page views

- New `apps/site/src/lib/ConsentBanner.svelte`, mounted from `+layout.svelte`. It shows only when `status()` is
  `pending`, and only on the production origin.
- A link in the top bar's note area (`+layout.svelte`) that opens the banner again. It shows on every page.
- New route `apps/site/src/routes/privacy/+page.svelte`, an entry in `$lib/meta.ts`, a card in `static/og/`, a link in
  `$lib/nav.ts`. `tests/meta.test.mts` and `tests/links.test.mts` fail on a page with no entry or a dead link.
- `+layout.svelte`: the idle init in `onMount`, and `pageview()` in `afterNavigate`.
- The opt-in event: `opt_in_capturing({ captureEventName: false })`. At `1.417.1` the default is `$opt_in`, and the
  option `false` skips it (`dist/module.d.ts:4609`).

**Test gate.** `bun run --cwd apps/site build && bun run --cwd apps/site test`, with these new tests:
- `privacy: the page lists every event of the dictionary` — each name of E1–E7 that Tiger keeps is on `/privacy/`.
- The existing `meta` and `links` tests stay green with the new route.
Then `check-types` reports 0 errors and 0 warnings. Then `check` shows the banner on `/` at phone and desktop width,
with the Accept and Reject buttons the same size, and `analytics: 0 requests ok` still holds.

**The three states against the real client.** `check` opens the built site in Chrome with the gate opened by hand
(the same hand edit as Phase 1), blocks the requests to `us.i.posthog.com` with the DevTools `Fetch` domain, and
records what the page tries to send. Before a choice: 0 requests. After Reject: requests with no `$device_id` cookie and
no PostHog key in `localStorage` except the consent record. After Accept: requests with the cookie. Record the three
counts in the status. This is a one-time proof, not a standing test. Nothing reaches the live project.

**Comprehension gate.** One question, three lines or fewer, asked at the phase boundary.

### Phase 3 — the events

- The call sites: `+page.svelte` (E2), `Code.svelte` (E3), `Playground.svelte` (E4–E6).
- A pure builder for each event in `analytics-core.ts` (for example `faultEvent(error)`), so a test can read its
  properties. Each event name is spelled once, in its builder. No shared name table.
- E7: the extension import and `capture_performance: { web_vitals: true }` in the thin file. **Not built**: the reopen trigger fired, and OQ7 is open (Status).

**Test gate.** `bun run --cwd apps/site build && bun run --cwd apps/site test`, with these new tests:
- `analytics: faultEvent sends the code and never the message` — for a `MovebyError` and for a plain `Error`.
- `analytics: every site event reaches the built JS` — each name of E2–E6 is in `build/_app/immutable/`. A name is
  spelled only in its builder, so the name is in the build only if a call site imports the builder. `$pageview` and
  `$web_vitals` are not in this test, because `posthog-js` holds those strings itself.
Then `check-types` reports 0 errors and 0 warnings, and `check` prints its `ok` lines and `analytics: 0 requests ok`.

**The test bites.** Once, remove the `code_copy` call from `Code.svelte`, build, and run the test. It must fail on
`code_copy`. Revert. Record both runs in the status.

**The reopen trigger for E7.** Measure the brotli size of the built client without E7 and with E7. If E7 adds more than
the client without it (about a doubling), or if the extension loads a script from `us-assets.i.posthog.com` at runtime,
stop and return OQ7 to Tiger with the numbers. The resume's OQ1a has the same kind of trigger.

**Comprehension gate.** One question, three lines or fewer, asked at the phase boundary.

**After `approved` (R6), not a phase:** Tiger turns on cookieless mode and web vitals in the PostHog project, and
deploys. One live visit confirms that `$pageview` arrives in the project. This cannot run before the deploy, because the
gate blocks every other origin.

---

## Requirements

### Functional

- [x] A first-time visitor sees the banner. No event is sent before the visitor chooses. (`check`, `consent`)
- [x] After Accept, a visit sends `$pageview`, and a client-side navigation sends one more. After Reject, the same events
      go with no cookie and no stored id. (`check`, `consent`)
- [x] The choice is kept, and the banner does not show again on the next visit. A link on every page opens it again.
      (`check`, `consent`)
- [x] `/privacy/` lists what is collected, for each state.
- [ ] Each event of E2–E7 is sent from its call site, with only the listed properties. E2–E6 are done and tested. E7 waits for OQ7.
- [x] An event emitted before the idle init is kept and sent after the choice (at most 16), not lost.
- [x] `dev`, `preview`, `check` and the tests send no event. A Vercel preview URL sends none (OQ5 = a). (The gate is
      `origin === ORIGIN`; `checkGateClosed` and `analytics: 0 requests ok` test it. No Vercel preview URL was opened.)

### Non-functional

- [x] A failure of PostHog (blocked, offline, init throws) never throws into a page and never changes what it draws. (unit tests)
- [x] No capture runs inside a `requestAnimationFrame` callback. Every call site is a click, a change, a mount or a
      navigation handler. (`analytics: no capture runs on the playground's frame path`; E6 goes from a timer)
- [x] No event carries free text, an error message or an input value.
- [x] `posthog-js` is pinned to one exact version, as `@i7r.tech/moveby` is.
- [x] The brotli size that the client adds to the built JS is measured with and without E7, and written in the status.
- [ ] The banner adds no dependency, and its buttons work with the keyboard. No dependency: done. The buttons are native
      `<button>` elements, and no test presses them with the keyboard.
- [x] Root `bun run test` is unchanged. This plan writes nothing under `packages/`.

## Non-goals

- **No real-user frame timing.** It needs a ring outside the frame loop and its own review. A later plan can add it.
- **No session replay, surveys or feature flags.** Each one is an extra script and a privacy surface.
- **No proxy and no `vercel.json`** (OQ2 = b). A later plan can add a rewrite if the undercount matters.
- **No identify.** The site has no accounts. A visitor stays anonymous.
- **No count of accepts and rejects** (OQ11 = a). A later plan can send an opt-in event with a `choice` property.
- **No dashboards in this plan.** The insights are made in the PostHog app after the data arrives.
- **No change to the engine, the binding, `moveby-build` or the package.**
- **No deploy before `approved`** (R6).

## Open Questions

**OQ7 (reopened) — Do page-load numbers (E7) ship?** The vendor's web-vitals extension adds 32.2 kB brotli to the lazy client
(36.3 kB to about 68.6 kB, in two chunks). It also loads a script from `us-assets.i.posthog.com` at run time, **before a visitor
chooses**. Tiger owes one answer:

- **(a) Ship E7 as the vendor builds it.** Cost: the size above; a request to PostHog's asset host from a visitor who has not
  chosen, so `/privacy/` and the consent proof change (the proof says "0 requests before a choice" today); one more thing for
  a tracker blocker to hide.
- **(b) Do not ship E7.** Cost: no load-quality numbers. Nothing changes in the code: this is the state of the build now.
  **Recommendation.** Everything else in the plan stays true, and a later plan can measure load quality on its own terms.
- **(c) Measure the load numbers ourselves**, with a `PerformanceObserver` in the page, and send them as an event of our own.
  Cost: new code, a new review, and a plan of its own. No script from PostHog's asset host.

Tiger turns on web vitals in the PostHog project only if (a) is the answer. The project setting is not needed for (b) or (c).

## Constraints

- The site stays static, with no server code (`apps/site/svelte.config.js:9-11`; docs-site, Requirements).
- Every site dependency is one exact version (decisions 107, 112; `apps/site/tests/published.test.mts`).
- No write under `packages/` (docs-site, Non-goals). The site uses the published package as it is.
- Root `bun test` does not run the site's tests (`bunfig.toml` `[test] root`, decision 114).
- No capture in the frame path. The resume keeps its transport off the `requestAnimationFrame` stack
  (`resume-analytics.md` §5). The playground loop makes no allocation of its own (docs-site, Non-functional).
- Analytics never breaks a page. This is a deliberate exception to fail-loud (`PRINCIPLES.md` §7): analytics is not the
  product, and a blocked client is the normal case. The resume states the same rule (`analytics.ts`, `initAnalytics`).
- The `site` surface is held by rows 17, 18 and 19. This row waits for them, or for Tiger's override (`CLAUDE.md` §10,
  clearance rule). `+layout.svelte` and `+page.svelte` carry uncommitted edits of other rows.
- No commit and no deploy before `approved` (R6), unless Tiger orders it.

## References

| Topic | Source | Tier |
|-------|--------|------|
| The precedent: init, buffer, pageview, no-throw | `~/works/interactive-resume/apps/resume/src/lib/metrics/analytics.ts`; `apps/resume/src/routes/+layout.svelte:11-30` | 3 |
| The precedent's decisions (platform, consent, ad-blocker bias, 37.4 kB brotli) | `~/works/interactive-resume/.claude/tasks/resume-analytics.md` §8, OQ1a, OQ2 | 3 |
| Pre-init buffer; dedup scope | memory `feedback_idle_init_drops_pre_ready_events.md`, `feedback_dedup_flag_scoped_to_reused_component.md` | 3 |
| The banner lives in the consuming plan | memory `feedback_consumer_row_owns_its_engine_change.md` | 3 |
| SvelteKit setup (`+layout.js`, `if (browser)`) | https://posthog.com/docs/libraries/svelte (read 2026-12-02) | 2 |
| `persistence` values | https://posthog.com/docs/libraries/js/persistence (read 2026-12-02) | 2 |
| `cookieless_mode` `'always'` / `'on_reject'`, the project setting it needs | `@posthog/types@1.428.0` `dist/posthog-config.d.ts:2433-2446` (this site's `node_modules`; the plan first cited `1.404.1`, lines 1934-1946) | 1 |
| `opt_out_capturing_by_default`, `opt_out_capturing_persistence_type` (default `localStorage`) | same file, `:1816` (not used by the build) | 1 |
| `opt_in_capturing`, `opt_out_capturing`, `get_explicit_consent_status`, `$opt_in` default | `posthog-js@1.417.1` `dist/module.d.ts:4583-4695` | 1 |
| `isOptedOut` treats undecided + `on_reject` as opted out (read from minified code) | `posthog-js@1.417.1` `dist/module.slim.js`, read 2026-12-02 | 1 |
| Web vitals: `capture_performance.web_vitals`, the extension, the callbacks bundle | `posthog-config.d.ts:180-246`; `dist/extension-bundles.js`; `dist/web-vitals.d.ts` | 1 |
| Web vitals: `$web_vitals`, the project setting | https://posthog.com/docs/web-analytics/web-vitals (read 2026-12-02) | 2 |
| Bundle entry points; the default bundle lazy-loads extensions | https://posthog.com/docs/libraries/js (read 2026-12-02) | 2 |
| Free tier: 1,000,000 events and 5,000 recordings a month | https://posthog.com/pricing.md (read 2026-12-02) | 2 |
| The project region: US (`us.posthog.com`) | Tiger's screenshot, 2026-12-02 | 3 |
