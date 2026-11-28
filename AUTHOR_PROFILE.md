# Author Profile

Synthesized from two repositories by the same author:
- **cd-compose-deployment** (Go) — a stateful Docker/Compose continuous-deployment controller with WAL-backed event logging, a priority-queue deploy scheduler, and ES256-signed request auth. Path: `.repos/cd-compose-deployment`.
- **swc-whitelabel** (Rust, edition 2024) — an SWC-based codemod/extractor that scans TSX for `whitelabel` directives, builds a registry, generates TS, and rewrites references. Path: `.repos/swc-whitelabel`.

The two stacks are different languages, but the same engineering personality runs through both: a single deliberately-chosen and uniformly-applied error model per repo, strict one-responsibility-per-file module shape with exactly one oversized exception, determinism/idempotency treated as a first-class design goal, reliance on an automated quality gate, and a handful of load-bearing identifier typos that have ossified into the codebase.

## Snapshot — languages, frameworks, dominant idioms (both repos)

**Languages:** Go + TypeScript (cd-compose-deployment); Rust edition 2024 + TSX (codemod target) + LALRPOP grammar DSL (swc-whitelabel).

**Frameworks / key libraries:**
- Go: Fiber v2 (HTTP), Viper (config), docker/compose-go + docker/compose v2 + docker client (orchestration), golang-jwt/jwt v5 (ES256), tidwall/wal (write-ahead log), pkg/errors (wrapping), container/heap (priority queue).
- Rust: swc_core (parse-visit-emit), lalrpop / lalrpop-util (directive parser generator), anyhow (errors), serde / serde_json (config + manifest), insta (snapshot tests), testing::fixture (parameterized tests), biome (dev-only TS formatter for snapshot stability), tempfile + walkdir (hermetic test harness).

**Dominant idioms across both:**
- A single named, consistently-applied error-handling discipline per repo (Go: wrap-and-return at every boundary; Rust: accumulate-then-collapse via `Errorable`).
- Strict module shape: one exported unit per file (Go: `UseCaseXxx` struct + `Execute`; Rust: one `pub fn exec`/`generate` per pass module), each with exactly one notably oversized function.
- Consumer-side abstraction seams: Go segregated `IUseCaseXxx`/`IService` interfaces; Rust `RunOptions` trait + thread-local config accessor closures.
- Determinism-by-construction: content checksums + idempotent compose `Up` (Go); sort-before-emit + `BTreeMap` manifest + skip guards + idempotency verified in a test (Rust).
- Parameter-object structs over long positional argument lists (Go `IArgs...`; Rust ctor structs).
- Lean on one automated gate instead of broad unit tests (Go: ~30-linter golangci-lint, zero tests; Rust: `cargo clippy -D warnings` + insta snapshots).

## Conventions

### AGREE vs DIVERGE matrix

| Dimension | Verdict | Detail |
|---|---|---|
| Error handling | AGREE on shape, DIVERGE on philosophy | Both pick ONE deliberate, named, uniformly-applied model and keep intentional crash/exit paths. Go = fail-fast, wrap-at-every-boundary with `pkg/errors.Wrap(err, "<CalledFunc>")`. Rust = batch-diagnostics: `Errorable` visitors push into a `Vec` and collapse via `into_result()` only at the end. |
| Naming | AGREE | Both: consistent role/domain vocabulary AND recurring **load-bearing typos**. Go: `priotity`, `orignal`. Rust: `Targetted` (enum variant), `existings_whitelabel` (module), `_experiment_remark` (a read+serialized field whose leading underscore wrongly signals "unused"). |
| Module shape | AGREE | Strict single-responsibility units + abstraction seams, each repo with exactly ONE oversized exception: Go `cmd/main.go` (~146-line manual composition root), Rust `TryFrom<Vec<WhitelabelEntry>> for WhitelabelRegistry` (~218 lines). |
| Testing | **DIVERGE (sharpest split)** | Go = **zero** `*_test.go`; lint config explicitly excludes test files; correctness rests entirely on golangci-lint. Rust = snapshot testing (`insta`) as the **sole** strategy, fixture autodiscovery, error cases snapshotted first-class, idempotency asserted by a second run. Shared meta-value: trust an automated gate over hand-written asserts. |
| Determinism / idempotency | **AGREE (strongest)** | First-class in both. Go: content checksums (image field zeroed before hashing), idempotent `Up` with RecreateDiverged/Never, WAL entropy chain. Rust: sort-before-emit, `BTreeMap` manifest, output-dir skip guards, `is_already_imported`, forward-slash path normalization. Bleed-through difference: Rust **verifies** idempotency in a test; Go asserts it only by construction. |
| Dependency style | AGREE on ambient config + hand-rolled wiring, **DIVERGE on testability** | Both: no DI framework, third-party libs behind thin wrappers, ambient/global config. Go config = package-level `init()` globals (`AppConfig`, `auth.PublicKey`) that panic on missing env and are hard to override in tests. Rust config = thread-local singletons (`env::CONFIG`, `TxFS::TX_FS`) PLUS a `RunOptions` trait seam tests inject through — a deliberately testable version of the same ambient-state idea. |

### Per-dimension notes
- **Error handling:** Go has 55 `Wrap` call-sites vs 11 `fmt.Errorf` (the latter reserved for leaf/sentinel errors); HTTP handlers translate to `fiber.NewError` with explicit status. Rust prefixes user-facing errors with the producing module (`[Rewriter]`, `[SymbolScanner.visit_import_decl]`). Both keep exactly one or two intentional hard-stop paths (Go: startup `panic`; Rust: `main.rs` `process::exit(1)`, `env::with_config` `.expect("FATAL...")`).
- **Determinism caveat (Go):** checksums depend on `encoding/json` field ordering of third-party structs — stable per build but not contractually guaranteed across library versions.

## Recurring strengths

- **Deliberate, uniformly-applied error model (both).** Go builds a readable call-chain breadcrumb by wrapping with the callee name at every boundary — `cd-compose-deployment:usecases/log_deployment_done_event.go:30-33`. Rust accumulates all diagnostics and surfaces them at once via a shared trait — `swc-whitelabel:src/common/errorable.rs:5-17`.
- **Determinism / idempotency as a design goal (both).** Go zeroes the image field before hashing so config identity is image-independent, rejecting stale configs — `cd-compose-deployment:entities/deployment_entry.go:29-34`. Rust sorts entries before emit and uses a `BTreeMap` manifest for stable JSON — `swc-whitelabel:src/generator/wl.rs:19-21`, `swc-whitelabel:src/common/registry_serialize.rs:82-90`.
- **Durable state with crash-safety (both).** Go rehydrates the JTI entropy chain by replaying the entire WAL on observer registration, surviving restarts — `cd-compose-deployment:providers/wal.go:61-71`. Rust stages all writes in memory and commits atomically with best-effort rollback of backed-up originals on partial failure — `swc-whitelabel:src/util/transactional.rs:66-86`.
- **Decoupling via interface/trait seams (both).** Go injects narrow `IUseCase*` interfaces so `api/` is independent of usecase implementations — `cd-compose-deployment:usecases/interface.go:23-32`. Rust abstracts config provision behind `RunOptions` so tests inject a temp-dir config instead of process CWD — `swc-whitelabel:src/run.rs:28-33`.
- **Trust in an automated quality gate (both).** Go deliberately enables ~30 linters incl. gosec/wrapcheck/errcheck as the primary gate — `cd-compose-deployment:.golangci.yaml:60-62`. Rust runs `cargo clippy -- -D warnings` in CI and treats snapshot diffs as the gate (`swc-whitelabel` CI workflows; see `tests/integration_test.rs:185-189`).
- **Faithful domain semantics (Rust standout).** The resolver reimplements tsconfig `paths` rules — exact-match-before-wildcard and longest-prefix-wins — rather than a naive prefix replace — `swc-whitelabel:src/util/resolver.rs:57-61`.
- **Security-conscious request auth (Go standout).** ES256 JWT verification with explicit nbf/exp presence checks, a bounded token window, optional body-checksum binding, and rolling-entropy JTI for replay defense — `cd-compose-deployment:api/auth/verify.go:50-56`.

## Recurring weaknesses / smells

- **Load-bearing identifier typos (both).** Go: `priotity` in interface + impl signatures, `orignal` in a comment — `cd-compose-deployment:usecases/interface.go:23-29`. Rust: `Targetted` enum variant (and all matches), `existings_whitelabel` module, `_experiment_remark` field whose underscore wrongly implies unused — `swc-whitelabel:src/ast/collector.rs:80-83`, `swc-whitelabel:src/ast/collector.rs:24-27`. A misspelling even leaks into a user-facing error: "difference import" — `swc-whitelabel:src/ast/rewriter.rs:95-96`.
- **One oversized function amid otherwise small ones (both).** Go: `cmd/main.go` is a ~146-line hand-wired composition root — `cd-compose-deployment:cmd/main.go:18-22`. Rust: `TryFrom<Vec<WhitelabelEntry>>` is ~218 lines — `swc-whitelabel:src/common/registry.rs:200-203`.
- **Copy-paste duplication across parallel branches (both).** Go: every `log_*_event.go` shares a near-identical now→checksum→GetProjectContainers→mapServiceStatus→marshal→Write prelude with copy-pasted wrap strings — `cd-compose-deployment:usecases/log_config_loaded_event.go:19-33` vs `cd-compose-deployment:usecases/log_deployment_done_event.go:19-30`. Rust: the giant `TryFrom` holds three near-duplicate targetted/wildcard/optional blocks — `swc-whitelabel:src/common/registry.rs:344-357`. (Note: the *families* themselves are deliberate; the duplicated body is the real target — see Deliberate Idioms.)
- **Dead / unused abstraction carried in the tree (both).** Go: `IEntropy` declares `HashBase64()` but the concrete method is `Base64Get()`, so `*Entropy` never satisfies it and all call sites use the concrete type — `cd-compose-deployment:providers/entropy.go:17-20`. Rust: the entire rename/diff pipeline is written but gated behind `#[allow(unused)]` with commented-out call sites (`// TODO: renaming detection`) — `swc-whitelabel:src/run.rs:50-51`.
- **Rough non-startup failure handling (both, different flavor).** Go turns recoverable conditions into process crashes: a logging-write error or unexpected type assertion in the background deploy loop / a GET handler calls `panic()` — `cd-compose-deployment:usecases/execute_service_deployments.go:100-103`. Rust silently blanks an entire generated file (returns `""`) when one record's symlink chain fails to resolve a root symbol — `swc-whitelabel:src/generator/wl.rs:33-35`.
- **Concurrency hazards (Go-specific).** `GetCurrentHighestPriorityDeploymentInfo` takes `RLock()` but mutates the shared heap via `heap.Pop`/`heap.Push` (pop-then-push to "peek"), racing under a read lock — `cd-compose-deployment:usecases/get_highest_priority_deployment_info.go:17-35`. `copylocks` is excluded in lint config with a TODO rather than fixed, despite mutex-bearing structs flowing by value — `cd-compose-deployment:.golangci.yaml:81-84`.
- **Mutable global config hard to override (Go-specific).** Config is loaded into a package-level `AppConfig` global in two `init()` funcs (panic if `HOST_COMPOSE_WORKING_DIR` unset) — `cd-compose-deployment:config/init.go:57-61`. (Contrast Rust, which makes the same ambient-config idea testable via `RunOptions` — this is a DIVERGENCE, not a shared smell. Do NOT flag Rust's thread-local config as this weakness.)
- **No tests at all (Go-specific).** Zero `*_test.go` for a stateful controller with concurrency, a priority queue, and crypto — `cd-compose-deployment:.golangci.yaml:16-18`. (This is the testing DIVERGENCE; Rust is the opposite.)
- **Likely field-assignment bug (Go-specific).** `mapServiceStatus` writes the container's `ID` into `ServiceDetail.Image`, so event logs report a container ID where an image string is expected — `cd-compose-deployment:usecases/util.go:37-40`.
- **Minor test smell (Rust-specific).** Self-referential `impl AsRef<TestWorkspace> for TestWorkspace` returning `&self`, plus `provide_config().unwrap()` called twice to read two fields (redundant re-deserialization) — `swc-whitelabel:tests/integration_test.rs:115-119`.
- **Defensive dead branch, low priority (Rust-specific).** `WhitelabelTargets::push` silently no-ops on the `Wildcard` variant; since the grammar rejects mixing `*` with `for=` (`ForOrWildcardConflict`), this path appears unreachable and reads as a swallowed no-op rather than an explicit invariant assertion — `swc-whitelabel:src/ast/collector.rs:37-44`. (Already known; label honestly if surfaced.)

## Deliberate idioms — NOT defects (do NOT flag in review)

These are intentional, consistently-applied choices. Flagging them as bugs/anti-patterns is a false positive.

**cd-compose-deployment (Go):**
- **One exported `UseCaseXxx` type per file**, each embedding a shared base (`*DeploymentUseCase` / `*EventLogUseCase`) and exposing a single `Execute`; file name == the exported behavior. Applied across ~14 files. Do NOT flag as over-splitting/fragmentation. — `usecases/log_deployment_done_event.go:14-18`.
- **Segregated consumer-side interface files** (`usecases/interface.go`, `api/services/interface.go`) grouping `IUseCaseXxx`/`IService` away from impls — intentional interface segregation. Do NOT flag as "interface defined away from impl." — `usecases/interface.go:44-49`.
- **Event-log use cases** that build an `entities.*EventEntry`, `json.Marshal` it, and `Write` to an `io.Writer` WAL (logger typed as `io.Writer` so the provider is swappable). The family is an event-sourcing pattern, not duplication-to-merge (only the shared prelude body is a refactor target). — `usecases/interface.go:18-21`.
- **WAL provider wrapping tidwall/wal with an entropy observer** hashing every record (rolling commitment for JTI replay protection). The entropy coupling is the design; the observer registration is not surprising. — `providers/wal.go:27-34`.
- **Checksum over service config with the `Image` field zeroed** so config identity is image-tag-independent — core staleness-detection logic, explicitly commented, applied identically in three places. Must NOT be "simplified" away. — `entities/deployment_entry.go:29-34`.
- **`IArgs...` parameter-object structs** passed to constructors/handlers/`Execute` instead of long positional lists. Consistent ergonomic choice; do NOT flag as "struct with only-used-once fields." — `usecases/execute_service_deployments.go:19-25`.
- **Abbreviated JSON tags** (`json:"e"`, `"ts"`, `"prj_chksm,omitempty"`) are an intentional compact-log choice, not a clarity bug. — `entities/event_log.go:9-13`.

**swc-whitelabel (Rust):**
- **Custom `Errorable<T>` trait** (accumulate errors in a `Vec`, collapse via `into_result()`, `format_multiple_errors` joins). Do NOT flag the per-visitor `errors: Vec<...>` field or the helper as redundant/unidiomatic — it is the intentional batch-diagnostics model. — `src/common/errorable.rs:5-17`.
- **insta snapshot testing as the sole strategy** (yaml entries, formatted-TS output, error-string snapshots), driven by `#[fixture(glob)]`. Do NOT flag the absence of `assert_eq` unit tests or inline expected values. — `tests/collector_test.rs:59-63`.
- **LALRPOP grammar** for the directive mini-language, with grammar-level semantic validation (`ForOrWildcardConflict` / `WildcardOrOptionalConflict`) raised as `ParseError::User`. Do NOT flag the generated parser or the lenient separator/quote rules as over-engineering. — `lalrpop/directive.lalrpop:88-92`.
- **Committed lalrpop-generated parser** (`src/ast/parser/directive.rs`, ~1945 lines, sha3 header) with NO `build.rs`; lalrpop is dev-dep only. Do NOT flag this file's size/style/`#[allow(...)]` clutter — it is machine-generated and intentionally vendored. — `src/ast/parser/directive.rs:1-2`.
- **SWC visitor pattern:** `Visit` for read passes, `VisitMut` + `noop_visit_mut_type!()` for in-place rewrites, always calling `visit_(mut_)children_with`. Do NOT flag the mutable-state visitor structs or manual node reconstruction (`DUMMY_SP`, `Box::new`) as anti-patterns — idiomatic SWC. — `src/ast/rewriter.rs:130-133`.
- **Thread-local singletons** for ambient config + write buffer (`env::CONFIG`, `TxFS::TX_FS`) via `with_config`/`with_buffer` closures. An intentional ergonomics-vs-purity trade buying per-thread test isolation. Do NOT reflexively demand DI at each `with_config` call site. (Honest cost: a runtime panic if uninitialized.) — `src/config/env.rs:64-72`.
- **String-builder code generation** (`push_str`/`format!` with raw string literals, no template engine), emitting TS with JSDoc + AUTO-GENERATED banners. Do NOT flag manual assembly as "should use a templating library." — `src/generator/wl.rs:23-24`.
- **Config-gated `report()`/`runif()` closures + emoji-rich CLI output.** Logging is suppressed in `--file-name-only` mode so machine output stays clean; the closure form defers formatting. Do NOT flag the emoji or closure-wrapped `println!`s as noise. — `src/util/mod.rs:5-14`.
- **Edition-2024 let-chains** (`if let A && let B && cond`) for nested AST destructuring (~20 uses). Do NOT flag as needing nested-match refactors — an intentional, edition-enabled readability choice. — `src/ast/scanner.rs:117-123`.
- **Two-tier dependency pinning:** runtime deps use caret/wildcard ranges; dev/test biome crates are exact-pinned (`=0.5.7`) under an explicit `# Strictly pin biome crates` comment to prevent formatter drift from breaking snapshots. Do NOT flag the strict pins or the mixed policy as inconsistent. — `Cargo.toml:23-35`.

## Evidence index

| Topic | repo:file:lines | Snippet |
|---|---|---|
| error-handling (Go wrap-at-boundary) | cd-compose-deployment:usecases/composer.go:28-34 | `checksum, err := utils.Base64EncodedSha256(omitImageCfg)` / `return nil, errors.Wrap(err, "utils.Base64EncodedSha256")` |
| error-handling (Go HTTP translate) | cd-compose-deployment:api/deploy_new_image.go:21-24 | `return fiber.NewError(fiber.StatusBadRequest, err.Error())` |
| error-handling (Go sentinel fmt.Errorf) | cd-compose-deployment:usecases/execute_service_deployments.go:59-64 | `return &u.Project, fmt.Errorf("GetServiceDeploymentQueue: %w", err)` |
| error-handling (Rust Errorable trait) | swc-whitelabel:src/common/errorable.rs:5-13 | `pub trait Errorable<T = ()> { fn into_result(self) -> Result<T>;` |
| error-handling (Rust collapse-at-end) | swc-whitelabel:src/ast/scanner.rs:26-32 | `if !self.errors.is_empty() { return Err(anyhow!("{}", self.format_multiple_errors(&self.errors)));` |
| error-handling (Rust intentional panic) | swc-whitelabel:src/config/env.rs:70-72 | `.expect("FATAL: Config not initialized on this thread!");` |
| error-handling (Rust exit at boundary) | swc-whitelabel:src/main.rs:52-57 | `Err(e) => { eprintln!("Error: {:?}", e); process::exit(1)` |
| naming (Go typo priotity) | cd-compose-deployment:usecases/interface.go:23-29 | `Execute(serviceName entities.ServiceName, priotity uint64, ref string, image string)` |
| naming (Go compact JSON tags) | cd-compose-deployment:entities/event_log.go:9-13 | `Event string \`json:"e"\`` / `Timestamp time.Time \`json:"ts"\`` |
| naming (Rust misleading underscore) | swc-whitelabel:src/ast/collector.rs:80-83 | `pub _experiment_remark: String,` |
| naming (Rust typo Targetted) | swc-whitelabel:src/ast/collector.rs:24-27 | `enum WhitelabelTargets { Targetted(Vec<String>), Wildcard, }` |
| naming (Rust typo in user error) | swc-whitelabel:src/ast/rewriter.rs:95-96 | `"[Rewriter] refused to proceed, found a name {} but difference import @{}"` |
| function-size (Go composition root) | cd-compose-deployment:cmd/main.go:18-22 | `func main() { clnt, err := client.NewClientWithOpts(...)` |
| function-size (Rust oversized TryFrom) | swc-whitelabel:src/common/registry.rs:200-203 | `impl TryFrom<Vec<WhitelabelEntry>> for WhitelabelRegistry {` |
| module-shape (Go one-type-per-file) | cd-compose-deployment:usecases/log_deployment_done_event.go:14-18 | `type UseCaseLogDeploymentDoneEvent struct { *EventLogUseCase }` |
| module-shape (Rust pub-fn-per-pass + privacy) | swc-whitelabel:src/lib.rs:1-8 | `pub mod ast;` ... `mod generator;` / `mod module;` |
| abstraction (Go segregated interfaces) | cd-compose-deployment:usecases/interface.go:23-32 | `IUseCasePrepareServiceDeployment interface { Execute(...) (*entities.Deployment, error) }` |
| abstraction (Go dead IEntropy) | cd-compose-deployment:providers/entropy.go:17-20 | `type IEntropy interface { Update([]byte) error; HashBase64() string }` |
| abstraction (Rust RunOptions seam) | swc-whitelabel:src/run.rs:28-33 | `pub trait RunOptions { fn provide_config(&self) -> Result<WhitelabelConfig>; }` |
| abstraction (Rust thread-local buffer) | swc-whitelabel:src/util/transactional.rs:21-31 | `pub fn with_buffer<F, R>(f: F) -> R where F: FnOnce(&mut TxFS) -> R` |
| determinism (Go image-zeroed checksum) | cd-compose-deployment:entities/deployment_entry.go:29-34 | `omitImageCfg := *cfg; omitImageCfg.Image = ""` |
| determinism (Go content hash helper) | cd-compose-deployment:utils/sha256.go:11-19 | `func Base64EncodedSha256(structured any) (string, error) { data, err := json.Marshal(structured)` |
| determinism (Rust sort-before-emit) | swc-whitelabel:src/generator/wl.rs:19-21 | `let mut sorted = entries; sorted.sort_by(|a, b| a.key.cmp(&b.key));` |
| determinism (Rust BTreeMap manifest) | swc-whitelabel:src/common/registry_serialize.rs:82-90 | `let mut manifest: BTreeMap<String, ManifestEntry> = BTreeMap::new();` |
| determinism (Rust skip output dir) | swc-whitelabel:src/run.rs:82-85 | `if path.to_string_lossy().contains(cfg.output_dir.as_str()) { continue; }` |
| idempotency (Rust verified by test) | swc-whitelabel:tests/integration_test.rs:205-208 | `// Idempotent test` ... `assert_snapshot!(fixture_name.to_string(), idempt_output);` |
| durable-state (Go WAL replay recovery) | cd-compose-deployment:providers/wal.go:61-71 | `for i := firstWalIndex; i <= lastWalIndex; i++ { data, err := ww.logger.Read(i)` |
| durable-state (Rust txn-FS rollback) | swc-whitelabel:src/util/transactional.rs:66-86 | `if let Err(write_err) = fs::write(&path, new_content) { ... let _ = fs::write(&backup_path, original_content);` |
| state-mutation (Go RLock-while-mutating) | cd-compose-deployment:usecases/get_highest_priority_deployment_info.go:17-35 | `u.RLock(); ... highestPItem := heap.Pop(queue); ... heap.Push(queue, highestPDeployment)` |
| state-mutation (Go global config init) | cd-compose-deployment:config/init.go:57-61 | `func init() { workingDir := viper.GetString(envHostComposeWorkingDir); if len(workingDir) == 0 { panic(...) }` |
| state-mutation (Rust thread-local init) | swc-whitelabel:src/config/env.rs:55-61 | `pub fn init(config: WhitelabelConfig) -> Result<()> { CONFIG.with(|c| { *c.borrow_mut() = Some(config); });` |
| robustness (Go panic in bg/handler) | cd-compose-deployment:usecases/execute_service_deployments.go:100-103 | `err = args.LogDeploymentDoneEvent.Execute(...); if err != nil { panic(err) }` |
| robustness (Go panic type-assert) | cd-compose-deployment:entities/deployment_table.go:49-52 | `asserted, ok := x.(Deployment); if !ok { panic(fmt.Sprintf("Given x is of type %s, not Deployment", ...)) }` |
| robustness (Rust silent whole-file blank) | swc-whitelabel:src/generator/wl.rs:33-35 | `let Some((symbol, import_path, _)) = defined.get_root_symbol() else { return "".into();` |
| concurrency (Go copylocks suppressed) | cd-compose-deployment:.golangci.yaml:81-84 | `# TODO: Copylock, should fix this.` / `- text: "copylocks:"` |
| field-bug (Go ID into Image) | cd-compose-deployment:usecases/util.go:37-40 | `svcStatus[idx].ServiceDetail.Image = container.ID` |
| duplication (Go event-log prelude A) | cd-compose-deployment:usecases/log_config_loaded_event.go:19-33 | `t := time.Now(); projectChecksum, err := utils.Base64EncodedSha256(prj)` |
| duplication (Go event-log prelude B) | cd-compose-deployment:usecases/log_deployment_done_event.go:19-30 | `t := time.Now(); projectChecksum, err := utils.Base64EncodedSha256(prj)` |
| duplication (Rust TryFrom near-dup block) | swc-whitelabel:src/common/registry.rs:344-357 | `grouped_entries.entry(target.clone()).or_default().entry(entry.key.clone()).insert_entry(WhitelabelRecord {` |
| dead-code (Rust gated rename pipeline) | swc-whitelabel:src/run.rs:50-51 | `// TODO: renaming detection` / `// let _existing_whitelabel_scanner = module::existings_whitelabel::load(&cm);` |
| tests (Go none, lint skips tests) | cd-compose-deployment:.golangci.yaml:16-18 | `# Include test files or not.` / `tests: false` |
| tests (Go strong linter set) | cd-compose-deployment:.golangci.yaml:60-62 | `- gosec` / `- wrapcheck` / `- dupl` |
| tests (Rust fixture autodiscovery) | swc-whitelabel:tests/integration_test.rs:168-177 | `#[fixture("tests/fixtures/integrations/**/whitelabel.config.json")]` |
| tests (Rust error-as-snapshot) | swc-whitelabel:tests/integration_test.rs:185-189 | `if let Err(e) = wl_extractor::run::run(x) { assert_snapshot!(fixture_name.to_string() + "-error", e);` |
| test-smell (Rust self-referential AsRef) | swc-whitelabel:tests/integration_test.rs:115-119 | `impl AsRef<TestWorkspace> for TestWorkspace { fn as_ref(&self) -> &TestWorkspace { return &self; } }` |
| idiom (Go IArgs param-object) | cd-compose-deployment:usecases/execute_service_deployments.go:19-25 | `type IArgsExecuteServiceDeployments struct { ComposeAPI api.Service; ServiceName entities.ServiceName; ...}` |
| idiom (Go WAL+entropy observer) | cd-compose-deployment:providers/wal.go:27-34 | `func (ww *WalWriter) Write(data []byte) (int, error) { ... if ww.entropy != nil { err = ww.entropy.Update(data)` |
| idiom (Rust committed lalrpop parser) | swc-whitelabel:src/ast/parser/directive.rs:1-2 | `// auto-generated: "lalrpop 0.23.1"` / `// sha3: e525ae28...` |
| idiom (Rust SWC VisitMut) | swc-whitelabel:src/ast/rewriter.rs:130-133 | `impl VisitMut for WhitelabelRewriter<'_> { noop_visit_mut_type!();` |
| idiom (Rust let-chains) | swc-whitelabel:src/ast/scanner.rs:117-123 | `if let Pat::Ident(ident) = &decl.name && let name = ident.id.sym.to_string()` |
| idiom (Rust string-builder codegen) | swc-whitelabel:src/generator/wl.rs:23-24 | `output.push_str("\nexport class whitelabel implements WhitelabelConfig {\n");` |
| idiom (Rust config-gated report) | swc-whitelabel:src/util/mod.rs:5-14 | `pub fn report<F>(f: F) where F: FnOnce() { env::with_config(|cfg| { if !cfg.output_file_name_only {` |
| dependency-style (Rust two-tier pinning) | swc-whitelabel:Cargo.toml:23-35 | `[dev-dependencies]` ... `# Strictly pin biome crates` |
| security (Go ES256 nbf/exp + window) | cd-compose-deployment:api/auth/verify.go:50-56 | `if claims.ExpiresAt == nil || claims.NotBefore == nil { return fiber.NewError(...) }` |
| domain-fidelity (Rust tsconfig resolve) | swc-whitelabel:src/util/resolver.rs:57-61 | `// TypeScript Rule: Longest prefix match wins!` |
