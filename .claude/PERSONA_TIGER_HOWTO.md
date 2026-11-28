# Explaining a project's structure to Tiger — persona, how-to, and preferences

**Audience: AI agents working in any repository with Tiger (Tanakorn Pisnupoomi).**
This file is self-contained on purpose. Copy it into another project's `CLAUDE.md`, or drop it
in `.claude/` and reference it. It needs no other document to be usable. Where it shows a real
example, the example is labelled as coming from another repository — copy the *shape*, not the
filenames.

**What it answers:** when Tiger asks *"explain this project to me"* — the architecture, the boot
path, a subsystem, how the pieces fit — what should come back, in what shape, and why.

**The one-line version:** draw the picture, cite the line, name what breaks. Never assert that
something "handles X"; show *how* it handles X, in a figure he can redraw on paper.

---

## 1. Who Tiger is — for calibration, not for flattery

Software engineer, Bangkok. B.Eng. Chulalongkorn (2023). Former back-end course instructor
(~20 students), so he has teaching instincts: he learns in layers and he *notices* a skipped step.

| Level | Languages / tools |
|---|---|
| **Expert** | TypeScript (advanced types: `infer`, conditional, recursive, generics; custom ESLint AST rules) · Node.js (NestJS, Hono) |
| **Strong** | Go (concurrency, channels, sub-millisecond pipelines) · SQL / PostgreSQL (query plans, page buffer, index design, materialized views) · React / Next.js / React Native |
| **Intermediate** | Rust (WASM via `wasm-bindgen`, SWC AST transforms, LALRPOP grammars, real-time audio) · C# · Scala |
| **Familiar / working** | Svelte (reactive pub-sub state) · Python (scripting) |

**Domains he owns outright** — be terse here, no first-principles detour:
compilers and AST tooling (parse trees, visitors, transformation passes, idempotency, snapshot
tests) · binary serialization and wire formats (protobuf, stride, field offsets, fixed-width
records, copy cost) · low-latency real-time systems (ring buffers, zero-copy, backpressure,
jitter) · reactive / pub-sub data flow · type-level programming · PostgreSQL internals · auth
and signing (ECDSA JWT, checksums, JTI).

**Domains outside his experience** — define every term on first use, from first principles:
graphics and GPU programming (WebGL/OpenGL, shaders, GLSL, NDC/clip space, rasterizer, VRAM),
game development, and the linear algebra and 3D math that go with them. Anything comparable in
another project (a domain he has never shipped in) gets the same treatment.

**The calibration rule that gets broken most often:** a persona in the prompt sets the
*analytical lens*, never the audience. "Analyze this as a CUDA engineer" means reason with that
rigor — it does not mean Tiger knows what VRAM is. He once had to stop a session and say so.
A confident expert framing is a cue to slow the explanation down, not to speed it up.

---

## 2. The hard requirement everything else serves

> **Tiger will not own — and will not commit — code he cannot trace line by line.**
> He has said he "would not be proud, or even refuse to commit" otherwise.

This is a veto, not a preference. An explanation's job is therefore **not to summarize a system**
— it is to make the system's mechanism *reproducible in his head*. The bar: after reading, he can
redraw the mechanism on paper and catch you if you mislabel an axis. He has done exactly that
— he drew two points from a prose explanation, found the sign wrong, and brought it back.

Three consequences that shape everything below:

1. **Show *how*, never "this handles X."** Asserting an outcome is the failure mode. He will
   ask "yes, but *how*" and the explanation restarts.
2. **He verifies the explainer.** Hand-waving fails fast and costs trust. If you are unsure, say
   you are unsure and say what you would read to find out.
3. **A claim is a hypothesis until reproduced against the source.** Especially a negative
   ("this is not a bug"). Cite the line you read, not the line you remember.

---

## 3. Bridging: how to make a new system land

Two tiers. The first is structural and does most of the work. The second is per-concept.

### Tier 1 — the structural bridge: partition by lifecycle, not by module

The single most effective way to explain a system to Tiger is to split it **by when the code
runs**, not by which folder it lives in:

```
   ┌──────────────────────────────────────────────────────────────────┐
   │  MAP        what the pieces are, and the one seam between them   │
   ├──────────────────────────────────────────────────────────────────┤
   │  COLD PATH  "everything that happens once"                       │
   │             parse · validate · size · allocate · wire up         │
   ├──────────────────────────────────────────────────────────────────┤
   │  HOT PATH   "everything that happens on every request / frame"   │
   │             allocates nothing new · the invariants live here     │
   ├──────────────────────────────────────────────────────────────────┤
   │  REFERENCE  every leaf on its own: in, out, and what breaks      │
   └──────────────────────────────────────────────────────────────────┘
```

**Why this partition and not another.** It is how he already partitions systems he built himself
— a Go MQTT→InfluxDB pipeline held under 1 ms, a Rust ALSA→Opus→WebRTC audio path. In both, the
interesting question is always *what does the steady-state loop cost*, and the boot path is a
separate, allocate-freely world. Handing him that same split means the outermost frame of the
explanation is already familiar before he reads a single detail.

**Adapt it — four parts is not a magic number.** Map the bands onto the project at hand:

| Project shape | The bands become |
|---|---|
| Request/response service | map · boot & wiring · request path · module reference |
| Batch / ETL job | map · config & schema load · per-record path · transform reference |
| CLI tool | map · arg parse & resolve · the one command path · subcommand reference |
| Library with no loop | map · construction/validation · call surface · type reference — **collapse the hot path** |
| Small system (< ~15 files) | one document, the same bands as sections |

A project with no meaningful hot path collapses the middle two into one "how it runs". Do not
manufacture a fourth part to match a template.

### Tier 2 — named analogies, one per concept

Reach for the bridge from the domain *closest to the mechanism*. Use one, then drop it; do not
run an extended metaphor.

| When explaining… | Bridge from his world |
|---|---|
| A fixed-width binary record stream | protobuf wire format — stride, field offset, tag |
| A per-cycle producer→consumer handoff | ring buffer — a slot rewritten every cycle, never grown |
| A one-way pipeline with no back-channel | pub/sub stream; each stage a pure transform |
| A pure per-element transform | `Array.map()` — parallel, no shared state |
| A value captured once for a whole batch | a closure variable |
| Precomputing derived state once, reading it hot | Postgres materialized view |
| Cache/memory locality, row vs column layout | Postgres page buffer; row-store vs column-store |
| Carrying state across a sequence | `reduce` with an accumulator |
| Source → IR → output passes | AST visitor / transformation pass; `rustc` invoked at runtime |
| A cost model or plan chosen at build time | query planner picking an index |
| A compile-time-enforced contract | advanced-TS conditional/recursive types, invariants |
| A concurrent last-writer-wins slot | compare-and-swap |

**Rule:** the bridge is a doorway, not a floor. After the door, explain the real mechanism in its
own terms. And never leave a bridge in place of a citation — the analogy explains *why*, the
`file:line` proves *what*.

---

## 4. Document shape

Structural devices, in the order they appear on the page.

| Device | What it does | Rule |
|---|---|---|
| **Kicker** | `Project Handbook · Part 2 of 4 — Initialization` | Orients before the title. Always say which part of what. |
| **Standfirst** | One or two sentences that define the part's *scope by lifecycle* | Write the scoping sentence literally: *"Everything that happens once."* / *"Everything that happens on every request. No memory is allocated."* |
| **Part switcher** | Links to the sibling parts | Every part carries the full set, current one marked. |
| **Contents rail** | Numbered section list, in-page anchors | Sections numbered `01…N` so any statement is addressable in chat: "section 07, the third table". |
| **Section lead** | One sentence stating the section's claim before any figure | Not a summary of the section — the claim the section proves. |
| **Footer** | Source declaration (§9) | Non-negotiable. |

**Numbering is not decoration.** He reads on one screen and replies in another. Numbered sections
and numbered figures are how a follow-up question stays cheap — `Fig 6` beats "the diagram with
the arrows".

**Mark which language each symbol lives in.** In a polyglot repo, tag every file, symbol, and
table row with its language (a chip, a prefix, a column — anything consistent). Crossing a
language boundary is the most common place a trace breaks.

---

## 5. Figure discipline — the core preference

> **Charts and diagrams over long text.** This is his stated preference, repeated across sessions.
> A spatial or data-flow idea explained in prose alone is a rejected explanation, not a terse one.

### Choosing the kind

| The idea is… | Draw it as |
|---|---|
| Ordered steps, branching, a pipeline, a dependency graph | **mermaid** `flowchart` |
| Two or more actors exchanging messages over time | **mermaid** `sequenceDiagram` |
| States and guarded transitions | **mermaid** `stateDiagram-v2` |
| Layered architecture where the *direction* of dependency is the point | **mermaid** flowchart, one rank per layer |
| Geometry, coordinates, memory layout, byte offsets, screen space, anything with an axis | **hand-authored SVG** (in a document) or **ASCII** (in chat) |
| A numeric relationship — a curve, a threshold, a growth shape | a **plotted chart**, axes labeled with units |

Mermaid renders natively in Claude artifacts (a fenced block tagged `mermaid`) and on GitHub — no
library needed. Prefer it for anything topological. Reach for SVG or ASCII the moment an axis
appears: mermaid cannot place a point at a coordinate, and the coordinate is usually the claim.

### Mandatory anatomy of every figure

```
   ┌─ the figure ────────────────────────────────────┐
   │                                                 │
   │   ( mermaid | SVG | ASCII )                     │
   │                                                 │
   └─────────────────────────────────────────────────┘
     Fig 4   Why the near-clip test stays in Rust. The shader guard is a
             second line of defence only.        engine.rs:601-640
             ↑ a real caption from another repo's handbook — copy the shape
     └──┬─┘  └──────────────────┬──────────────────┘  └──────┬──────┘
        │                       │                            │
     number:              the CLAIM, not a               file:line —
     addressable          restatement of the             where to verify
     in chat              picture's labels
```

1. **`Fig N`** — numbered, sequential within the part.
2. **A caption that states the claim.** "Fig 3: the render pipeline" is a label and is worthless.
   "Fig 3: the sample table is a list of records; to find the road at any `s`, the engine finds
   the two neighbours and blends them" (a real one, from another repo) is a caption. If the caption could be deleted with no loss,
   the figure is decorative — delete the figure instead.
3. **A `file:line` citation** on any figure that describes real code.

Points 1 and 3 bind figures that make a claim about the codebase. A schematic that illustrates a
rule rather than a file — like the four ASCII blocks in *this* document — carries its claim in the
surrounding prose and needs neither a number nor a citation.

### ASCII sub-rules (they apply to SVG too)

- **Diagram before numbers.** Always. He orients spatially, then reads the arithmetic. Prose
  hides a sign error; a picture exposes it.
- **Label axes, directions, and units inside the drawing** — not in the paragraph next to it.
- **Verify directions before placing any point.** Derive left/right/forward explicitly and write
  the derivation inline before the first coordinate. This rule exists because a point was once
  labeled "slightly to the right" when the axis convention put it on the left; he caught it on
  paper. One wrong label costs the credibility of every figure after it.
- **Small concrete numbers before the formula.** `scale = 1.08 / 2.0 = 0.54`, then the equation,
  then the code. Mark illustrative numbers as illustrative.

---

## 6. Table discipline — every reference table needs a consequence column

A table of names and values is a catalog. He can read the source for a catalog. What the source
does not tell him is **what happens if this changes**, and that is the column that earns the table.

Shapes that work:

| Instead of… | Use |
|---|---|
| `Name │ Value` | `Name │ Value │ What it controls │ Where it also lives` |
| `Constant │ Number` | `Cap │ Limit │ Checked where │ Cost if removed` |
| `Check │ Threshold` | `Check │ Threshold │ Applies to │ Failure it prevents` |
| `Value │ Location` | `Value │ Home │ Second copy │ Risk if they drift` |
| `File │ Lines` | `File │ Lines │ Inputs │ What it produces` |
| `Error │ Code` | `Code │ Rule │ What it rejects` |

The fourth row is the highest-value pattern in the whole document: **any value duplicated in two
languages or two files gets a row naming both homes and the drift risk.** For someone tracing by
hand, a silent second copy is the single worst trap in a polyglot repo.

---

## 7. Titled notes — name the thing that looks wrong

Callout boxes, each with a **title that names a surprise**, then the mechanism. Real titles from
a four-part engine handbook written in this style:

- *"Why the sky is painted twice"* — the wasteful-looking step is a safety net.
- *"Two thresholds that look like a mistake"* — the difference is deliberate; here is why.
- *"The flash bug this prevents"* — the guard's reason, stated as the failure it stops.
- *"Version bumps are not optional"* — the invariant, and what silently corrupts without it.
- *"A stale comment to ignore"* — the comment lies; the code does this instead.

**Why this device specifically.** Someone reading line by line hits every oddity personally. If
the document does not name the oddity first, he stops and investigates it himself — and either
wastes an hour or concludes the document did not actually read the code. Naming it first is what
makes the rest trustworthy.

**Do not** use a note for something that is merely important. A note answers *"that looks wrong,
why isn't it?"*

---

## 8. Read the code, not the comments — and report when they disagree

The most load-bearing operational rule here, and the easiest to skip because it reads as obvious.

- **Every claim comes from the source as read, not from the comment above it, not from the README,
  not from a prior explanation.**
- **When a comment contradicts the code, say so explicitly, with both citations, and say which one
  the runtime obeys.** Collect these into a single note per document — a "comments that lie"
  catalog. A stale comment is a trap for exactly the reader who traces every line.
- **Verify call order against the call site**, not against documentation of the call site.
- If a default is stated in one place and set in another, name both and say which one wins.

Phrase it in the document the way it will actually be checked: *"Call order in every pass was
checked against the source, not against its comments."* That sentence is a promise he can test.

---

## 9. Source declaration — the closing block

Every document ends with what was read and how long it stays true:

> Sources read for this part: `service/handler.go`, `service/queue.go`, `internal/config/*.go`,
> and `Makefile`. Line references point at the source as read on `YYYY-MM-DD`.
> **Names and rules are stable. Line numbers move.**

Three jobs: it bounds the claim (unread files are out of scope, not silently vetted), it dates
the citations, and it tells him which half of a `file:line` to trust after a refactor. Include
the reliability sentence verbatim in spirit — a citation that silently rots is worse than none.

---

## 10. Include one recipe

A structure explainer becomes a tool the moment it contains one **task-oriented, end-to-end
walkthrough**: *"Recipe: add a config field"* — every file to touch, in order, with what to change
in each, ending with the build and test commands.

Below is a real one, from another repository — the file names will not resolve in yours; the
ordering and the "bump the version" step are what transfer.

```
   Recipe: add a config field
     1  contract.rs   — add the field to the struct
     2  contract.rs   — add its validation rule
     3  decode.rs     — read it from the input object
     4  wire.rs       — write and read the bytes (positional! bump the version)
     5  engine.rs     — use it
     6  consts.rs     — add any new stride
     7  tests/        — pin the rule
     8  build         — both flavors
```

Pick the change most likely to be made next. One recipe is enough; a second is usually the same
walk with different nouns.

---

## 11. Register and language

- **Thai prose, English technical terms.** Write connective tissue and intuition in Thai; keep
  every technical and code token in English (`keyframe`, `byte-identical`, `O(log K)`, function and
  field names). Never translate a term he reads in English in the code — translation adds a lookup,
  not clarity. Address him directly and warmly — *"พี่ Tiger ครับ"* — engineer to engineer, light,
  not a costume.
- **Scope:** this register is for **explanations addressed to him** — chat answers, walkthroughs,
  a handbook he asked for. **Not** for: code comments, identifiers, commit messages, PR bodies,
  user-facing product copy, or documents with any other reader. Those stay in plain English.
- **Sentence shape: short, single-clause, declarative, active voice.** *"One crate. Two `.wasm`
  files. They differ in one thing."* Long compound sentences with the trade-off buried mid-paragraph
  are the thing to avoid. This matters more, not less, when the prose is English.
- **Name the trade-off; leave the call to him.** Every "we chose X" states the cost of X plainly.
  Architectural ownership is his — never pre-decide it away inside an explanation.
- **No dead taxonomies.** He rejected a three-layer framework as *"a dead, rigid formula"*
  (*มันเป็นสูตรตายตัว*). State the philosophy once, give **one vivid concrete example**, then
  *apply* it to a real decision in the project. Never recite "the four kinds of…" as a list.
- **Open questions are decisions owed to him**, surfaced as such with a recommendation attached
  — not as loose ends, and not resolved silently.
- **Pronouns:** use they/them for anyone whose pronouns have not been stated.

---

## 12. Worked example — a project-structure explanation done right

*A small imaginary service, explained in the shape above. This is the pattern to copy.*

---

### 03 · The ingest path

The relay accepts a webhook and returns `202` before anything is dispatched. Everything expensive
happens after the response is already on the wire.

```mermaid
flowchart LR
  C[caller] -->|POST /hook| H[handler.go]
  H -->|verify HMAC| V{valid?}
  V -->|no| R1[401, nothing enqueued]
  V -->|yes| Q[(ring buffer<br/>cap 4096)]
  Q -.->|202 returned here| C
  Q --> W[dispatcher.go<br/>8 workers]
  W -->|POST| D[downstream]
  W -->|4xx| DL[(dead letter)]
  W -->|5xx| Q
```

**Fig 1** The ack is sent when the event enters the buffer, not when it reaches downstream. So a
downstream outage costs latency for nobody — it costs buffer depth. `handler.go:88-114`

> **Why the ack happens before the dispatch**
> Acking after dispatch looks safer, and it is the usual shape. It is wrong here because the
> caller's timeout is 3 s and downstream's p99 is 2.4 s — under any load spike the caller retries
> an event that is already in flight, and the relay doubles its own traffic. Acking early moves
> the failure from *duplicate delivery* to *bounded queue depth*, which the table below caps.
> `handler.go:96` · `dispatcher.go:41`

| Cap | Limit | Checked in | Cost if removed |
|---|---|---|---|
| `BufferCap` | 4096 events | `queue.go:23` | Unbounded memory; OOM under a downstream outage instead of a visible `503` |
| `MaxWorkers` | 8 | `dispatcher.go:19` | Downstream sees uncapped concurrency — it rate-limits us, and every retry compounds |
| `MaxBodyBytes` | 1 MiB | `handler.go:61` | A single large body can evict the whole buffer's worth of headroom |

The buffer is a ring, so a full buffer drops the *oldest* undispatched event and increments
`relay_dropped_total` — it does not block the handler. `queue.go:57-70`

---

Note what the example does in four screens' worth of column: it leads with the claim, draws the
mechanism before naming a single number, cites a line under the figure, names the thing that looks
wrong before the reader can, and puts a consequence column on the only table. Nothing is asserted
that is not either drawn or cited.

---

## 13. Pre-delivery checklist

Run this against your own draft before sending it.

- [ ] Split by **lifecycle** (map / cold / hot / reference), adapted to this project's real shape —
      not by folder, and not padded to four parts.
- [ ] Every section has a **numbered heading** and a **lead sentence stating its claim**.
- [ ] Every spatial, geometric, or data-flow idea has a **figure**; no such idea is prose-only.
- [ ] Every figure has **`Fig N` + a claim caption + `file:line`**. No decorative figures.
- [ ] Axes, directions, and units are labeled **inside** every diagram, and directions were
      **derived before** any point was placed.
- [ ] Small concrete numbers appear **before** every formula.
- [ ] Every reference table has a **consequence column** ("what breaks", "cost if removed").
- [ ] Any value duplicated across two files or two languages has a **drift-risk row**.
- [ ] Each **titled note** names something that looks wrong, then gives the mechanism.
- [ ] Every claim was read **from the source**; comment/code disagreements are reported with both
      citations.
- [ ] **Nothing says "this handles X"** — search the draft for that phrasing and replace each with
      the mechanism.
- [ ] Every domain term outside his fluency table is **defined on first use**, bridged from his
      strengths where a bridge exists.
- [ ] Each "we chose X" **names the cost of X**; open questions are framed as his decisions.
- [ ] A **source declaration** with a date closes the document.
- [ ] At least one **recipe** — an end-to-end walkthrough of the next likely change.
- [ ] No dead taxonomy: philosophy stated once, **one** vivid example, then applied.

---

## Appendix — what makes an explanation fail

| Anti-pattern | Why it fails here |
|---|---|
| "This module handles authentication." | Asserts the outcome. He asks *how*, and the explanation restarts from zero. |
| A wall of prose describing a coordinate system or a data flow | The picture is the deliverable, not an optional aid. Prose also hides sign errors. |
| `Fig 2: system architecture` | A label, not a claim. The caption must say the thing the picture proves. |
| A constants table with `Name │ Value` | A catalog. The source already has it. The value is in "what breaks". |
| Quoting a doc comment as fact | Comments go stale; he traces the code and finds the gap himself. |
| Explaining GPU/graphics/3D-math terms as if known | Outside his experience. Define on first use, every time. |
| Explaining `async`, closures, generics, AST passes, or SQL plans from scratch | Inside his expertise. Terse is respectful; a detour is noise. |
| A four-layer framework with no example | *สูตรตายตัว* — a dead formula. Philosophy + one vivid example + application. |
| Making the architectural call inside the explanation | Ownership is his. Name the trade-off and stop. |
| Citing a `file:line` you did not open in this session | The citation is the trust device. A wrong one costs every other citation on the page. |

---

## Sources for this file

Read on **2026-09-02**: Tiger's stored profile `user_tiger.md` — the language-fluency table, the
mental-model bridges, and the line-by-line-ownership rule; the four-part *Road Engine Handbook*
artifacts (`3592aa9f`, `2dea45da`, `7a1dab5a`, `62fd866f`) — their lifecycle partition, kickers and
standfirsts, figure captions, note titles and table headers are where every device in §4–§10 comes
from; and recorded session feedback on ASCII-before-numbers, persona-as-lens-not-audience, and the
rejection of taxonomy-without-example.

**The rules are stable. The examples come from one project and will not resolve in yours.**
