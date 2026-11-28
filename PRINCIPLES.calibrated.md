# PRINCIPLES.calibrated.md — Author Calibration Overlay (keyed to PRINCIPLES.md §1–§30)

The **author-specific Status layer** for this developer's two repos (`cd-compose-deployment` = Go; `swc-whitelabel` = Rust). It carries **Status / My status / Code signal only** — each principle's definition, Tag, and book Source live in `PRINCIPLES.md §N` (same §N). The **book is the standard**; this overlay only surfaces *where this author actually slips* (the review heat-map). A principle is never softened because the author currently violates it.

**Status — adherence across BOTH repos:**
- **[STRONG]** — consistently honored in every repo that had occasion to follow it.
- **[INCONSISTENT]** — honored in one repo, violated/absent in the other *where both had occasion*. Highest leverage.
- **[GAP]** — under-served wherever it applies; an actionable thing to start doing.
- **[UNOBSERVED]** — neither repo exercises it enough to judge; no actionable gap.

> Regenerated 2026-06-08 from the prior 24-principle calibrated file, re-keyed onto the fresh pure §1–§30. The 7 principles with no prior counterpart (§2, §4, §9, §22, §23, §29, §30) are assessed from `AUTHOR_PROFILE.md` or marked `[UNOBSERVED]` — there is no `.repos/` checkout, so no new `repo:file:line` evidence was generated for them.

---

## 1. Segregate Mutability; Prefer Functional, Side-Effect-Free Expression
**Status:** [INCONSISTENT]
**My status:** Rust honors the isolate-state intent — the only ambient mutable state is a thread-local reached through one closure accessor, giving per-thread test isolation — `swc-whitelabel:src/config/env.rs:64-72`. Go violates it with a package-level mutable `AppConfig` global — `cd-compose-deployment:config/init.go:57-61`. (The pop-then-push "peek" — a query that mutates — is split out to §19 CQS.)
**Code signal:** Honoring (Rust): `with_config(|c| c.clone())` — `swc-whitelabel:src/run.rs:45`. Violating (Go): package-global `AppConfig` — `cd-compose-deployment:config/init.go:57-61`.

---

## 2. Liskov Substitution Principle
**Status:** [UNOBSERVED] — neither repo exercises subtype substitutability enough to judge: Rust favors closed enums + exhaustive `match` over subtype polymorphism, and Go uses narrow per-consumer interfaces with no inheritance hierarchies. No repo evidence; nothing to flag.

---

## 3. Depend on Abstractions; Wire Concretions Only at Main, Toward Stable Abstractions (DIP)
**Status:** [STRONG] (one minor leak)
**My status:** Go is textbook — service/HTTP layers depend on `IUseCase*` interfaces; **all** concrete construction is concentrated in a single ~146-line `main()` — `cd-compose-deployment:cmd/main.go:18-146`. Rust mirrors it: `main` builds `DefaultRunOptions` and injects it through the `RunOptions` trait — `swc-whitelabel:src/main.rs:52`, `src/run.rs:28-30`. Leak: a few handlers embed `*providers.Entropy` (concrete) directly — `cd-compose-deployment:api/auth/verify.go:32`.
**Code signal:** Honoring (Go): `LogDeploymentDoneEvent usecases.IUseCaseLogDeploymentDoneEvent` — `api/services/interface.go:12`. Leak (Go): `*providers.Entropy` — `api/auth/verify.go:32`.

---

## 4. Acyclic Dependencies — No Cycles in the Component Graph (ADP)
**Status:** [STRONG] where applicable (inferred, not separately audited)
**My status:** Not measured for cycles directly, but repo 1's strict inward layering (`entities/` → `usecases/` → `api/`, see §6) implies an acyclic component graph, and Rust's `common`/`ast` core has no dependency back on `run`/`main`. No cycle was observed; treat as inferred from the Dependency-Rule adherence rather than a dedicated finding.

---

## 5. Draw Architectural Boundaries; Keep Details on the Outside as Plugins
**Status:** [STRONG]
**My status:** Go isolates the WAL behind an `io.Writer` so use cases log without knowing the storage — `cd-compose-deployment:usecases/log_deployment_done_event.go:56`, `providers/wal.go:27-34`; Fiber lives only in `api/` + `main`. Rust wraps `swc_core` inside `run` and the filesystem behind a transactional buffer, so generators emit strings, not file writes — `swc-whitelabel:src/util/transactional.rs:35-43`. (Weakest at the Go `init()`-globals config seam — see §8/§12.)
**Code signal:** Honoring (Go): `Logger io.Writer` — `usecases/interface.go:19`. Honoring (Rust): buffered `TxFS` write — `src/run.rs:127`.

---

## 6. Dependencies Point Inward — Policy Above Detail, Entities Above Delivery Mechanisms (The Dependency Rule)
**Status:** [STRONG]
**My status:** Repo 1 is *literally* layered — `entities/` imports only utils + compose types, never a use case — `cd-compose-deployment:entities/deployment_entry.go:1-10`; Rust's `common`/`ast` core doesn't depend on `run`/`main`. Wrinkle: entities import third-party `compose-go/types` directly (mild library coupling of the core).
**Code signal:** Honoring (Go): entity imports utils + domain only — `entities/deployment_entry.go:3-10`. Honoring (Rust): privacy enforces the boundary — `src/lib.rs:1-8`.

---

## 7. Fail Loud at the Boundary — Handle Errors, Edge Cases, and Nulls Correctly, Never Silently
**Status:** [INCONSISTENT]
**My status:** Both pick one deliberate error model (Go wrap-at-every-boundary, 55 `Wrap` sites; Rust accumulate-then-collapse via `Errorable`) and that *shape* is strong. The *edges* diverge in opposite wrong directions: Go turns a recoverable logging-write error into a `panic()` deep in the background deploy loop — `cd-compose-deployment:usecases/execute_service_deployments.go:100-103`; Rust silently blanks an entire generated file (`return "".into()`) when one symlink chain fails to resolve — `swc-whitelabel:src/generator/wl.rs:33-35`.
**Code signal:** Violating (Go): `if err != nil { panic(err) }` in a bg loop — `execute_service_deployments.go:100-103`. Violating (Rust): `... else { return "".into(); }` — `generator/wl.rs:33-35`.

---

## 8. A Design Must Be Verifiable — It Runs All Its Tests, Kept Clean (FIRST)
**Status:** [INCONSISTENT] — Go's gate has a real hole
**My status:** Rust honors verifiability — a `RunOptions` seam + a FIRST-shaped snapshot suite drives the whole pipeline; `clippy -D warnings` + insta error-as-snapshot + idempotency-by-second-run — `swc-whitelabel:src/run.rs:28-33`, `tests/integration_test.rs:186-189`. Go has the hole: **zero** `*_test.go`, lint excludes test files and suppresses `copylocks`, so the priority queue and concurrency have no gate at all — `cd-compose-deployment:.golangci.yaml:16-18`, `:81-84`. *(Rust's snapshot-only strategy is a deliberate idiom — do not flag the absence of `assert_eq`.)*
**Code signal:** Honoring (Rust): error + idempotency snapshots — `integration_test.rs:186-189`. Hole (Go): `tests: false` + `# TODO: Copylock` — `.golangci.yaml:18`, `:81-82`.

---

## 9. Defend Shared Mutable State in Concurrent Code
**Status:** [GAP] — Go-specific hazard; Rust has no occasion
**My status:** Go carries a live concurrency hazard — `GetCurrentHighestPriorityDeploymentInfo` takes `RLock()` but mutates the shared heap via `heap.Pop` + `heap.Push` to "peek," racing under a read lock — `cd-compose-deployment:usecases/get_highest_priority_deployment_info.go:18-35`; `copylocks` is suppressed in lint with a TODO despite mutex-bearing structs flowing by value — `.golangci.yaml:81-84`. The Rust codemod is single-threaded (no occasion to judge).
**Code signal:** Violating (Go): `u.RLock(); ... heap.Pop(queue); ... heap.Push(queue, ...)` — `get_highest_priority_deployment_info.go:18-35`.

---

## 10. Data as a Contract Behind Abstraction Barriers — Reach Data Only Through Selectors/Constructors; Keep Behavior With Its Data
**Status:** [INCONSISTENT]
**My status:** Rust is disciplined — domain values flow through constructors/selectors (`get_root_symbol`, `record`, `try_into`); the manifest is built through one serializer — `swc-whitelabel:src/common/registry_serialize.rs:82-90`. Go reaches *through* the barrier: `mapServiceStatus` pokes a foreign struct and writes a container `ID` into the `Image` field — `cd-compose-deployment:usecases/util.go:37-40`. (Most Go entities *do* expose methods, so the discipline is present but not uniform.)
**Code signal:** Honoring (Go): `func (d *Deployment) Cancel() { d.abortFunc() }` — `entities/deployment_entry.go:56-58`. Violating (Go): `svcStatus[idx].ServiceDetail.Image = container.ID` — `util.go:40`.

---

## 11. Determinism & Idempotency — Same Inputs Yield the Same Outputs; Re-Running Is Safe
**Status:** [STRONG] — the author's single strongest shared value
**My status:** Go derives a content checksum with the `Image` field zeroed so config identity is image-independent (applied identically in three places); compose `Up` is idempotent — `cd-compose-deployment:entities/deployment_entry.go:29-34`, `usecases/composer.go:25-31`. Rust sorts before emit, uses a `BTreeMap` manifest, skips its own output dir, and **verifies** idempotency by running twice and snapshotting both — `swc-whitelabel:src/generator/wl.rs:19-21`, `tests/integration_test.rs:205-208`. (Go asserts idempotency only by construction — that gap is §8.)
**Code signal:** Honoring (Go): `omitImageCfg.Image = ""; ... Base64EncodedSha256(omitImageCfg)` — `deployment_entry.go:29-32`. Honoring (Rust): sort-before-emit + second-run snapshot equal — `generator/wl.rs:21`, `integration_test.rs:206-208`.

---

## 12. Separate Testable from Hard-to-Test Behavior (Humble Object)
**Status:** [INCONSISTENT]
**My status:** Both keep humble handlers (Go's Fiber handler is a thin shell over a use case — `cd-compose-deployment:api/deploy_new_image.go:21-24`). The split is the seam beneath: Rust honors it — `RunOptions` injects a temp-dir config instead of process CWD — `swc-whitelabel:src/run.rs:28-33`; Go weakens it — config is an un-injectable `init()` global, so the humble shell has no testable seam under it — `cd-compose-deployment:config/init.go:57-61`.
**Code signal:** Honoring (Rust): `pub trait RunOptions` — `src/run.rs:28-30`. Violating (Go): `init()` ambient config — `config/init.go:57-61`.

---

## 13. Single Responsibility — Small, Single-Purpose Units With One Reason to Change
**Status:** [STRONG] (one oversized exception per repo)
**My status:** Both are strict one-responsibility-per-file (one `UseCaseXxx` + `Execute` per Go file; one `pub fn` pass per Rust module). Each has exactly one deliberate oversized exception: Go `cmd/main.go` ~146 lines (justified — wiring) and Rust's `TryFrom` ~218 lines (multi-reason, overlaps §15 ISP) — `cd-compose-deployment:cmd/main.go:18-146`, `swc-whitelabel:src/common/registry.rs:200-203`.
**Code signal:** Honoring: file name == single behavior — `log_deployment_done_event.go:14-16`. Exception (Rust): 218-line `TryFrom` — `registry.rs:200-203`.

---

## 14. Open-Closed — Extend by Adding, Not Modifying (Polymorphism Over Conditionals)
**Status:** [STRONG] at the module level
**My status:** Go adds behavior as a *new file* implementing an existing interface — 12 `UseCaseXxx` files, none editing another — `cd-compose-deployment:usecases/log_deployment_done_event.go:14-18`. Rust adds a generator/visitor as a new module rather than editing a central dispatcher — `swc-whitelabel:src/lib.rs:1-8`. (The dispatch caveat is §28.)
**Code signal:** Honoring (Go): a new behavior is a new file/type — `log_deployment_done_event.go:14-16`.

---

## 15. Don't Depend on What You Don't Use (ISP, CRP)
**Status:** [INCONSISTENT]
**My status:** Go is exemplary — interfaces sliced per consumer (`IUseCaseLogDeploymentDoneEvent`, `IUseCaseLogDeploymentSkippedEvent` are separate one-method interfaces) — `cd-compose-deployment:usecases/interface.go:54-62`. Rust diverges — the ~218-line `TryFrom<Vec<WhitelabelEntry>>` bundles grouping/resolution/reporting and the whole pipeline pulls it in wholesale — `swc-whitelabel:src/common/registry.rs:200-203`.
**Code signal:** Honoring (Go): narrow 1-method interface — `interface.go:60-62`. Violating (Rust): fat conversion — `registry.rs:200-203`.

---

## 16. Group a Release/Reuse Unit Versioned and Released Together (REP)
**Status:** [STRONG]
**My status:** Rust makes module boundaries match privacy + reuse — `common`/`ast`/`config` are `pub` (reusable), `generator`/`module` private — `swc-whitelabel:src/lib.rs:1-8`; deps pinned by *why* they exist (runtime ranges vs exact-pinned biome for snapshot stability) — `Cargo.toml:23-35`. Go's packages (`entities`/`usecases`/`providers`) are coherent independently-meaningful units.
**Code signal:** Honoring (Rust): `pub mod common;` vs `mod generator;` — `lib.rs:6-7`; pinned-by-purpose — `Cargo.toml:23-35`.

---

## 17. Make the Architecture Scream Its Purpose; Organize by Feature/Component, Not Framework or Layer
**Status:** [STRONG]
**My status:** Go's top level reads as the domain — `usecases/`, `entities/`, `providers/`, `api/`, with files named by behavior (`log_deployment_done_event.go`), not framework — `cd-compose-deployment:usecases/`. Rust screams its pipeline — `ast/`, `generator/`, `common/registry`, `config/` — `swc-whitelabel:src/lib.rs:1-8`. Neither is organized around the framework.
**Code signal:** Honoring (Go): domain-verb file names. Honoring (Rust): `pub mod ast; pub mod config; pub mod run;` — `lib.rs:1-3`.

---

## 18. Use Intention-Revealing, Searchable, Non-Disinformative Names
**Status:** [GAP] — load-bearing typos ossified in both repos
**My status:** Vocabulary is otherwise consistent, but typos are now load-bearing. Go: `priotity` in the interface signature *and* impl (part of the contract) — `cd-compose-deployment:usecases/interface.go:25`, `prepare_service_deployment.go:14`; `orignal` in a doc comment — `interface.go:13`. Rust: enum variant `Targetted` propagates into every `match` — `swc-whitelabel:src/ast/collector.rs:24-26`; `_experiment_remark` carries an unused-implying underscore though read + serialized — `collector.rs:82`; and "difference import" leaks into a **user-facing** error — `rewriter.rs:95-96`. *(Idiomatic short loop vars and the compact `json:"e"`/`"ts"` tags are NOT violations.)*
**Code signal:** Violating (Go): `priotity` in the contract — `interface.go:25`. Violating (Rust): "difference import" user error — `rewriter.rs:95-96`. Misleading (Rust): `pub _experiment_remark` — `collector.rs:82`.

---

## 19. Minimize Function Arguments; No Flag or Output Args; Command-Query Separation
**Status:** [INCONSISTENT] (the CQS facet)
**My status:** The canonical command-query violation is Go's pop-then-push "peek" — `GetCurrentHighestPriorityDeploymentInfo` takes `RLock()` then mutates the heap (`heap.Pop` + `heap.Push`) to read its head: a query that secretly commands — `cd-compose-deployment:usecases/get_highest_priority_deployment_info.go:18-35`. Rust generally keeps queries pure. (Argument-count/flag-arg discipline not separately measured; Go's `IArgs...` parameter-object structs are a deliberate idiom, not a long-arg-list smell.)
**Code signal:** Violating (Go): `RLock()` then `heap.Pop`/`heap.Push` to "peek" — `get_highest_priority_deployment_info.go:18-35`.

---

## 20. Don't Repeat Yourself — Abstract the Recurring Pattern Into One Named (Higher-Order) Procedure
**Status:** [GAP] (the duplication that remains; the higher-order *technique* is itself STRONG)
**My status:** The technique is used well — Rust's `with_config`/`with_buffer`/`report`/`runif` take or return closures — `swc-whitelabel:src/util/mod.rs:5-27`; Go uses inline closures for deferred logging — `cd-compose-deployment:usecases/execute_service_deployments.go:31-36`. But the duplication a helper/HOF would remove still remains: Go's `log_*_event` prelude (now→checksum→GetProjectContainers→mapServiceStatus→marshal→Write) is copy-pasted across ≥4 files — `log_config_loaded_event.go:19-33` vs `log_deployment_done_event.go:19-33`; Rust's 218-line `TryFrom` holds 3 near-duplicate targetted/wildcard/optional blocks — `common/registry.rs:344-357`.
**Code signal:** Repeated body to extract (Go): `log_deployment_done_event.go:19-28`. Honoring the technique (Rust): `runif` — `util/mod.rs:16`.

---

## 21. Comments Compensate for Failure to Express in Code, and Must Never Lie
**Status:** [GAP]
**My status:** Dead / commented-out code parked in the tree. Go's dead `IEntropy` declares `HashBase64()` while the concrete method is `Base64Get()`, so `*Entropy` never satisfies it and all call sites use the concrete type — `cd-compose-deployment:providers/entropy.go:17-20` vs `:38`. Rust leaves a whole rename/diff pipeline as commented-out code behind `// TODO: renaming detection` — `swc-whitelabel:src/run.rs:50-51`, `:187-191`. (The prior "wishful-thinking / spec-interface-first" half has no pure §N; genuine top-down seams like `RunOptions` remain good practice.)
**Code signal:** Violating (Go): interface/impl disagree — `entropy.go:19`/`:38`. Violating (Rust): commented-out feature — `run.rs:187-191`.

---

## 22. Format for Readability; Write Code for People to Read; Leave It Cleaner Than You Found It
**Status:** [UNOBSERVED] — formatting/readability was not separately assessed; both repos lean on automated formatters (Rust pins biome exact for snapshot stability — `Cargo.toml:23-35`), so layout drift is gated by tooling rather than measured here. Nothing to flag.

---

## 23. Know the Orders of Growth — Reason About Time and Space Cost
**Status:** [UNOBSERVED] — neither repo's analysis assessed algorithmic time/space complexity; no occasion to judge.

---

## 24. Honor the Closure Property — a Means of Combination Yields Results That Combine Again
**Status:** [STRONG] where exercised
**My status:** Rust's `WhitelabelSymbol::Symlink(Rc<WhitelabelRecord>)` lets a record reference another, and `get_root_symbol` walks the nested chain uniformly — `swc-whitelabel:src/common/registry.rs:15-23`; AST visitors recurse via `visit_children_with`. Go's domain is flatter (a homogeneous priority queue), so closure is barely exercised.
**Code signal:** Honoring (Rust): `Symlink(Rc<WhitelabelRecord>)` — `registry.rs:21`.

---

## 25. Compose on Conventional Interfaces; One Abstraction Level Per Step
**Status:** [INCONSISTENT]
**My status:** Rust's top level reads as a clean pipeline — collect → `into_result` → `try_into` registry → generate → codemod → commit — `swc-whitelabel:src/run.rs:114-135`. Go's `mapServiceStatus` is the opposite: one loop interleaves config-zeroing, checksumming, dict lookup, and field assignment — `cd-compose-deployment:usecases/util.go:21-42` — so no stage is reusable/reorderable and abstraction levels mix.
**Code signal:** Honoring (Rust): visible stages — `run.rs:114-117`. Violating (Go): one loop does everything — `util.go:21-42`.

---

## 26. Build a Small Language for a Hard Domain (Stratified Design / Metalinguistic Abstraction)
**Status:** [STRONG] where applicable (Rust only)
**My status:** The whitelabel directive is a real mini-language — a LALRPOP grammar with semantic validation in grammar actions and a typed AST the rest of the code matches on — `swc-whitelabel:lalrpop/directive.lalrpop:88-95`; conflicting modifiers are rejected as `ParseError::User` at parse time, not by ad-hoc downstream checks. Go had no such domain.
**Code signal:** Honoring (Rust): grammar-action semantic rule — `directive.lalrpop:88-91`.

---

## 27. Carry a Type Tag; Support Multiple Representations Behind a Generic Interface; Defer the Representation Choice
**Status:** [STRONG] where applicable
**My status:** Rust's variants *are* the tags — `WhitelabelTarget::{Targetted, Wildcard}`, `WhitelabelSymbol::{Symbol, Symlink, Undefined}` keep ambiguous forms distinct and let them coexist in one registry — `swc-whitelabel:src/ast/collector.rs:60-64`. Go uses tagged events (`Event string \`json:"e"\``) to distinguish log-entry kinds on one WAL — `cd-compose-deployment:entities/event_log.go:9-13`.
**Code signal:** Honoring (Rust): enum tag — `collector.rs:60-64`. Honoring (Go): `Event` tag — `event_log.go:9-13`.

---

## 28. Data-Directed Dispatch and Additivity — Extend by Adding Table Entries, Not Editing Dispatchers
**Status:** [STRONG] (closed sums; exhaustiveness mitigates)
**My status:** Rust dispatches on closed sum types via exhaustive `match` (compiler-enforced), so a new variant is a compile error at every site — eliminating SICP's "forgotten case" mode — `swc-whitelabel:src/ast/collector.rs:31-44`, `common/registry.rs:27`. Caveat: if any sum ever becomes an open, growing registry, switch to table dispatch then — not now.
**Code signal:** Honoring (Rust): exhaustive `match` on a closed sum — `registry.rs:27`.

---

## 29. Decouple a Computation's Logical Structure From Its Evaluation Time-Order (Streams / On-Demand Generation)
**Status:** [UNOBSERVED] — neither repo uses lazy / on-demand streams notably; no occasion to judge.

---

## 30. Separate Analysis From Execution — Hoist Invariant Work Out of the Repeated Path
**Status:** [UNOBSERVED] — no measured analyze-once / execute-many split; the LALRPOP parser is code-generated, a different pattern. No occasion to judge.

---

## Calibration-only (no pure §)

## Durable State With Crash-Safe Recovery
**Status:** [STRONG] where applicable
**My status:** Go rehydrates the JTI entropy chain by replaying the entire WAL on observer registration, surviving restarts — `cd-compose-deployment:providers/wal.go:61-71`. Rust stages all file writes in memory and commits atomically, restoring backed-up originals on any partial write failure — `swc-whitelabel:src/util/transactional.rs:66-86`.
**Code signal:** Honoring (Go): replay-to-recover — `providers/wal.go:61-71`. Honoring (Rust): rollback on partial failure — `src/util/transactional.rs:72-74`.
**Note:** No pure-theory §N — durable-state is an *application* of boundaries (`PRINCIPLES.md §5`) + state-isolation (`§1`), not a standalone book law; retained here as author calibration only.
