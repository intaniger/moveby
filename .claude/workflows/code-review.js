export const meta = {
  name: 'code-review',
  description: 'Dual-mode code-review workflow (CODE_REVIEW.md Part I, the track-C producer): fan out one reviewer per in-scope file + a §8 test-seam agent → adversarial PDF re-read of every BLOCKING/borderline finding → synthesize one track-C report. Produces the review and halts (no reconcile/adjudicate — those need Tiger).',
  phases: [
    { title: 'Review', detail: 'one agent per file (ownership-by-location) + a §8 test-seam agent' },
    { title: 'Verify', detail: 'adversarial book re-read of BLOCKING/borderline candidates' },
    { title: 'Synthesize', detail: 'dedup, drop, order → one report + fidelity ledger' },
  ],
}

// ── Inputs (the caller scouts `files`; mode-specific enumeration lives in the caller, CODE_REVIEW.md I.2d) ──
//   args = {
//     mode:    'independent' | 'rfc'   — label only; the body is identical either way
//     subject: string                  — report label, e.g. 'wasm-engine' or 'rfc-hills@<sha>'
//     root:    string                  — repo root abs path (scripts can't read cwd; agents use this)
//     pkg:     string                  — package path for whole-package context, e.g. 'packages/wasm-engine'
//     files:   string[]                — in-scope .rs files (root-relative), pre-enumerated by the caller
//     date:    string                  — 'YYYY-MM-DD' (Date.now is unavailable in workflow scripts)
//   }
const A = typeof args === 'string' ? JSON.parse(args) : (args || {})
const { mode, subject, root, pkg, files, date } = A
if (!root || !pkg || !subject || !date) {
  throw new Error('code-review: args needs {root, pkg, subject, date}; got typeof=' + typeof args + ' value=' + JSON.stringify(args))
}
if (!Array.isArray(files) || files.length === 0) {
  log('code-review: no in-scope files supplied — nothing to review')
  return { report: `(no in-scope files for subject "${subject}")`, subject, mode, date, counts: { findings: 0 } }
}

const basename = (p) => p.split('/').pop()
const shorten = (s) => (s || '?').slice(0, 28)
const needsReread = (c) => c.tag === 'BLOCKING' || c.confidence === 'borderline'

// ── Structured-output shapes (validated at the tool layer; the model retries on mismatch) ──
const CAND_SCHEMA = {
  type: 'object', additionalProperties: false,
  properties: {
    candidates: {
      type: 'array',
      items: {
        type: 'object', additionalProperties: false,
        properties: {
          principle: { type: 'string', description: 'e.g. "§7 Fail Loud"' },
          tag: { type: 'string', enum: ['BLOCKING', 'ADVISORY'] },
          source: { type: 'string', description: 'book + chapter from the PRINCIPLES.md Source line' },
          location: { type: 'string', description: 'path:line' },
          reasoning: { type: 'string', description: 'root cause + why it violates the principle' },
          confidence: { type: 'string', enum: ['confirm', 'borderline'], description: 'confirm = cache suffices; borderline = could be a deliberate idiom / hinges on nuance' },
          proposed_diff: { type: 'string', description: 'unified diff in the author idiom' },
        },
        required: ['principle', 'tag', 'source', 'location', 'reasoning', 'confidence', 'proposed_diff'],
      },
    },
  },
  required: ['candidates'],
}

const VERDICT_SCHEMA = {
  type: 'object', additionalProperties: false,
  properties: {
    verdict: { type: 'string', enum: ['CONFIRM', 'REFINE', 'DROP'] },
    book: { type: 'string' },
    pages_read: { type: 'string', description: 'real PDF page range read, or "none"' },
    from_text: { type: 'boolean', description: 'true only if you actually read the book pages' },
    refined_reasoning: { type: 'string' },
    note: { type: 'string' },
  },
  required: ['verdict', 'book', 'pages_read', 'from_text', 'refined_reasoning'],
}

// ── Calibration block shared by every reviewer (the agents execute CODE_REVIEW.md rather than re-inline it) ──
const READ_FIRST = `Read these under ${root} FIRST — they are your operating manual:
- \`.claude/CODE_REVIEW.md\` — the review guide. Part II = process playbook, Part III = per-principle checklist, Part IV = the do-not-flag list, Part 0 = the two prime directives, Part V = reviewer anti-patterns to avoid.
- \`CLAUDE.md\` — the calibration baseline (Code of Conduct + Do/Don'ts). What is a deliberate idiom *here* is decided by CLAUDE.md.
- \`PRINCIPLES.md\` — the 30 principles, each with an intrinsic [BLOCKING]/[ADVISORY] Tag and a Source line (book + chapter).
- \`AUTHOR_PROFILE.md\` — GENERAL authoring-style signal ONLY. Do NOT import its "Deliberate idioms — NOT defects" list (it describes a Go controller + a Rust codemod, not this renderer).`

const fileReviewPrompt = (file) => `You review ONE file of a Rust → WASM → raw-WebGL curved-road renderer, following the repo's own review guide.

${READ_FIRST}

YOUR FILE: ${root}/${file}

PROCEDURE (CODE_REVIEW.md Part II §1 step B + the Part III checklist):
1. Read the whole package (\`${root}/${pkg}\`) for context, but **report only findings whose violating line lives in ${file}** — ownership-by-location (Part II §5), so the same issue is never double-counted.
2. Triage ${file} against every \`PRINCIPLES.md §1–§30\` check. For each genuine violation emit one candidate: principle (number + short name), tag (its intrinsic [BLOCKING]/[ADVISORY]), source (book + chapter from its Source line), location (path:line), reasoning (root cause + why it violates), confidence (\`confirm\` = cached reasoning settles it; \`borderline\` = could be a deliberate idiom / hinges on a nuance), and a concrete proposed unified diff in the author's idiom.
3. Calibrate HARD to CODE_REVIEW.md Part IV + CLAUDE.md: do not re-litigate settled idioms (FACT A/B test-context panics, positional \`SegmentKind(f32)\` tuples, the \`cargo test\` assert strategy, raw-WASM-no-library). The Part V anti-patterns list the traps — avoid them. A clean file → an empty candidates array, which is the correct, honest result. Do not manufacture findings.

Return ONLY the StructuredOutput.`

const testSeamPrompt = () => `You own ONE cross-cutting check across the WHOLE package \`${root}/${pkg}\`: Principle §8 "A Design Must Be Verifiable" ([BLOCKING]) — does the \`cargo test\` suite cover the **riskiest geometry** (painter's order, near-clip, polyline decode)? This can't be judged from any single file (CODE_REVIEW.md Part II §5 + Part III §8).

${READ_FIRST}

PROCEDURE:
1. Read the package's \`lib.rs\` (tests live here), \`track.rs\`, \`polyline.rs\`, \`camera.rs\`. Enumerate the tests; map each to the geometry it guards.
2. Find riskiest-geometry areas with NO test or only a weak proxy — THAT is the finding (a coverage gap, not a failure).
3. Calibration (CODE_REVIEW.md Part IV): test *style* (assert vs snapshot) is NOT the question — \`cargo test\` assert-style behind a pure seam is the deliberate strategy. COVERAGE of the riskiest geometry is the question.

Emit candidates only for genuine coverage gaps: principle "§8 A Design Must Be Verifiable", tag [BLOCKING], source "PRINCIPLES.md §8 + Clean Code Ch.12 / Ch.9", location = the module whose geometry is uncovered, reasoning = which case is unguarded and why it matters, proposed_diff = a sketch of the missing test, confidence per the definitions above. Adequate coverage → empty candidates array. Return ONLY the StructuredOutput.`

const verifyPrompt = (c) => `Adversarially verify the candidate below against the ACTUAL book text (CODE_REVIEW.md Part II §6). THE BOOK IS THE STANDARD. Be a skeptic, not a rubber stamp — if the cited chapter does not SQUARELY support flagging this specific code, default to REFINE or DROP. Never fabricate page numbers.

CANDIDATE:
- principle: ${c.principle}
- tag: ${c.tag}
- source (book + chapter): ${c.source}
- location: ${c.location}
- reasoning: ${c.reasoning}
- proposed_diff:
${c.proposed_diff}

BOOK REGISTRY (paths under ${root}): \`.claude/resources/1.pdf\` = Clean Architecture, \`2.pdf\` = Clean Code, \`3.pdf\` = SICP.

LOCATE the cited chapter (tested recipe — run from ${root}):
  pdftotext -layout .claude/resources/<N>.pdf - | awk -v RS='\\f' 'tolower($0) ~ /<lowercased distinctive heading phrase>/{print NR}'
NR is the 1-based PDF page index. The FIRST hit is usually the table of contents; the chapter BODY is a LATER hit followed by prose. Pick a distinctive phrase from the Source line.

READ the passage as TEXT (cheap, exact — do NOT render images):
  pdftotext -f <firstPage> -l <lastPage> -layout .claude/resources/<N>.pdf -

DECIDE CONFIRM / REFINE / DROP. Return the StructuredOutput: verdict, book, pages_read (the real pages you read, or "none"), from_text (true only if you actually read pages), refined_reasoning (cite the pages when from_text), note. If you cannot locate/extract the chapter, set from_text=false, pages_read="none", give your best cached judgment, and say so in note.`

const synthPrompt = (findingsJson) => `You are the synthesis step of a code review (CODE_REVIEW.md Part II §8). Below is a JSON array of findings; each may carry a \`verdict\` object from an adversarial book re-read.

RULES:
- DROP any finding whose verdict.verdict === "DROP".
- verdict.verdict === "REFINE": keep, use refined_reasoning, cite verdict.pages_read.
- verdict.verdict === "CONFIRM": keep; prefer refined_reasoning, cite pages_read.
- No verdict + [BLOCKING]: keep, mark reasoning "(unconfirmed against text)". No verdict + [ADVISORY]: keep, mark "(from PRINCIPLES.md)".
- DEDUP by (principle, location).

PRODUCE THE FINAL MARKDOWN REPORT — this is the deliverable; return it as your ENTIRE text output, nothing else. Structure (CODE_REVIEW.md Part II §8):
1. **Scope** line: subject "${subject}", mode "${mode}", ${files.length} .rs files reviewed (${files.join(', ')}), date ${date}; build/config excluded; PDFs present (.claude/resources/1.pdf, 2.pdf, 3.pdf).
2. **Methodology** (2-3 lines): hybrid cached \`PRINCIPLES.md\` triage + targeted PDF re-read for BLOCKING/borderline only; calibration per CODE_REVIEW.md Part 0 — book is the standard, CLAUDE.md is the calibration baseline, AUTHOR_PROFILE's other-repo idiom list NOT imported.
3. **Findings** — ONE table, rows ordered by file then BLOCKING before ADVISORY:
   | Principle | Reasoning | Proposed diff |
   - Principle cell: \`[Short Name]\` · \`[BLOCKING]\`/\`[ADVISORY]\` · \`path:line\`.
   - Reasoning: root cause + why it violates; cite book + chapter + pages for text-confirmed (verdict.pages_read), mark "(from PRINCIPLES.md)" for cache-only.
   - Proposed diff: ≤4 changed lines inline as a unified diff (path + @@ context); longer → "Fix N ↓" in the cell and the full \`\`\`diff\`\`\` block labelled "Fix N" below the table.
4. **Verdict**: SHIP / SHIP WITH FIXES / DO NOT SHIP + the single most important fix.
5. **Fidelity ledger**: per kept finding, FROM TEXT (book + pages) or FROM CACHE.
If zero findings survive, say so plainly and SHIP. This is review-only — do NOT edit, stage, or commit.

FINDINGS JSON:
${findingsJson}`

// ── Phase Review (fan out) → Phase Verify (per BLOCKING/borderline candidate) — pipelined, not barriered ──
log(`code-review [${mode}] "${subject}": ${files.length} file(s) + 1 test-seam pass`)

const reviewUnits = [
  ...files.map((f) => ({ label: `review:${basename(f)}`, prompt: fileReviewPrompt(f) })),
  { label: 'review:test-seam', prompt: testSeamPrompt() },
]

const perUnit = await pipeline(
  reviewUnits,
  (unit) => agent(unit.prompt, { schema: CAND_SCHEMA, phase: 'Review', label: unit.label }),
  (review, unit) => {
    const cands = review && review.candidates ? review.candidates : []
    const toVerify = cands.filter(needsReread)
    const cacheOnly = cands.filter((c) => !needsReread(c))
    if (toVerify.length) log(`${unit.label}: ${cands.length} candidate(s), ${toVerify.length} → book re-read`)
    return parallel(
      toVerify.map((c) => () =>
        agent(verifyPrompt(c), { schema: VERDICT_SCHEMA, phase: 'Verify', label: `verify:${shorten(c.principle)}` })
          .then((v) => ({ ...c, verdict: v }))
          .catch(() => ({ ...c, verdict: null })) // dead verifier → keep finding as unverified, don't drop it
      )
    ).then((verified) => ({ verified, cacheOnly }))
  }
)

const all = perUnit.filter(Boolean).flatMap((r) => [...r.verified.filter(Boolean), ...r.cacheOnly])
const droppedByText = all.filter((f) => f.verdict && f.verdict.verdict === 'DROP').length
log(`collected ${all.length} finding(s); ${droppedByText} dropped by adversarial book re-read`)

// ── Phase Synthesize → the track-C report (the caller writes it to .claude/reviews/<subject>-claude-<date>.md) ──
phase('Synthesize')
const report = await agent(synthPrompt(JSON.stringify(all)), { phase: 'Synthesize', label: 'synthesize' })

return { report, subject, mode, date, counts: { findings: all.length, droppedByText, units: perUnit.filter(Boolean).length } }
