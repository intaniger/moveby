# PRINCIPLES.md — Pure Software-Craft Principles (the Code-Review Gate)

A deduplicated, author-agnostic synthesis of the principles taught across *Clean
Architecture*, *Clean Code*, and *Structure and Interpretation of Computer Programs*.
This is **pure theory** — it depends only on the books and reads as true for *any*
codebase; it carries **no** author/team/repository calibration (that is a separate
concern in `PRINCIPLES.calibrated.md`). It is the **criteria / gate** that
`.claude/CODE_REVIEW.md` checks code against (Prime Directive #1, "the book is the
standard"): per principle a reviewer reads the `§N`, the `Tag`, the `Source`, and the
`Review check`.

**Tags — the only severity axis (intrinsic, judged from the consequence the book ties
to a violation, never from how often it is violated):**

- **[BLOCKING]** — a violation should block the merge: correctness, safety,
  durable-state integrity, security, or load-bearing architectural erosion.
- **[ADVISORY]** — design quality / maintainability / preference; raise it, but it
  does not by itself stop a merge.

Ordering is deterministic: all **[BLOCKING]** first, then all **[ADVISORY]**; within a
tag, by primary source (Clean Architecture → Clean Code → SICP) then ascending chapter.

---

## 1. Segregate Mutability; Prefer Functional, Side-Effect-Free Expression
**Tag:** [BLOCKING]
**Source:** Clean Architecture (Ch. 6 Functional Programming) (p. 49–56; PDF p. 77–84) + Clean Code (Ch. 3 Functions — "Have No Side Effects" / "Output Arguments") (p. 44–45; PDF p. 75–76) + SICP (§3.1.3 The Costs of Introducing Assignment) (PDF p. 217)
**Review check:** A function named/used as a query (a "compute," "get," "check," "validate," "is/has") that also mutates — writes a field, a parameter, or a global, or calls an initializer/setter — with no such effect in its name; mutable state scattered across the codebase instead of confined to a small, explicitly-mutating region; an output parameter (`appendFooter(s)`) instead of a returned value.

**Principle:** Assignment is a discipline to be rationed, not a default. SICP shows the cost concretely: once a variable can be reassigned it is no longer a name for a value, the substitution model and referential transparency break, "equals can be substituted for equals" fails, and reasoning about the program becomes "drastically more difficult" — while two evaluations of an assignment-free procedure with the same arguments always yield the same result. Clean Architecture generalizes the same fact to the system: every race condition, deadlock, and concurrent-update bug traces to a mutable variable, so the architectural move is *Segregation of Mutability* — keep purely functional, immutable components large and push as much processing into them as possible, draining code out of the few components that must mutate (and guarding those, e.g. with transactional memory). The books pull in tension on how far to go — SICP/Clean Architecture toward eliminating assignment, Clean Code accepting that state must sometimes change — and Clean Code resolves it: state changes are allowed but must be *honest and owned* ("if your function must change the state of something, have it change the state of its owning object"); the unforgivable thing is the *hidden* side effect, the "lie" that produces temporal couplings and order dependencies.

**Do**
- Default to expressions that compute a new value from inputs and return it; treat each reassignment/mutation as a cost you must justify, not a free move.
- Concentrate all required mutation in a small, named, explicitly-mutating region and keep the rest of the code a pure, immutable core — push as much processing as possible into that core.
- Make any unavoidable state change discoverable from the function's name and signature (a `swap!`/`initializeSession`/`set` *verb*), so a caller never loses data by trusting a name that hid an effect.
- When a function must change state, change the state of its *owning object* and return through the result, not through an output parameter.
- Preserve referential transparency where you can — write code so that the same inputs deterministically give the same output, so callers may safely substitute equals for equals.
- Guard the few genuinely-shared mutable variables with a deliberate discipline (transaction/compare-and-swap/lock), since unprotected shared mutation is the source of concurrency defects.

**Don't**
- Don't hide a mutation inside a function whose name promises only a query — the `checkPassword` that silently calls `Session.initialize()` is the canonical "side effects are lies" smell.
- Don't pass an output argument to be filled in (`appendFooter(s)`); arguments read as inputs, and an output one forces a double-take at the signature.
- Don't let a state-changing call masquerade as a value in a predicate (`if (set("username","unclebob"))`) — a mutating call read as a question hides the effect and reads ambiguously as verb-or-adjective.
- Don't scatter mutable variables across many components; diffuse mutation multiplies the places a value can change (aliasing) and the bugs you must hunt.
- Don't rely on the order of successive assignments for correctness — imperative reassignment forces "should I set this before or after that?" reasoning that simply does not arise in assignment-free code.
- Don't reach for shared mutable state as a convenience when an immutable value or an event/transaction log would carry the same information without the concurrency hazard.

> *Failure mode:* A function trusted as a pure query silently mutates shared or owned state, creating a temporal coupling — call it out of the implied order and data is lost or corrupted; meanwhile diffuse, unprotected mutation across components yields order-dependent results, aliasing surprises, and race/deadlock/concurrent-update bugs that are difficult to locate because reasoning by substitution no longer holds.

---

## 2. Liskov Substitution Principle
**Tag:** [BLOCKING]
**Source:** Clean Architecture (Ch. 9 LSP: The Liskov Substitution Principle) (p. 77–82)
**Review check:** A consumer that branches on the concrete type behind an interface — `instanceof`, a `startsWith("acme")` / type-tag check, "is this Rectangle actually a Square?" — or a subtype whose override breaks a guarantee the base type makes (e.g. a `setWidth` that silently also mutates height, so `assert(r.area() == 10)` fails for the derived type but passes for the base).

**Principle:** A subtype must be usable through the base type's interface without the caller changing behavior: per Liskov's defining property, for every object of the subtype there must be a base-type object such that *"the behavior of P is unchanged when"* one is substituted for the other. Inheritance and any shared interface — a Java interface, duck-typed classes, or services answering one REST contract — only conform when every implementation honors the contract the consumer relies on; the Square/Rectangle case violates it because the base allows width and height to vary independently while the subtype forbids it. Beyond guiding inheritance, LSP scales to architecture: when implementations are not substitutable the only defenses pollute the system with type-detecting special cases.

**Do**
- Make every subtype or implementation honor the full behavioral contract of the interface it stands behind, so any caller works against the abstraction without knowing the concrete type.
- Treat a shared interface (class hierarchy, duck-typed set, or common REST/service contract) as a promise all implementors must keep identically — same fields, same semantics, same invariants.
- Before deriving a type, confirm the subtype preserves the base type's guarantees (the assertions a caller may legitimately make); if it cannot, model it as a sibling, not a subtype.
- When implementations genuinely differ, absorb the variation in data or configuration (e.g. a config table keyed by type that maps to per-type formats) rather than in branching code.

**Don't**
- Don't make a caller inspect the concrete type — no `instanceof`, no `startsWith`/tag checks, no `if`-ladder added to "detect whether the Rectangle is, in fact, a Square."
- Don't override a base operation so it weakens or contradicts a guarantee the base provides (the canonical `Square` that mutates both width and height through `setWidth`).
- Don't let one rogue implementation diverge from the shared contract (the dispatcher that abbreviates `destination` to `dest`) and then patch around it with a special case.
- Don't hard-code a specific implementation's name or quirk into shared logic — it breeds mysterious errors and security breaches and multiplies with every new exception.

> *Failure mode:* A single non-substitutable implementation forces type-detecting special cases into the consumers; these `if`-by-type branches metastasize as new variants appear, and the system's architecture gets *"polluted with a significant amount of extra mechanisms"* — with the hard-coded type checks themselves opening the door to obscure bugs and security breaches.

---

## 3. Depend on Abstractions; Wire Concretions Only at Main, Toward Stable Abstractions (DIP)
**Tag:** [BLOCKING]
**Source:** Clean Architecture (Ch. 11 *DIP: The Dependency Inversion Principle*, p. 87–91; Ch. 14 *Component Coupling*, p. 117–131; Ch. 26 *The Main Component*, p. 231–237) + Clean Code (Ch. 10 *Classes*, p. 147–151; Ch. 11 *Systems*, p. 153–160; Ch. 17 *Smells and Heuristics*, p. 291–292)
**Review check:** A high-level / policy module's `import`/`use`/`#include` names a *volatile concrete* class; a `new` of a volatile concretion sits outside `main` or a factory; a dependency arrow points "up" (stable component → unstable one); a base class mentions a derivative's name; a class hard-codes and constructs its own collaborator (`x = new ConcreteImpl(...)`) instead of receiving it.

**Principle:** The most flexible systems are those whose source-code dependencies refer only to abstractions, not to concretions: high-level policy must not depend on low-level detail — rather, detail depends on policy (Clean Architecture Ch. 11; Clean Code Ch. 10, "our classes should depend upon abstractions, not on concrete details"). The rule targets *volatile* concretions — modules under active change — not stable ones like a language's `String` or OS facilities, which are tolerated precisely because they will not change; DIP violations cannot be eliminated entirely, only gathered into a small concrete region. At the component scale the same law reappears as two metrics: dependencies should run in the direction of stability (SDP) and a component should be as abstract as it is stable (SAP), and "the SAP and the SDP combined amount to the DIP for components … dependencies run in the direction of abstraction" (Clean Architecture Ch. 14). The unavoidable concrete dependencies — construction and wiring — are confined to `Main`, the dirtiest, lowest-level component, which creates the factories/strategies and injects dependencies into the system, then hands control to the abstract high-level policy (Clean Architecture Ch. 26; Clean Code Ch. 11, "separate the startup process … from the runtime logic").

**Do**
- Point source-code dependencies at interfaces / abstract types; have policy depend on an abstraction that detail then implements (e.g. a `Portfolio` depends on a `StockExchange` interface, not on a concrete exchange).
- Inject collaborators through constructor arguments or setters so a class is a passive recipient of its dependencies, never their locator or builder.
- Confine construction and wiring of volatile concretions to `Main` (or modules it calls) and to factories; let `Main` build the graph and pass control inward, so dependency arrows cross the boundary pointing away from `Main`.
- Arrange components so the more-stable, more-abstract ones are depended upon and the volatile ones do the depending — keep `I` (instability) decreasing in the direction of dependency.
- Treat the few irreducible concrete dependencies (stable platform/library types) as acceptable, and isolate any remaining volatile ones into a small, separate concrete component.

**Don't**
- Refer to, derive from, or override a *volatile concrete* class from high-level code; "never mention the name of anything concrete and volatile" in policy modules.
- Hard-code construction inside business logic (`service = new MyServiceImpl(...)` lazy-init), mixing the startup/wiring concern into runtime logic.
- Let a stable, high-value component hang a dependency on a flexible, volatile one — an arrow pointing "up" from stable to unstable violates the SDP and makes the volatile module hard to change.
- Place high-level policy in concrete, hard-to-extend components, or strand abstract interfaces with no implementors (the Zones of Pain and Uselessness).
- Have a base class name or reach into its derivatives; base concepts must stay independent of the lower-level concepts that specialize them.

> *Failure mode:* A change to a low-level, volatile detail forces recompilation and breakage to ripple *upward* into the high-level policy that should have been insulated from it; modules designed to be easy to change become rigid because harder-to-change code depends on them, and components that are stable yet concrete (the Zone of Pain) cannot be extended or substituted, making the system untestable in isolation and resistant to change.

---

## 4. Acyclic Dependencies — No Cycles in the Component Graph (ADP)
**Tag:** [BLOCKING]
**Source:** Clean Architecture (Ch. 14 Component Coupling) (p. 112–119)
**Review check:** A back-edge in the module/component dependency graph — module A depends on B which (transitively) depends back on A, or an `import`/`use` that points "up" toward a higher-level component; mutually-importing modules that cannot be built, tested, or released independently.

**Principle:** The component dependency graph must be a directed *acyclic* graph: "Allow no cycles in the component dependency graph." Components are nodes and dependency relationships are directed edges; from any starting component it must be impossible to follow the edges and arrive back at that same component. A cycle fuses the components it touches into one de-facto mega-component — they must all use exactly the same release and be built and tested together — which produces the "morning after syndrome," makes isolated unit testing impossible, and grows build difficulty geometrically with the number of modules. The structure is not designed top-down up front; it evolves with the system, so cycles must be continuously monitored for and broken the moment they appear.

**Do**
- Keep the whole inter-component dependency structure a DAG: from any component, no path of dependency edges may lead back to it.
- Partition the system into independently releasable components so each team/module can adopt a new release on its own schedule instead of integrating everything at once.
- When a needed edge would close a cycle, break it by applying the Dependency Inversion Principle — introduce an interface the upstream component owns and have the would-be dependency implement it, inverting the edge.
- Alternatively break a cycle by extracting the class(es) the two components both depend on into a new component that both then depend on (no edge between the original two).
- Monitor the graph continuously as it "jitters" and grows; treat any newly introduced cycle as something to break immediately.
- Let the component structure evolve bottom-up with the logical design rather than fixing it top-down at project start.

**Don't**
- Add a dependency that lets you trace a path from a component back to itself, even transitively.
- Let two components import each other (directly or through a chain) so they can no longer be released or unit-tested in isolation.
- Force every developer to integrate against the exact same release of one another's components because a cycle has merged them into one unit.
- Try to design the full component dependency diagram before any classes exist — you cannot know the reusable elements or common-closure groupings yet and will create cycles.
- Leave a discovered cycle in place on the assumption the structure is fixed; the structure is volatile and must be re-checked as it grows.

> *Failure mode:* A dependency cycle silently fuses the components into one large unit that must be released and tested together, triggering the "morning after syndrome"; a simple unit test now drags in unrelated components, there is likely no correct build order at all, and build/integration cost grows geometrically as modules are added.

---

## 5. Draw Architectural Boundaries; Keep Details on the Outside as Plugins
**Tag:** [BLOCKING]
**Source:** Clean Architecture (Ch. 17 Boundaries: Drawing Lines, PDF p. 187–201; Ch. 15 What Is Architecture?, PDF p. 163–173; Ch. 24 Partial Boundaries, PDF p. 244–248; Ch. 27 Services: Great and Small, PDF p. 267–276; Ch. 29 Clean Embedded Architecture, PDF p. 283–300; Ch. 30 The Database Is a Detail, PDF p. 305–311; Ch. 31 The Web Is a Detail, PDF p. 313–318; Ch. 32 Frameworks Are Details, PDF p. 319–326; Ch. 34 The Missing Chapter, PDF p. 331–347) + Clean Code (Ch. 8 Boundaries, PDF p. 144–152)
**Review check:** Core/policy/domain code importing or naming a detail — a SQL/ORM symbol, an HTTP/web type, a framework annotation (`@Autowired`), a device register, an `RTOS` call, or a raw third-party collection (`Map`) — threaded through use-case signatures; a dependency arrow pointing from policy toward a detail instead of the reverse; a concrete implementation class left `public` so anything can bind to it directly.

**Principle:** A system decomposes into *policy* (the business rules — where the value lives) and *details* (databases, the web, UI, frameworks, the OS, the processor, third-party packages — the mechanisms that merely let humans and machines talk to the policy). Architecture is the art of drawing boundary lines between them so the details become replaceable plugins and all source-dependency arrows point inward, toward the policy — the database, web, and framework knowing about the business rules, never the reverse. The goal is to keep premature, detail-level decisions out of the core and deferrable for as long as possible, because coupling policy to a detail (or to a framework's base classes) is a one-directional marriage that makes the core fragile and untestable. A boundary is a *seam*, not a topology: a process or service split is not itself a boundary (services stay coupled through the data they share), and a real boundary is one across which a change cannot propagate, enforced where possible by the compiler — not by discipline alone.

**Do**
- Split each system into policy and details, then arrange components so every source-dependency arrow crosses the boundary pointing inward toward the business rules (Dependency Inversion), making the detail a plugin to the core.
- Put each detail behind an interface the *core* owns and the detail implements: a data-access interface for the database, a HAL/PAL/OSAL for hardware/processor/OS, a wrapper or Adapter for a third-party package — so the core depends on something you control.
- Define the interface as the one "you wish you had," shaped to the core's needs (e.g. store/read name/value pairs), and confine knowledge of the detail (SQL, device registers, vendor C extensions, a `Map`) to a very few outer files.
- Defer detail decisions: develop and test the policy with no database, web server, framework, or target hardware running, choosing the mechanism at the latest responsible moment.
- Enforce the boundary mechanically — give implementation classes the most restrictive access modifier (package-protected / `internal`) and let the compiler forbid policy→detail references; treat `Main` (or firmware) as the one dirty place allowed to know the framework/registers.
- Make the policy testable off the detail: provide a seam / substitution point (fake, in-memory, off-target stub) so use-case logic runs without the real database, framework, or hardware; cover a new boundary with learning/boundary tests.
- For a real cross-cutting feature, run the boundary *through* a service into components that follow the Dependency Rule, not merely *between* services.

**Don't**
- Let domain/use-case code know or care about a detail: don't pass ORM rows or a raw boundary type (`Map`) through public APIs, sprinkle `@Autowired` (or vendor `acmetypes.h`/device registers) across business objects, or derive your Entities from a framework's base classes — "Don't marry the framework"; derive proxies kept in plugin components instead.
- Reverse the arrow — never make the business rules depend on the database, the web/GUI, or the framework; the database and the web are I/O devices, so violating device independence here is the same 1960s mistake.
- Mistake a topology for an architecture: don't treat a three-tier layout, a microservice/SOA suite, or a service boundary as architectural decoupling — the decoupling fallacy is that services sharing a data record stay strongly coupled and can't change independently.
- Adopt the heavy mechanism prematurely (a server-farm three-tier scheme, an enterprise SoA, an RDBMS in the core "for marketing") and pay its full cost in code with no boundary benefit; bolt such a mechanism onto the side behind a narrow channel instead of into the core.
- Make every type `public`: that turns packages into mere folders, lets anything instantiate a concrete implementation, and collapses every "architecture" into an undefended big ball of mud.
- Stand up a *partial* boundary (Strategy/Facade with no reciprocal interface) and then neglect it — without enforcement, backchannel dependencies cross the line the wrong way and the separation rots until it's a chore to restore.

> *Failure mode:* A detail decision metastasizes into the core — the schema, web framework, RTOS, or vendor toolchain bleeds into the business rules — so a change to any detail (new DB, new look-and-feel, framework upgrade, new processor) forces edits and full-system regression testing across the whole codebase, the policy can no longer be tested in isolation, and the system ossifies into a big ball of mud whose pieces can no longer evolve independently.

---

## 6. Dependencies Point Inward — Policy Above Detail, Entities Above Delivery Mechanisms (The Dependency Rule)
**Tag:** [BLOCKING]
**Source:** Clean Architecture (Ch. 22 The Clean Architecture) [+ Clean Architecture (Ch. 19 Policy and Level) + Clean Architecture (Ch. 20 Business Rules)]  (p. 202–209, 183–187, 190–194)
**Review check:** A higher-level/inner module — an entity, use case, or business-rule type — that imports, names, subclasses, or accepts a lower-level/outer thing: a framework class (`HttpRequest`), a DB row or schema type, a SQL string, an ORM entity, or a concrete I/O device; or a request/response model that derives from a framework interface or holds an Entity reference.

**Principle:** Source code dependencies must point only inward, toward higher-level policy: "Nothing in an inner circle can know anything at all about something in an outer circle," not even by name (p. 203). A component's *level* is its distance from the system's inputs and outputs — the farther from I/O, the higher the level — and in a good architecture low-level components are designed to depend on high-level ones, decoupling source dependencies from data flow and coupling them to level instead (Ch. 19, p. 184–186). Business rules sit at the top: Entities embody enterprise-wide Critical Business Rules and know nothing of UI, database, or frameworks; application-specific Use Cases "control the dance of the Entities" and depend on Entities, while Entities never depend on use cases (Ch. 20, p. 190–193). Where the flow of control must run outward (a use case invoking a presenter or database), resolve the apparent contradiction with the Dependency Inversion Principle — define an interface (an output/data-access port) in the inner circle and have the outer circle implement it — so the compile-time dependency still points inward against the runtime flow (p. 206).

**Do**
- Place an interface/port (database gateway, output boundary) in the inner circle and implement it in the outer one, so dependencies cross inward even when control flows outward.
- Keep Entities and use cases as plain objects with zero dependency on UI, database, web server, or any framework, so they are testable without those externals in place.
- Pass only simple, isolated data structures (plain structs, DTOs, or function arguments) across a boundary, always in the form most convenient for the inner circle.
- Assign each module a level by its distance from inputs/outputs, and group policies that change for the same reason and at the same time into the same component.
- Confine all SQL, framework glue, and I/O detail to the outermost layers, where they "can do little harm," and treat them as plugins to the core.

**Don't**
- Mention the name of any class, function, variable, or data format declared in an outer circle from inside an inner circle.
- Pass an Entity object, a database row structure, or a framework-generated format inward across a boundary — it forces the inner circle to know about the outer one.
- Let a request/response model derive from a framework type (e.g., `HttpRequest`/`HttpResponse`) or hold a reference to an Entity, indirectly binding the use case to those dependencies.
- Write the high-level routine to call lower-level routines directly (the `writeChar(translate(readChar()))` shape), making policy depend on I/O.
- Let a framework, the database, or the web ("a delivery mechanism — an I/O device") dictate or dominate the structure of the core business rules.

> *Failure mode:* A trivial, urgent change to a low-level detail — a database schema, a web page format, a swapped framework — propagates inward and breaks or forces recompilation of the high-level business rules that should have been immune to it; and because the core can no longer be exercised without the UI, DB, and web server present, the business rules cannot be unit-tested in isolation.

---

## 7. Fail Loud at the Boundary — Handle Errors, Edge Cases, and Nulls Correctly, Never Silently
**Tag:** [BLOCKING]
**Source:** Clean Code (Ch. 7 Error Handling) + Clean Code (Ch. 17 Smells and Heuristics)  (pp. 103–112, 290–304)
**Review check:** A failure path that the caller can silently ignore — a returned error code, a returned `null`, a swallowed/empty `catch`, an unchecked boundary or corner case, or a function that can hand back a value its callers will dereference without guarding.

**Principle:** Error handling is a first-class, *separate* concern that must be visible and impossible to skip, not folded silently into the happy path. Report a failure by throwing (a typed exception carrying enough context to name the operation and the kind of failure), not by returning an error code the caller may forget to check or a `null` that explodes later as a `NullPointerException` "from the depths of your application"; "All it takes is one missing null check to send an application spinning out of control." Prove behavior at every boundary and corner case rather than trusting intuition, and never disable a safety (a failing test, a compiler warning) to make code appear to pass. Where aborting is the wrong response, model the absence explicitly with a Special Case object or empty collection so the normal flow stays clean — the goal is loud, well-placed handling, not handling that is merely absent.

**Do**
- Throw an exception (prefer unchecked) to signal an error, so the failure cannot be silently dropped and the calling code's logic stays separate from its error handling.
- Attach context to every exception: an informative message naming the operation that failed and the type of failure, enough to log and diagnose it.
- Wrap a third-party / boundary API in your own thin adapter that translates its errors into one common exception type you control.
- Find and test every boundary condition and corner case; write a test for each instead of trusting that the function "will work."
- Encapsulate each boundary condition in one named place (e.g. a `nextLevel` variable) so the `+1`/`-1` logic is not scattered and re-derived.
- When the caller need not abort, return a Special Case object or an empty collection that satisfies the normal flow, removing the special-case branch entirely.

**Don't**
- Don't report errors with return codes or status flags the caller must remember to check — it clutters the caller and the check is easy to forget.
- Don't return `null`; it foists null-checks onto every caller and one missed check crashes the program. Throw or return a Special Case object / empty collection instead.
- Don't pass `null` into a function unless an API demands it; forbid it by default so a `null` argument unambiguously signals a bug.
- Don't swallow an exception or leave an empty/dead `catch` (the `catch` block of a `try` that never throws) — that hides the failure and rots into dead code.
- Don't override a safety to get green: no turning off failing tests "to fix later," no silencing compiler warnings to force a build.
- Don't assume the easy case is the only case — the first query match is not necessarily the only match; don't be lazy about the precision of a decision.

> *Failure mode:* A failure slips past an unchecked return code, a swallowed `catch`, or a returned `null` and surfaces far from its origin — a `NullPointerException` from deep in the call stack, silently corrupted or empty output, or an untested corner case that confounds the algorithm — turning a local, diagnosable error into a remote, hard-to-trace one.

---

## 8. A Design Must Be Verifiable — It Runs All Its Tests, Kept Clean (FIRST)
**Tag:** [BLOCKING]
**Source:** Clean Code (Ch. 12 Emergence, p. 171–176; Ch. 9 Unit Tests, p. 121–133)
**Review check:** A change lands with no test exercising it; a suite that is skipped, slow, or order-dependent; tests sharing mutable state so one sets up the next; a pass/fail you can only learn by reading a log or diffing two files; sloppy, duplicated, multi-concept test code held to a lower bar than production code.

**Principle:** A design is not finished until the system it produces is *verifiable* — comprehensively tested and passing all its tests all of the time; "a system that cannot be verified should never be deployed" (Ch. 12, p. 172), and making code testable is what pushes it toward small, single-purpose classes, low coupling, and high cohesion (SRP, DIP). But the tests only deliver that safety if they are kept as clean as production code: dirty tests are "equivalent to, if not worse than, having no tests" because they rot, get abandoned, and take the freedom-to-change with them (Ch. 9, p. 123–124). The bar for *clean* is FIRST — Fast, Independent, Repeatable, Self-Validating, Timely — with one deliberate carve-out: test code may relax memory/CPU efficiency (the Dual Standard, p. 129–130) but never cleanliness.

**Do**
- Treat a behavior as undone until an automated test verifies it, and run the whole suite continuously so the design stays demonstrably correct.
- Keep tests fast so they get run often, and self-validating with a plain boolean pass/fail — no log-reading or file-diffing to interpret a result.
- Make each test independent and repeatable in any environment: no shared setup between tests, runnable in any order, no network or environment dependency.
- Write tests in a timely fashion — just before the production code that makes them pass — so the production code is designed to be testable.
- Hold test code to production-code cleanliness (clear names, small functions, no duplication) and test one concept per test; the Dual Standard permits relaxing only efficiency, never clarity.

**Don't**
- Merge code whose correctness rests only on manual checking, a throwaway driver, or "I saw it work once."
- Let tests depend on each other or on external state, so a single failure cascades and hides downstream defects.
- Ship a suite that is slow (so it stops being run) or that requires a human to eyeball output to decide pass/fail.
- Grant tests a "quick and dirty" license — poorly named, tangled, duplicated — on the excuse that they merely need to cover the code.
- Cram many unrelated concepts and assertions into one test so a reader must reverse-engineer what each section verifies.

> *Failure mode:* An unverifiable system gets deployed on paper-only confidence; meanwhile dirty tests grow too costly to maintain, get discarded, and with them goes the freedom to change — developers fear edits, stop refactoring, and the production code rots.

---

## 9. Defend Shared Mutable State in Concurrent Code
**Tag:** [BLOCKING]
**Source:** Clean Code (Ch. 13 "Concurrency", PDF p. 208–221) + SICP (§3.4 "Concurrency: Time Is of the Essence", PDF p. 279–293)
**Review check:** A read-modify-write or check-then-act on data reachable by more than one thread/process performed outside a single lock/critical section — or shared mutable state with no confinement, no copy, and no serializer guarding it; also: locks on multiple shared resources acquired in inconsistent order.

**Principle:** When two or more threads can mutate the same state, the result of a computation depends on the *interleaving* of operations, not just on the code — introducing assignment forces time into the model, and "the result of evaluating an expression depends not only on the expression itself, but also on whether the evaluation occurs before or after these moments" (SICP §3.4). A statement that looks atomic (an increment, `set! balance (- balance amount)`) is really access-compute-write, so a competing process can change the value *between* the access and the assignment, producing a lost update or torn state; SICP's bank example shows this as a catastrophic failure in which money is not conserved, and Clean Code's shared-counter shows two threads "step on each other" to return a wrong id. The defense is the same across both books: keep mutable shared data confined and minimal, prefer copies/read-only data so there is nothing to share, and where sharing is unavoidable make each read-modify-write a single serialized critical section so no other process can observe or alter the state mid-update. Because the bug surfaces only on rare interleavings, it typically passes every test run, which is precisely why it must block a merge rather than be deferred.

**Do**
- Confine shared mutable state to the smallest possible scope and the fewest possible places that update it; partition data into independent per-thread subsets so threads can run as if no other thread exists (Clean Code, "Limit the Scope of Data" / "Threads Should Be as Independent as Possible", PDF p. 181–182).
- Avoid sharing in the first place: hand threads copies or read-only data, collect per-thread results in those copies, and merge in one thread (Clean Code, "Use Copies of Data", PDF p. 181–182).
- Make every read-modify-write on shared state a single atomic/serialized unit, so the value cannot change between the access and the assignment that depends on it (SICP, "Serializing access to shared state", PDF p. 283).
- Keep each critical section as small as the correctness requirement allows — guard exactly the shared access and no more (Clean Code, "Keep Synchronized Sections Small", PDF p. 185).
- When more than one operation on a shared object must combine atomically, lock the whole composite operation (client-side, server-side, or via an adapter), not each sub-operation separately (Clean Code, "Beware Dependencies Between Synchronized Methods", PDF p. 185; SICP exchange example, PDF p. 288–290).
- When a single operation locks multiple shared resources, acquire them in a consistent global order to prevent two processes from each holding what the other needs (SICP, "Deadlock", PDF p. 291).
- Isolate concurrency-handling code from ordinary logic so the guarding has one reason to change and is easy to audit (Clean Code, "Single Responsibility Principle", PDF p. 181).

**Don't**
- Don't treat an increment, swap, or `balance := balance - amount` as atomic — it is access, compute, then write, and another process can interleave between those steps (SICP, PDF p. 280; Clean Code "Challenges", PDF p. 180).
- Don't test-then-act on shared state (check a balance, then withdraw) without holding the guard across both steps; the value can be invalidated in the gap (SICP, PDF p. 280).
- Don't scatter the mutation of shared data across many sites — each unguarded site silently breaks all the others, and the duplicated guarding is a DRY violation (Clean Code, "Limit the Scope of Data", PDF p. 181).
- Don't enlarge a critical section to "be safe"; extending synchronization beyond the minimal shared access increases contention without adding correctness (Clean Code, "Keep Synchronized Sections Small", PDF p. 185).
- Don't combine two independently-guarded operations on a shared object and assume the pair is safe — guarding each method individually does not make the sequence atomic (Clean Code, PDF p. 185; SICP, PDF p. 288).
- Don't acquire locks on multiple resources in process-dependent order; mismatched ordering stalls each process forever, waiting on the other (SICP, "Deadlock", PDF p. 291).

> *Failure mode:* A lost update or torn read corrupts durable shared state — money vanishes, a counter returns a duplicate, balances stop summing — through a rare interleaving that is non-reproducible and survives every test run, so the defect ships and manifests only intermittently under production load.

---

## 10. Data as a Contract Behind Abstraction Barriers — Reach Data Only Through Selectors/Constructors; Keep Behavior With Its Data
**Tag:** [BLOCKING]
**Source:** SICP (§2.1.3 What Is Meant by Data?) + SICP (§2.1.2 Abstraction Barriers) + Clean Code (Ch. 6 Objects and Data Structures) + Clean Code (Ch. 17 Smells and Heuristics — G36: Avoid Transitive Navigation)  (SICP §2.1.2–2.1.3; Clean Code pp. 93–100, 306)
**Review check:** A caller reads or writes another type's representation directly — naming concrete fields (`a.x`, `s.side`), chaining through intermediates (`a.getB().getC().doSomething()`, the "train wreck"), or steering a value through bare getters/setters instead of one published operation; a type exposes its internals while also carrying behavior (the hybrid).

**Principle:** A datatype is not its storage layout but a *contract*: a set of selectors and constructors together with the conditions they must satisfy — SICP shows that `cons`/`car`/`cdr` are fully defined by "for any objects `x` and `y`, if `z` is `(cons x y)` then `(car z)` is `x` and `(cdr z)` is `y`," independent of any representation. Reach a value's parts only through that contract, so the concrete representation stays behind an *abstraction barrier* confined to a few interface procedures and can change (e.g. reducing a fraction at construction vs. at selection time) without touching any client. Clean Code sharpens the same rule for objects: hiding implementation "is about abstractions," not a layer of getters/setters — expose operations that manipulate the *essence* of the data, and keep behavior bundled with the data it needs. The books agree on the invariant while differing on form (SICP's free selector/constructor procedures over a representation vs. Clean Code's preferred objects that hide data and own behavior); Clean Code resolves the tension via its data/object anti-symmetry — both pure forms are legitimate, but a *hybrid* that exposes fields *and* adds behavior is "the worst of both worlds."

**Do**
- Define each type by its selectors/constructors plus the conditions they must uphold, and reach the value only through them — never through the underlying representation (SICP §2.1.3).
- Confine every dependence on a representation to that one interface, so the concrete layout can be swapped with no change to client code (SICP §2.1.2).
- Hide a value's structure behind operations that express its essence, choosing the interface deliberately rather than reflexively pushing variables out through getters/setters (Clean Code Ch. 6).
- Where an operation must preserve an invariant across parts, expose it as a single atomic operation (e.g. set paired coordinates together) instead of independent setters (Clean Code Ch. 6).
- Talk only to immediate collaborators: ask one object to *do something* rather than navigating through the objects it returns (Clean Code Ch. 6 Law of Demeter; Ch. 17 G36).
- For pure data with no behavior, keep it a plain data structure with public fields — and keep that role unmixed (Clean Code Ch. 6 data/object anti-symmetry).

**Don't**
- Assume anything about a value beyond what its published selectors/constructors guarantee, or read/write its concrete fields from outside (SICP §2.1.2–2.1.3; Clean Code Ch. 6).
- Chain calls through intermediate return values (`a.getB().getC()…`) — the train wreck / transitive navigation that makes architecture rigid because callers know the whole object graph (Clean Code Ch. 6 "Train Wrecks"; Ch. 17 G36).
- "Blithely add getters and setters," exposing private variables as if public and forcing clients to manipulate the parts independently (Clean Code Ch. 6).
- Build a hybrid that both exposes its data (public fields or pass-through accessors/mutators) and carries significant behavior — the worst-of-both-worlds smell (Clean Code Ch. 6 "Hybrids").
- Scatter knowledge of one representation across many modules, so a representation change forces edits everywhere (SICP §2.1.2).

> *Failure mode:* The representation leaks into its callers, so a change to the internal layout ripples through every site that reached past the interface — invariants the type meant to guarantee are bypassed and silently violated, and a chain of coupled navigations across modules ossifies the architecture against the very change the abstraction barrier existed to absorb.

---

## 11. Determinism & Idempotency — Same Inputs Yield the Same Outputs; Re-Running Is Safe
**Tag:** [BLOCKING]
**Source:** SICP (§3.1.2 The Benefits of Introducing Assignment — Exercise 3.6; §3.1.3 The Costs of Introducing Assignment — Sameness and Change / Pitfalls of Imperative Programming; §3.5 Streams & §3.5.5 Modularity of Functional Programs and Modularity of Objects) (p. 215–221, 296–299, 325–327) + Clean Architecture (Ch. 6 Functional Programming — Immutability and Architecture / Segregation of Mutability / Event Sourcing) (p. 51–55)
**Review check:** Output that varies across runs on identical inputs — the code reads the wall clock, an unseeded RNG, or a global/shared counter; depends on map/set iteration or thread-interleaving order; or a retry/replay/import that double-applies (totals counted twice, rows duplicated) or diverges on the second run.

**Principle:** An operation's observable result must be a function of its declared inputs alone, and re-running it must be safe. SICP states the determinism contract directly: so long as a procedure avoids assignment, "two evaluations of the same procedure with the same arguments will produce the same result," so it "can be viewed as computing mathematical functions" — and a stream `stream-withdraw` "implements a well-defined mathematical function whose output is fully determined by its input," because the functional view lets us "decouple time in our simulated world from the sequence of events that take place during evaluation" (§3.1.3, §3.5.5). The idempotency facet — re-applying an operation reconstructs the same state as applying it once — is the faithful extension the books model via event sourcing, where state is rebuilt by replaying a log so that "nothing ever gets deleted or updated… there cannot be any concurrent update issues" (CA Ch. 6), and via referential transparency, under which an expression may be evaluated any number of times without changing its value. Where the books pull apart — SICP shows assignment *buys* modularity (the hidden-state `rand` generator) before exposing its price — the resolution is the observable guarantee, not the means: assignment is acceptable only where the input→output mapping and replay-safety still hold (a reset-able generator producing "repeatable sequences," Exercise 3.6).

**Do**
- Make the result a pure function of explicit inputs: pass the clock, seed, locale, and environment in as arguments so a re-run with the same arguments returns the same output.
- Iterate in a defined order (sort keys, use an ordered collection) wherever output, serialization, or a hash depends on traversal — never let map/set iteration order leak into the result.
- Keep calls substitutable: a call may be replaced by its result, or evaluated more than once, without changing the program (referential transparency, "equals can be substituted for equals").
- Make repeated application safe — design writes, imports, and message handlers so that applying the same operation or log twice reconstructs the same state as applying it once (replay / event-sourcing safety; safe to retry and cache).
- Fix the result's dependence on a *thing*, not the timing of an *event*: model a changing quantity as the time-history value `x(t)` (a stream of successive states) so logical structure is decoupled from evaluation order.

**Don't**
- Let correctness depend on the order of two effects — SICP's reorder of the two `set!`s in iterative `factorial` "would have produced a different, incorrect result"; identical inputs must not yield order-dependent outputs.
- Read ambient mutable state inside the computation — wall-clock time, an unseeded/global RNG, a process-wide counter, or environment that a caller can't see or reproduce.
- Ship a retry/replay/import path that is not idempotent: re-running double-counts a total, duplicates rows, or diverges from the single-run result.
- Return results whose values or ordering shift with thread interleaving or hash-table layout across runs or machines.
- Treat two objects with the same current state as interchangeable when one carries mutable identity — under change you "cannot determine 'change' without … 'sameness,'" so aliasing turns a later mutation into a result that depends on hidden history.

> *Failure mode:* The computation passes every test yet returns different answers run-to-run or machine-to-machine — a "heisenbug" that reproduces only under a specific clock value, RNG seed, hash seed, or thread schedule — and a retried or replayed operation silently corrupts durable state (double-charged, duplicated, or diverged), because correctness was quietly tied to time, order, or external mutable state instead of to the declared inputs.

---

## 12. Separate Testable from Hard-to-Test Behavior (Humble Object)
**Tag:** [ADVISORY]
**Source:** Clean Architecture (Ch. 4 Structured Programming, pp. 26–32) + Clean Architecture (Ch. 23 Presenters and Humble Objects, pp. 211–215) + Clean Architecture (Ch. 28 The Test Boundary, pp. 249–253)
**Review check:** Logic worth verifying tangled into a hard-to-test shell (GUI/DB/network/framework code) so the suite must drive the slow, volatile outer edge to reach it — or a test class mirroring every production class one-to-one.

**Principle:** Structured programming earns its keep by decomposing a program into small *falsifiable* units — tests "show the presence, not the absence, of bugs," so the design goal is units a test can try to prove incorrect. To get there, apply the Humble Object pattern: split behavior into a *humble* module holding the hard-to-test essence (e.g., a View that only moves data to the screen) and a *testable* module holding the logic stripped out of it (e.g., a Presenter that formats data into a View Model). This split usually coincides with an architectural boundary, and it serves the first rule of design — *don't depend on volatile things* — by keeping verifiable logic off the volatile edge (GUI, database, services). The chapters complement rather than conflict: functional decomposition makes a unit falsifiable, and the Humble Object boundary is where you push the un-falsifiable detail so the rest stays decomposable and stable under test.

**Do**
- Decompose behavior until the part worth verifying is a small unit a test can falsify on its own.
- Push hard-to-test behavior into a humble module stripped to its barest essence, and keep the testable logic in a separate module behind the boundary.
- Locate the testable/non-testable split on an architectural boundary, passing a simple data structure (string/boolean/enum) across it.
- Test business rules through a stable seam or testing API, not by driving volatile outer interfaces (GUI, real database).
- Replace volatile collaborators with stubs or test-doubles so the logic under test runs in isolation.

**Don't**
- Bury verifiable logic inside GUI, database, ORM, or service-listener code that a test can only reach through the slow, volatile edge.
- Let a humble object grow beyond moving data — give it formatting, decisions, or business rules it should not own.
- Couple the test suite to production structure (a test class per production class, a test method per method) so refactoring shatters the tests.
- Depend on volatile things — UIs, frameworks, external services — from the code or the tests that verify core rules.
- Treat tests as outside the system's design; an unowned, fragile suite ends up on the maintenance-room floor.

> *Failure mode:* Logic is reachable only through the volatile edge, so the suite drives the GUI/DB to test business rules; the tests become fragile and structurally coupled (the Fragile Tests Problem), a trivial change breaks hundreds of them, developers stop changing the code to avoid the breakage, and the rigid system's tests are eventually discarded.

---

## 13. Single Responsibility — Small, Single-Purpose Units With One Reason to Change
**Tag:** [ADVISORY]
**Source:** Clean Architecture (Ch. 7 *SRP: The Single Responsibility Principle*, pp. 62–67; Ch. 13 *Component Cohesion*, pp. 104–110; Ch. 16 *Independence*, pp. 148–157) + Clean Code (Ch. 3 *Functions*, pp. 32–39; Ch. 10 *Classes*, pp. 136–147; Ch. 12 *Emergence*, pp. 172–176) + SICP (§1.1.8 *Procedures as Black-Box Abstractions*, web-edition PDF pp. 38–39)
**Review check:** One module holding methods that answer to different actors (e.g. `calculatePay`/`reportHours`/`save` together); a *small* class with two distinct reasons to change; a function whose statements mix abstraction levels or that splits into named `declarations`/`init`/`process` sections; weasel-word names (`Manager`, `Processor`, `Super`) or a class you cannot describe in ~25 words without "and"/"or".

**Principle:** A unit should be cohesive around a *single reason to change* — "cohesion is the force that binds together the code responsible to a single actor" (Clean Architecture). This reads at two scales, and the books are emphatic that they are *not* the same rule: at function scope it is "do one thing / one level of abstraction" (Clean Code, SICP's decomposition into black-box subproblems), while at class and component scope it is the SRP/CCP proper — *responsible to one actor*, which a five-method class can still violate (two reasons to change) and a many-method class can satisfy (one actor). The countervailing force, named honestly, is over-fragmentation: Clean Code's lowest-priority "Minimal Classes and Methods" rule warns that dogmatically splitting until every unit "does one thing" inflates class/method counts, so cohesion — not minimal size — is the real target.

**Do**
- Group into one module only code that serves the same actor and changes for the same reasons; split out a method (or class) the moment it answers to a different actor or a different reason to change.
- Keep functions small and at one level of abstraction, so each reads as a step one level below its own name (the stepdown rule); decompose a larger concept into named, black-box sub-procedures whose callers need not know the implementation.
- Size a class by counting *responsibilities*, not lines: if you cannot give it a concise, weasel-word-free name or a ~25-word description without "and"/"or", it has too many.
- Maximize cohesion — let instance variables be used by many of the methods; when a subset of variables and methods clusters apart, extract it into its own cohesive class.
- Treat over-splitting as a real cost: keep class and method counts pragmatic, since minimizing them is the lowest-priority simple-design rule, subordinate to cohesion and expressiveness.

**Don't**
- Don't equate "does one thing" with the SRP — a function doing one thing is a separate, lower-level rule; a class with one reason to change is the SRP.
- Don't co-locate code that different actors depend on (the payroll `calculatePay`/`reportHours`/`save` class), nor share a helper between actors who will diverge.
- Don't mix high-level policy with low-level detail in one function body, or let it grow nested blocks and `declarations`/`init`/`process` sections — both signal more than one thing.
- Don't leave an oversized "God class" or a small-but-two-reasons class unsplit just because the code already works; finishing means separating concerns, not only passing.
- Don't over-correct into a class/interface per trivial concept; resist dogma that fragments cohesive logic into many tiny units.

> *Failure mode:* Code for two actors sits in one module, so a change made for one actor silently corrupts the other — a tweak to the shared `regularHours()` requested by the CFO's team breaks the COO's hours report, and the bad data is discovered only after it has cost real money.

---

## 14. Open-Closed — Extend by Adding, Not Modifying (Polymorphism Over Conditionals)
**Tag:** [ADVISORY]
**Source:** Clean Architecture (Ch. 8 OCP: The Open-Closed Principle, pp. 69–75) + Clean Code (Ch. 3 Functions, pp. 37–38; Ch. 10 Classes, pp. 147–150; Ch. 17 Smells and Heuristics, p. 299)
**Review check:** A `switch`/if-else chain that dispatches on a type tag or enum — especially the same dispatch shape repeated across several functions — or a new requirement that forces edits to an existing, working class instead of adding a new one. A high-level module whose source mentions a concrete low-level detail it should not know about.

**Principle:** A software artifact "should be open for extension but closed for modification" — its behavior should be extendable without editing the artifact itself, so new requirements arrive as *new* code rather than as risky surgery on code that already works. The mechanism is to choose the axis you expect to vary and close the system against it: type-addition is the common axis, so the default is to replace a type-dispatching conditional with polymorphism (create the subtype's instances once behind a factory, then dispatch through an abstract interface). The books are honest that this is a judgment, not an absolute — a conditional is appropriate where the *operation set*, not the type set, is the volatile axis, since "the cases where functions are more volatile than types are relatively rare." At the class level OCP falls out of extending by subclass and depending on abstractions, not concretes; at the architectural level it is achieved by separating things that change for different reasons (SRP) and then organizing dependency direction (DIP) into a hierarchy of protection where high-level policy is insulated from changes in lower-level detail.

**Do**
- Pick the axis of likely change and close against it: when new *types* are the expected change, dispatch through an abstract interface so a new type is a new class, not an edit (Clean Code Ch. 10, pp. 148–149).
- Replace a type-switch with polymorphism — bury the one factory `switch` that constructs the derivatives behind an inheritance relationship and let the rest of the system call through the base interface (Clean Code Ch. 3, p. 38).
- Apply the ONE SWITCH rule: at most one switch per kind of type-selection, and its cases must create the polymorphic objects that stand in for every other such switch (Clean Code Ch. 17, p. 299).
- Separate responsibilities that change for different reasons (SRP), then point source-code dependencies toward the stable, higher-level component so it is protected from churn in the volatile one (Clean Architecture Ch. 8, pp. 71–73).
- Depend on an abstraction (interface / abstract class), not a concrete detail (DIP), so a client is insulated when the detail changes and stays testable with a stub (Clean Code Ch. 10, pp. 149–150).
- Make the change by adding: write a test that pins the existing behavior, then introduce the new feature as a new subclass/component dropped in place, leaving the closed classes untouched (Clean Code Ch. 10, p. 149).

**Don't**
- Don't write a `switch`/if-else on an employee/shape/type tag that you must reopen and edit every time a new variant is added — that re-edit is the OCP violation (Clean Code Ch. 3, p. 38).
- Don't let the same type-dispatch structure metastasize across many functions (`calculatePay`, `isPayday`, `deliverPay`, …); each copy is another site to change in lockstep (Clean Code Ch. 3, p. 38).
- Don't reach for a `switch` as the reflexive brute-force default before considering polymorphism — most switches exist for that reason, not because the operation axis is genuinely the volatile one (Clean Code Ch. 17, p. 299).
- Don't "open up" a closed, working class to bolt on a new statement type when a new subclass would do — modifying it risks breaking the code already in it (Clean Code Ch. 10, p. 147).
- Don't make a high-level component depend on a low-level detail it should be protected from; invert the dependency with an interface so the arrow points toward the thing you want to keep stable (Clean Architecture Ch. 8, pp. 73–74).

> *Failure mode:* A simple extension forces "massive changes" rippling through artifacts that should have been untouched: every new type reopens the same conditional in many places, edits to working code introduce regressions, and a change in a low-level detail propagates up into high-level policy — the architecture fails to localize change, which Clean Architecture calls a "spectacular failure" of design.

---

## 15. Don't Depend on What You Don't Use (ISP, CRP)
**Tag:** [ADVISORY]
**Source:** Clean Architecture (Ch. 10 ISP: The Interface Segregation Principle) (pp. 83–86) + Clean Architecture (Ch. 13 Component Cohesion) (pp. 106–109)
**Review check:** A consumer reaches into a fat interface, class, module, or component and uses only a slice of it — importing/including/depending on the whole to call one operation — so a change to a part the consumer never touches still forces it to recompile, revalidate, or redeploy.

**Principle:** Software entities should not depend on things they do not directly use. At the class level (ISP), don't make a caller depend on a fat interface when it uses only some of its methods — segregate the interface so each user depends only on the operations it actually calls; otherwise a change to an unused method "will force the user to be recompiled and redeployed, even though nothing that it cared about has actually changed." At the component level this generalizes to the Common Reuse Principle (CRP): "Don't force users of a component to depend on things they don't need" — group classes that are reused together (a container and its iterators), and keep apart classes that aren't tightly bound, so a using component need not be redeployed for a change it doesn't care about. Both reduce to one sound bite — "Don't depend on things you don't need" — but note the honest tension the book names: CRP is an *exclusive* force pulling components smaller, while REP/CCP are *inclusive* forces pulling them larger, and a good architect finds the balance for the team's current concerns rather than maximizing either.

**Do**
- Split a wide interface into role-specific ones so each client declares a dependency on only the operations it invokes.
- Place classes that are genuinely reused together — tightly coupled to the same abstraction — in one component, and split out the rest.
- Trace each dependency edge to a real, exercised use; if a consumer depends on a module that contains more than it needs, narrow the dependency to just that slice.
- Before pulling in a framework or library, check what *it* drags in (its transitive baggage), since "depending on something that carries baggage that you don't need can cause you troubles that you didn't expect."
- Treat the classes inside a depended-on component as effectively inseparable — depend on all or none — and size components so that holds.

**Don't**
- Force a caller to import, include, or implement methods it never uses by routing it through a fat "everything" interface.
- Bundle classes that change for unrelated reasons into one component, coupling unrelated consumers to every release.
- Create a transitive dependency on internals a module exposes but the consumer doesn't use (the System → Framework → Database chain that drags an unwanted database into the system).
- Add a dependency on a whole component to reach a single class within it, then accept the recompile/revalidate/redeploy churn every time the rest of that component changes.
- Over-correct into one-component-per-class, ignoring the REP/CCP pull and generating too many unneeded releases.

> *Failure mode:* A change to code a module never uses still ripples into it — forcing needless recompilation, revalidation, and redeployment of unrelated parts, and dragging unwanted baggage (and its failures) along the dependency edge — inflating the blast radius and release cost of every edit.

---

## 16. Group a Release/Reuse Unit Versioned and Released Together (REP)
**Tag:** [ADVISORY]
**Source:** Clean Architecture (Ch. 13 Component Cohesion — The Reuse/Release Equivalence Principle) (pp. 104–105)
**Review check:** A module/package reused or shared across boundaries that is consumed without a version (pinned to a commit SHA, vendored or copy-pasted snapshot, unversioned local package, no changelog/release notes) — or a component bundling unrelated modules with no single release rationale ("random hodgepodge").

**Principle:** The Reuse/Release Equivalence Principle holds that "the granule of reuse is the granule of release" — code will not, in practice, be reused unless it is tracked through a release process and given release numbers, because reusers need both compatibility guarantees and advance notice of what each new release changes. This has two facets: (a) the unit you offer for reuse must be a numbered, documented, notified release; and (b) the classes and modules grouped into a component must form a cohesive group bound by an overarching theme such that sharing one version number and one set of release documentation "makes sense both to the author and to the users," rather than a "random hodgepodge." The grouping rationale here is *release* cohesion (one version, one set of release docs) — distinct from the Common Closure Principle's "changes for the same reason." The book itself concedes this is "weak advice" because the glue is hard to specify precisely, yet violations are easy to spot: they simply don't "make sense."

**Do**
- Track every reusable or shared unit through a release process and assign it explicit release numbers, so consumers can depend on a named version.
- Produce release documentation and change notifications with each release, so users can make an informed decision about whether and when to integrate it.
- Give a component a single overarching theme or purpose, so its shared version number and release notes make sense to author and users alike.
- Treat the boundary of reuse and the boundary of release as the same boundary — package, version, and document together what you intend to be consumed together.
- Make every class and module in a component releasable together as one cohesive group.

**Don't**
- Don't expect code to be reused when it is offered without release numbers, a release process, or change documentation.
- Don't assemble a component as a "random hodgepodge" of classes and modules with no shared theme tying them into one release.
- Don't ship a new release with no notification or documentation of what changed, leaving consumers unable to judge the upgrade.
- Don't let unrelated concerns share a version number and release notes that would not "make sense" to a user reading them.
- Don't conflate this with change-cohesion: grouping here is justified by joint *release*, not by "these change for the same reason."

> *Failure mode:* People who want to reuse the software "cannot, and will not" adopt a component that is not tracked through releases and given release numbers — without versioning and release notes there is no way to guarantee compatibility across reused parts or to know what an upgrade brings, so the would-be-reusable code is copied, pinned to a raw revision, or abandoned instead of reused.

---

## 17. Make the Architecture Scream Its Purpose; Organize by Feature/Component, Not Framework or Layer
**Tag:** [ADVISORY]
**Source:** Clean Architecture (Ch. 21 Screaming Architecture, pp. 195–199; Ch. 34 The Missing Chapter, pp. 303–321)
**Review check:** Top-level directories/packages named for frameworks or technical layers (`controllers/`, `services/`, `repositories/`, `models/`, or "Rails/Spring/ASP") instead of business concepts (`orders/`, `billing/`); or every type marked `public` so package boundaries enforce nothing and any class can reach any other.

**Principle:** The highest-level structure a newcomer first sees — the top-level directory listing — should scream the *use cases* of the system ("this is a health-care system"), not the framework or delivery mechanism that happens to implement it; frameworks and the web are deferrable, arm's-length details, not the architecture. Achieve this by slicing vertically: package-by-layer (web/service/persistence) is the simplest start but doesn't scream the domain — two unrelated domains layered horizontally "look eerily similar"; package-by-feature improves on it, and package-by-component (related functionality bundled behind one clean interface) is the further refinement the book prefers — both layer and feature are called suboptimal. The decisive, easily-missed second half is enforcement: if every type is `public`, packages collapse into mere folders, all organizational styles become syntactically identical, and the screaming structure is cosmetic — so lean on visibility modifiers and the *compiler* to enforce the chosen style rather than on discipline or post-compile tooling.

**Do**
- Name top-level packages/directories after business concepts and use cases, so the source tree's first impression announces *what the system does*, not how it is delivered.
- Treat frameworks, the web, the database, and the UI as replaceable delivery details kept at arm's length, so the core use cases can be unit-tested with none of them present.
- Prefer vertical slicing (package-by-feature, and better, package-by-component behind a single clean interface) over horizontal technical layers.
- Use your language's visibility modifiers (package-private / `internal`) to expose only each component's entry point and hide its implementation classes, letting the compiler enforce the architecture.
- Where the language supports it, distinguish *public* from *published* types via the module system, publishing only the small subset meant for external consumption.

**Don't**
- Don't let the top-level structure scream the framework ("Rails," "Spring/Hibernate," "ASP") or treat a delivery mechanism like the web as if it dictated the architecture.
- Don't default every type to `public`; that reduces packages to folders, makes all architectural styles collapse into the same horizontally-layered shape, and lets code instantiate concrete implementations directly, violating the intended style.
- Don't rely on discipline, code reviews, or post-compilation static-analysis rules as the *primary* guard — their feedback loop is long and fallible, and unchecked it drifts into a "big ball of mud."
- Don't dump all infrastructure into one source tree where a web controller can call a database repository directly, bypassing the domain (the ring-road / "Périphérique" anti-pattern).
- Don't stop at package-by-feature thinking it is the ideal, or imply layer-then-feature is the endpoint — feature merely improves on layer; component improves on feature.

> *Failure mode:* The repository's top level advertises the framework and technical layers rather than the business; because nothing is hidden, the intended boundaries are unenforceable, controllers reach straight into repositories, and the design erodes into an indistinguishable big ball of mud no diagram can recover.

---

## 18. Use Intention-Revealing, Searchable, Non-Disinformative Names
**Tag:** [ADVISORY]
**Source:** Clean Code (Ch. 2 Meaningful Names; Ch. 17 Smells and Heuristics) (pp. 18-23, 296-297, 300-301, 309-312)
**Review check:** A name that needs a trailing explanatory comment; single-letter or cryptic-abbreviation identifiers outside a tiny scope; raw magic numbers or unexplained string literals; a name whose entrenched meaning lies about the value (`accountList` that is not a `List`); near-twin names distinguished only by a noise word or a one-character difference.

**Principle:** A name should answer why a thing exists, what it does, and how it is used — if it requires a comment to explain it, the name has failed (Ch. 2, p. 18). Names must not be *disinformative* (leave false clues, e.g. calling a non-`List` an `accountList`, or `l`/`O` that read as `1`/`0`), and they must be *searchable*, since single-letter names and raw numeric constants cannot be reliably grepped and a longer name's length should track its scope (Ch. 2, pp. 19-22). Chapter 17 names the concrete smells this rule fixes: replace magic numbers with named constants (G25), introduce explanatory variables to name intermediate values (G19), and choose descriptive, unambiguous names because "names in software are 90 percent of what make software readable" (N1, N4, pp. 296-312).

**Do**
- Choose a name that states intent — measured quantity *and* unit where relevant (`elapsedTimeInDays`, not `int d` with a comment) (p. 18).
- Hide raw numbers and non-self-describing literals behind named constants (`SECONDS_PER_DAY`, `HOURLY_EMPLOYEE_NAME`), so the value is greppable and the intent explicit (G25, pp. 300-301).
- Break opaque calculations into well-named explanatory variables; more are generally better than fewer (G19, pp. 296-297).
- Make every name searchable — let the length grow with the scope; reserve single-letter names for tiny local scopes only (pp. 22-23).
- Make distinctions mean something: if two names differ, the difference must convey a real difference, not a number series or a noise word (pp. 20-21).
- Spell similar concepts similarly and consistently, so related names sort and read together (p. 20).

**Don't**
- Don't write a name that needs a clarifying comment to be understood — fix the name instead (p. 18).
- Don't leave disinformative names: a type word that lies about the structure (`accountList` for a non-`List`), or `l`/`O` that mimic `1`/`0` (pp. 19-20).
- Don't distinguish names with noise words (`Product` vs `ProductInfo`/`ProductData`, `NameString` vs `Name`) or number series (`a1`, `a2`) — these are noninformative (pp. 20-21).
- Don't scatter bare magic numbers or unexplained string literals through the code (G25, pp. 300-301).
- Don't reach for one-character or cryptic-abbreviation names beyond a five-line scope, forcing readers to mentally map them back to the concept (N5, p. 312).

> *Failure mode:* The code becomes implicit — readers must reconstruct intent from context, comments, or oral tradition; a transposed digit in a magic number evades every search and becomes a silent bug; and a name that lies about its type or structure leads maintainers to false conclusions.

---

## 19. Minimize Function Arguments; No Flag or Output Args; Command-Query Separation
**Tag:** [ADVISORY]
**Source:** Clean Code (Ch. 3 Functions)  (p. 40–46)
**Review check:** A signature with three or more parameters, a boolean/flag parameter, a parameter mutated as an output rather than read as an input, or a state-changing function whose return value is consumed inside an `if`/predicate.

**Principle:** Arguments take conceptual power and multiply the testing burden, so the ideal count is zero, then one, then two; three should be avoided and more than three needs special justification. When parameters travel in a group they are likely part of a concept that deserves its own object, and a variable-length list still counts as a single argument. Two clauses sharpen this: a flag argument is "a truly terrible practice" because it openly declares the function does more than one thing — split it into two functions instead; an output argument forces the reader to check the signature to see that data flows out through it, so change the owning object's state rather than a passed-in one. Finally, a function should either *do* something or *answer* something but never both (Command Query Separation): mixing them lets a state-changer's return value masquerade as a query inside a predicate, and returning error codes from command functions is named as a subtle violation of the same rule.

**Do**
- Drive toward fewer arguments — prefer niladic, then monadic, then dyadic forms; treat three or more as a smell to refactor away.
- When a function seems to need more than two or three arguments, wrap the related ones into an object of their own (e.g. `makeCircle(Point center, double radius)` rather than three loose doubles).
- Replace a boolean flag parameter by splitting the function into two intention-revealing functions (e.g. `renderForSuite()` and `renderForSingleTest()` instead of `render(boolean)`).
- Return a transformed value from a function instead of mutating a passed-in output argument; if a function must change state, change the state of its owning object (`report.appendFooter()`, not `appendFooter(report)`).
- Make every function either a command that changes state or a query that returns information, and keep the two separate so call sites read unambiguously.
- Throw exceptions instead of returning error codes from command functions, so the happy path stays separate from error handling and commands are not used as predicate expressions.

**Don't**
- Don't write triadic or polyadic functions without strong justification — each extra argument compounds the reader's burden of ordering, pausing, and ignoring parameters.
- Don't pass a boolean (or other) flag into a function to select between two behaviors — it complicates the signature and proclaims the function does more than one thing.
- Don't pass an argument purely to receive output through it (e.g. `appendFooter(report)`); an out-flowing parameter forces a signature double-take.
- Don't make a function both change state and return a result, so that a state-mutating call ends up read as a question — e.g. `if (set("username", "unclebob"))`, where it is unclear whether `set` is a verb or an adjective.
- Don't return error codes from command functions and test them in predicates (`if (deletePage(page) == E_OK)`); it reintroduces command/query mixing and breeds deeply nested structures.

> *Failure mode:* Functions accrete parameters, flags, and out-params until each call site demands a signature lookup to decode argument direction and a guess at whether a call mutates or merely reports; combined commands-as-expressions then bury state changes inside conditionals, producing temporal couplings, deep nesting, and call sites whose meaning cannot be read at a glance.

---

## 20. Don't Repeat Yourself — Abstract the Recurring Pattern Into One Named (Higher-Order) Procedure
**Tag:** [ADVISORY]
**Source:** Clean Code (Ch. 3 Functions) (PDF p62–80, esp. "Don't Repeat Yourself" p79 and "Do One Thing" p65–66) + SICP (§1.3 Formulating Abstractions with Higher-Order Procedures) (PDF p67–87, esp. p67–70 and the lambda section)
**Review check:** Two or more procedures/blocks that are near-identical, differing only in a value or an operation; the same multi-step sequence (the same algorithm) recurring at 2+ call sites — especially when the copies are intermixed with other code and not uniformly laid out, so the duplication is easy to miss.

**Principle:** A recurring code pattern "is strong evidence that there is a useful abstraction waiting to be brought to the surface" (SICP p67): name it once and call it everywhere. When the copies differ only in *data*, extract the shared body into one named function (Clean Code p79). When they differ in an *operation*, lift that operation to a parameter — pass the varying procedure as an argument or `lambda` — yielding a higher-order procedure such as SICP's `sum term a next b` (p69, lambda section), which collapses `sum-integers`, `sum-cubes`, and `pi-sum` into one definition and then serves as a building block for further concepts like `integral` (p70). Both books converge on the same gate: extract only when a *real* abstraction exists — for SICP a genuinely useful one (p67), for Clean Code a name "not merely a restatement of its implementation" (p36). They also agree on the guard against the opposite error: "one should [not] always write programs in the most abstract way possible; expert programmers know how to choose the level of abstraction appropriate to their task" (SICP p84) — so do not force unrelated code together or wrap a body in a name that just echoes it.

**Do**
- Treat a repeated pattern as a signal to name it: hoist the shared multi-step sequence into one procedure and call it at every site (SICP p67; Clean Code p79).
- When the duplicated sites differ only in an operation rather than a value, parameterize by that operation — pass the varying procedure as an argument or `lambda` (the higher-order move: `sum term a next b`, SICP p69, lambda section).
- Reuse the extracted abstraction as a building block for higher concepts instead of re-deriving it (SICP p70, `integral` built on `sum`).
- Give the extracted procedure a name one level of abstraction below its caller, describing *what* it does, not *how* (Clean Code p35–36, p66).
- Choose the level of abstraction appropriate to the task — generalize the pattern you actually have, no further (SICP p84).
- After extracting, verify the abstraction is real: the new name must add meaning, not merely restate the body (Clean Code p36).

**Don't**
- Don't leave the same algorithm copied across cases (e.g., the SetUp/SuiteSetUp/TearDown/SuiteTearDown repetition) so a single change demands an N-fold edit (Clean Code p79).
- Don't write near-identical procedures that differ only in a value or function when one parameterized procedure would cover all of them (SICP p67–69).
- Don't extract a function whose name merely restates its implementation — that splits code without raising the level of abstraction (Clean Code p36).
- Don't over-abstract: don't write everything in the most abstract way possible, and don't force unrelated code together just to remove apparent duplication (SICP p84).
- Don't let duplication hide in plain sight by being intermixed with other code and unevenly laid out — the lack of uniformity is what makes it dangerous, not benign (Clean Code p79).

> *Failure mode:* The duplicated algorithm "bloats the code and will require [an N]-fold modification should the algorithm ever have to change," and is "[an N]-fold opportunity for an error of omission" — one copy gets updated and the others silently drift, producing inconsistent behavior (Clean Code p79).

---

## 21. Comments Compensate for Failure to Express in Code, and Must Never Lie
**Tag:** [ADVISORY]
**Source:** Clean Code (Ch. 4 Comments) (p. 53–73)
**Review check:** A comment that restates what the code already says (redundant/noise/mandated boilerplate); a comment whose words no longer match the code beside it (stale/misleading); commented-out code, journal logs, or bylines that version control already owns; any comment a rename or an extracted function/variable would delete.

**Principle:** A comment is not a virtue but an admission — "the proper use of comments is to compensate for our failure to express ourself in code… Comments are always failures" (p.54): if the language and our skill were enough, we would express the intent in the names and structure instead. The second, harder duty is that a comment must stay true, because comments lie — code changes and the comment drifts away from it, and "Inaccurate comments are far worse than no comments at all" since they actively mislead (p.54, p.63). Reserve the few good comments for what code genuinely cannot say (legal notices, intent behind a decision, warnings, clarification of code you cannot alter), prefer extracting a well-named function or variable over explaining the mess, and treat every comment you keep as something you are now obligated to keep accurate — "Truth can only be found in one place: the code" (p.54).

**Do**
- Try first to turn the comment into code: extract a well-named function (`isEligibleForFullBenefits()`) or an explanatory variable so the intent reads from the source itself (p.55, p.67).
- When code can't carry it, reserve comments for the genuinely useful kinds: legal/license headers, intent behind a non-obvious decision, warning of consequences, amplification of something easily overlooked, and clarification of arguments/returns in code you cannot edit (pp.55–59).
- Keep every comment adjacent to, and true of, the exact code it describes, so the connection is obvious and local (p.69 Nonlocal Information; p.70 Inobvious Connection).
- When you change code, update or delete the comments next to it so they never decay into misinformation (p.54).
- Prefer making the code so clear and expressive that the comment becomes superfluous and can be removed (p.54, p.56).

**Don't**
- Don't write a comment to explain or excuse bad code — clean the code instead ("No! You'd better clean it!", p.59 Comments Do Not Make Up for Bad Code).
- Don't add redundant, noise, or mandated comments that merely restate the code or satisfy a "every function/variable needs a comment" rule (pp.60–65 Redundant/Mandated/Noise).
- Don't leave a comment that is imprecise or no longer matches behavior — the subtly wrong `waitForClose` comment sent a reader into a needless debugging session (p.63 Misleading Comments).
- Don't comment out code or keep journal entries, bylines, or position-marker banners — version control remembers history and authorship; just delete the dead code (pp.63–68 Journal/Attributions/Commented-Out Code/Position Markers).
- Don't bury nonlocal facts, arcane background, or unexplained constants in a local comment that the surrounding code has no control over and can't keep in sync (pp.69–70 Nonlocal/Too Much/Inobvious).

> *Failure mode:* A maintainer trusts a comment the code has outgrown — calling `waitForClose` expecting it to return as soon as `closed` is true (p.63) — and is led into a slow debugging session by misinformation, while the surrounding redundant/journal/commented-out clutter trains every reader to skip comments entirely, so the one comment that mattered is ignored too.

---

## 22. Format for Readability; Write Code for People to Read; Leave It Cleaner Than You Found It
**Tag:** [ADVISORY]
**Source:** Clean Code — Ch. 5 Formatting (p. 75–88), Ch. 1 Clean Code (p. 13–14), Ch. 17 Smells and Heuristics (p. 285–287)
**Review check:** a diff that leaves the file messier than it found it — commented-out code or stale/redundant comments left in, blank lines that don't separate concepts, variables declared far from use, a callee defined above its caller, inconsistent indentation/spacing, or lines wide enough to need horizontal scrolling.

**Principle:** Code is read far more than it is written — "the ratio of time spent reading vs. writing is well over 10:1" — so the author is *responsible for communicating well with their readers*, and formatting is the craft of that communication ("communication is the professional developer's first order of business"). Layout is load-bearing precisely because it outlives the logic: "the readability of your code will have a profound effect on all the changes that will ever be made… Your style and discipline survives, even though your code does not." Writing for readers means making the code itself clearer, not annotating it — the Smells chapter says obsolete comments become "floating islands of irrelevance and misdirection" and commented-out code is "an *abomination*" to be deleted. And readability must be *kept* over time: by the Boy Scout Rule, "Leave the campground cleaner than you found it" — every check-in a little cleaner so the code "simply could not rot."

**Do**
- Treat each file like a newspaper article: a name that tells you whether you are in the right module, high-level concepts at the top, detail increasing downward; keep vertically related things vertically close — declare variables near their first use, put a caller above its callee, and group functions with conceptual affinity.
- Use blank lines to separate distinct concepts and vertical density to bind tightly-related lines; use horizontal white space to set off operators and arguments at one consistent altitude.
- Keep files and lines short (files typically ~200 lines, lines roughly within 100–120 chars) and indent strictly in proportion to scope, so a reader can hop over blocks they don't care about.
- Adopt one agreed set of simple formatting rules and apply them consistently — ideally via an automated formatter — so the whole codebase reads as one hand.
- On every change, leave the touched code cleaner than you found it: rename one variable for the better, split one over-long function, remove one bit of duplication, or simplify one composite `if`.
- Delete commented-out code on sight and fix or remove obsolete/redundant comments — the version-control system remembers; the file should say only what the code cannot say for itself.

**Don't**
- Don't ship a "scrambled mass of code" with arbitrary spacing or inconsistent indentation, or stretch lines so wide they force horizontal scrolling.
- Don't separate closely-related concepts with vertical distance (e.g., a variable declared far from use, or a function placed above the one that calls it), forcing the reader to hop around to track them.
- Don't optimize for the writer at the reader's expense — readability that costs you a little while writing is the trade the 10:1 ratio always wins.
- Don't leave commented-out code, stale comments, or comments that merely restate the signature; don't add a comment where clearer code would do.
- Don't treat cleanup as a separate "big" task you'll do later, and don't check code in dirtier (or merely no cleaner) than you found it — that is how code rot sets in.

> *Failure mode:* The codebase rots: layout drifts inconsistent, related code scatters so every change demands scrolling and re-discovery, and comments decay into misdirection that lies about the code — so the 10:1 reading cost compounds and each future edit gets slower and more error-prone.

---

## 23. Know the Orders of Growth — Reason About Time and Space Cost
**Tag:** [ADVISORY]
**Source:** SICP (Ch. 1.2.3 Orders of Growth) (p. 54–55)
**Review check:** An algorithm or recursive procedure shipped with no stated order of growth in the input size — or one carrying Θ(n) stack/space where an iterative Θ(1) form exists, or constant-factor micro-tuning offered as if it changed the order.

**Principle:** Processes differ enormously in the rate at which they consume resources as inputs grow; order of growth Θ(f(n)) is the gross measure of that rate — it sandwiches the resource use R(n) between k₁f(n) and k₂f(n) for large n, so it predicts how cost scales when the problem doubles. The measure applies independently to two resources: number of steps (time) and storage used (space) — the *same* process can have different orders for each (iterative factorial is Θ(n) steps but Θ(1) space; tree-recursive Fibonacci is Θ(φⁿ) steps and Θ(n) space). It is deliberately *crude*: it discards constant factors and lower-order terms, so n², 1000n², and 3n² + 10n + 17 are all Θ(n²). Its value is comparative and predictive, not exact — linear growth means doubling the input roughly doubles cost, exponential means each unit of input size multiplies cost by a constant factor, and logarithmic means doubling the input adds only a constant amount.

**Do**
- State the order of growth of any non-trivial algorithm in terms of a named size parameter n (the input number, the count of digits of accuracy, the number of rows, etc.).
- Analyze time and space as **separate** orders of growth — a procedure cheap in steps may still be costly in storage, and vice versa.
- Prefer the lower order of growth when a problem can be solved at linear, logarithmic, or constant cost rather than exponential — the gap widens without bound as n grows.
- Use the order to predict scaling: ask what happens to cost when the input doubles before committing to an approach.
- When two solutions share an order of growth, treat them as equivalent on that axis and decide on other grounds, not on constant factors dressed up as a speedup.

**Don't**
- Don't ship a recursive procedure that accumulates Θ(n) deferred operations (and thus Θ(n) space) when an equivalent iterative formulation runs in Θ(1) space.
- Don't tolerate an exponential, tree-recursive process for large inputs merely because it is easy to specify, without acknowledging it may be highly inefficient.
- Don't confuse a constant-factor or lower-order tweak with an order-of-growth improvement — shaving 1000n² to 3n² leaves the process Θ(n²).
- Don't over-read the measure as precise: it is a gross indication of behavior, not an exact resource count.
- Don't analyze only "speed" and ignore space, or only one input parameter when several properties of the problem govern cost.

> *Failure mode:* An algorithm that benchmarks fine on small inputs degrades catastrophically — or exhausts memory — as the problem scales, because its true order of growth (e.g. exponential time or linear stack space) was never analyzed and a lower-order alternative was never sought.

---

## 24. Honor the Closure Property — a Means of Combination Yields Results That Combine Again
**Tag:** [ADVISORY]
**Source:** SICP (2.2 Hierarchical Data and the Closure Property) (p. 104–105, 129–132, 139–140)
**Review check:** A combinator whose return type differs from its operand type, so its result can't be fed straight back into it without conversion glue — or a proliferation of one-off, single-depth operations standing in for what nesting a few same-type operations would express.

**Principle:** An operation for combining data satisfies the closure property when the result of combining things can itself be combined again by the *same* operation — the combined value is of the same kind as its inputs. This is "the key to power in any means of combination," because re-combinable results are what let a handful of operations build arbitrarily deep hierarchical structures, "structures made up of parts, which themselves are made up of parts, and so on" (p. 104). Closure also pays off in robustness: because every combiner returns the same closed kind, you can stratify a system into levels where the parts built at one level become the primitives of the next, so a small change to a specification tends to require only a correspondingly small, localized change to the program (p. 139–140).

**Do**
- Design a combining operation so its result is the same kind as its operands, so the output can be passed straight back in as an input — "the beside or below of two painters is itself a painter; therefore, we can use it as an element in making more complex painters" (p. 131).
- Prefer a small set of closed operations that nest, over a large set of bespoke operations, to build complex structures "while using only a few operations" (p. 131).
- Abstract recurring patterns of combination into their own named operation once the base combiners are closed, so common combining patterns become reusable primitives (p. 132).
- Let the closure property support recursive construction — define an operation in terms of combining a smaller result of itself (p. 132).
- Stratify the design into levels where the values built at one level serve as the primitive operands of the next, each level with its own combiners (p. 140).

**Don't**
- Return a degraded or unequal kind from a combiner — a value the operation can no longer accept as input — breaking the chain that re-combination depends on (contra p. 104).
- Special-case each level of nesting with a distinct operation when one closed operation applied repeatedly would express the whole hierarchy (contra p. 131).
- Force callers to insert conversion or adapter glue between two combining steps because step one's output doesn't fit step two's input shape (contra p. 131).
- Flatten what is naturally hierarchical into a single fixed-depth representation, forfeiting the "structures made up of parts, which themselves are made up of parts" that closure enables (contra p. 104).

> *Failure mode:* Combiners that don't return their own input kind can't be nested, so every new level of structure demands a new bespoke operation and conversion glue; the vocabulary of operations grows without bound, hierarchies can't be expressed from a few primitives, and a small change to the specification ripples into large, scattered changes instead of a localized one.

---

## 25. Compose on Conventional Interfaces; One Abstraction Level Per Step
**Tag:** [ADVISORY]
**Source:** SICP (§2.2.3 Sequences as Conventional Interfaces) (PDF pp. 117–127, read 117–126) + Clean Code (Ch. 3 Functions — "Do One Thing", "One Level of Abstraction per Function", "Reading Code from Top to Bottom: The Stepdown Rule") (PDF pp. 60–71, core prose 64–68)
**Review check:** A single function body interleaves several pipeline stages (enumerate + filter + transform + accumulate) as one tangled loop, or mixes statements at different abstraction levels — high-level policy sitting beside low-level twiddling — so that no part of the body maps to a nameable step; a tell-tale is a function divided into labeled *sections* (declarations / init / process).

**Principle:** A computation that flows data through stages should be *written* as that flow: small, single-purpose steps composed end to end, each operating one abstraction level below the function's stated name. SICP makes the stages first-class by passing a uniform **conventional interface** (sequences) through generic operators — `enumerate → filter → map → accumulate` — so independent pieces mix and match; Clean Code reaches the same single-level decomposition through named single-responsibility functions read top-down as a "set of TO paragraphs" (the Stepdown Rule). The two converge on the rule and differ only in mechanism — generic higher-order operators over one common interface vs. descriptively named functions — and both warn that tangling the stages, or mingling abstraction levels, destroys the conceptual clarity that makes the structure visible.

**Do**
- Express a staged computation as composed steps — enumerate the inputs, filter, transform, then accumulate — so the signal-flow structure is manifest in the code (SICP `sum-odd-squares`/`even-fibs` reformulated as `(accumulate ... (map ... (filter ... (enumerate ...))))`, PDF pp. 122–125).
- Standardize on a conventional interface (e.g. sequences) so the same handful of operators connect the stages and pieces can be reused across programs (PDF pp. 125–126).
- Keep every statement in a function at one level of abstraction — one step below the function's name — so the body reads as a single TO paragraph (Clean Code PDF pp. 66, 68).
- Factor a recurring multi-step shape into one named combinator (SICP isolates the map-then-`append` pattern as `flatmap`, PDF p. 130).
- Order functions so each is followed by those one level below it, letting the reader descend the abstraction ladder top-to-bottom (the Stepdown Rule, PDF p. 68).

**Don't**
- Spread one stage across the body and mingle it with the others — SICP faults its tree-recursive `sum-odd-squares` because "the enumeration is implemented partly by the `null?` and `pair?` tests and partly by the tree-recursive structure," so no part corresponds to a signal-flow stage (PDF pp. 121–122).
- Mix essential concepts with low-level details in one function: "Mixing levels of abstraction within a function is always confusing... once details are mixed with essential concepts, more and more details tend to accrete" (Clean Code PDF pp. 66–67).
- Carve a function into labeled *sections* (declarations, initializations, processing) — "Functions that do one thing cannot be reasonably divided into sections" (Clean Code PDF p. 66).
- Let a function reach across abstraction levels so that you could extract a further function from it with a name that is not a mere restatement of its body (Clean Code PDF p. 66).

> *Failure mode:* The pipeline is buried in a monolithic, multi-level loop: a reader cannot point to where any stage lives, the steps are not independently reusable or swappable, and a change to one concern (the filter predicate, the accumulator, the data representation) forces edits scattered through unrelated logic.

---

## 26. Build a Small Language for a Hard Domain (Stratified Design / Metalinguistic Abstraction)
**Tag:** [ADVISORY]
**Source:** SICP (§2.2.4 Example: A Picture Language) (p. 128–142) + SICP (§4.1 The Metacircular Evaluator) (p. 335–339; Ch. 4 Metalinguistic Abstraction intro p. 332–334)
**Review check:** A module hard-codes domain logic as a flat tangle of one-off helpers and conditionals over raw representations, instead of a small set of named primitives + combinators that compose; or one giant function mixes several levels of vocabulary (raw bit/coordinate twiddling next to high-level policy) with no intermediate language between them.

**Principle:** When a domain is hard, structure the solution as *stratified design*: a sequence of levels, each its own little language with primitives, means of combination, and means of abstraction appropriate to that level, where the parts built at one level become the primitives of the next (SICP §2.2.4). Such layering makes programs robust — "it makes it likely that small changes in a specification will require correspondingly small changes in the program," because each level gives a different vocabulary and a different kind of ability to change the system. Carried to its conclusion, this is *metalinguistic abstraction*: "establishing new languages is a powerful strategy for controlling complexity," and "we can regard almost any program as the evaluator for some language" (SICP Ch. 4 / §4.1) — so design domain code as the interpreter of a small descriptive language rather than as ad-hoc procedures, and keep that interpreter independent of representation via abstract syntax (predicates and selectors) so the same engine survives a change of underlying form.

**Do**
- Identify the domain's primitives, means of combination, and means of abstraction first, then build everything above them only by composing those (e.g. `beside`/`below` over `painter`, then `square-of-four` over those combiners).
- Make each combinator *closed* — it takes the level's objects and returns another object of the same level — so results compose arbitrarily without special cases.
- Stratify: let the parts you build at one level become the primitives you manipulate at the next, and keep each level's code written in that level's vocabulary only.
- Erect an abstraction barrier at each level (represent a domain object behind a uniform interface, as SICP represents painters as procedures) so callers above the barrier never depend on the implementation below it.
- For an interpreter-shaped program, separate evaluation logic from the *syntax* of what it evaluates: drive the core off abstract predicates and selectors so you "can change the syntax of the language by using the same evaluator, but with a different collection of syntax procedures."
- Choose the level you edit to match the scope of the change — lowest level for a detail, higher level for a structural rearrangement.

**Don't**
- Flatten a multi-level domain into one tier of bespoke helpers that each reach into the raw representation, so any specification change forces edits scattered everywhere.
- Mix levels of language in one procedure — high-level policy interleaved with low-level representation twiddling, with no intermediate vocabulary named between them.
- Hard-code the concrete representation throughout the engine (e.g. test for a specific tagged-list shape inline) instead of going through abstract predicates/selectors, coupling the core to one syntax.
- Write combinators that must know each other's internals to cooperate, instead of each operating uniformly on the level's objects through the shared interface.
- Special-case the composition path so combiners stop being closed (results that can't be fed back in), defeating the "build arbitrarily complicated patterns" payoff.

> *Failure mode:* Without a layered domain language the system is brittle: a small change in the specification ripples into large, scattered edits across one undifferentiated tier of representation-coupled code, and because the engine is welded to a concrete syntax/representation, swapping that form (or reusing the engine for a sibling problem) means rewriting it rather than supplying new primitives.

---

## 27. Carry a Type Tag; Support Multiple Representations Behind a Generic Interface; Defer the Representation Choice
**Tag:** [ADVISORY]
**Source:** Structure and Interpretation of Computer Programs (Ch. 2.4 Multiple Representations for Abstract Data) (p. 168–182)
**Review check:** A value's concrete shape is read directly (`car`/`cdr`/raw fields) instead of through a generic selector; a generic operation is a `cond`/`switch` over representation tags that every contributor must edit to add a new type; two representations coexist with no type tag to disambiguate them.

**Principle:** Data abstraction alone is "not yet powerful enough, because it may not always make sense to speak of 'the underlying representation'" — a value (the book's example: a complex number in rectangular vs. polar form) can have several useful representations, and a long-lived, multi-author system cannot force everyone to agree on one in advance (p. 168). The fix is to access every value only through a generic interface of selectors/constructors, and to tag each value with explicit type information so a generic operation can dispatch on it; this lets alternative representations coexist behind one abstraction barrier and defers the concrete choice "to the last possible moment" — the principle of least commitment (p. 172, 174). The book first shows tag-plus-`cond` dispatch, then names its "two significant weaknesses" — every generic procedure must know about all representations, and all procedure names must be guaranteed unique — and resolves them with data-directed programming (an operation×type table) or message-passing, so adding a representation means "we need only add new entries to the table" rather than editing existing code (p. 176–178, 181).

**Do**
- Define a generic interface of selectors and constructors and route all use through it, so the same higher-level code "will work with either representation" (p. 172).
- Tag each value with explicit type information (`attach-tag`), and strip the tag to pass bare contents to the representation-specific code, re-tagging results for general use (p. 172, 176).
- Treat the representation choice as deferrable: keep multiple representations coexisting behind the barrier and commit to a concrete one as late as possible — least commitment (p. 172).
- Prefer an additive dispatch mechanism — an operation-and-type table (data-directed) or self-dispatching objects (message-passing) — so a new representation is installed by adding entries, "we need only add new entries to the table" (p. 178, 181).
- Fail loudly on a malformed or unrecognized value: error on a bad tagged datum and on an unknown type (`"Bad tagged datum"`, `"Unknown type"`, `"No method for these types"`) rather than silently mis-dispatching (p. 173, 177, 180).
- Let separately-authored representation packages be combined into a larger system additively, "without having to redesign or reimplement these modules" (p. 168, 178).

**Don't**
- Reach past the generic selectors into a value's concrete shape (`car`/`cdr`, raw fields) — that re-couples callers to one representation and breaks the barrier (p. 171–172).
- Let two representations coexist untagged: without a tag, the `magnitude` of the pair (3,4) is ambiguously 5 (rectangular) or 3 (polar) (p. 174).
- Grow each generic operation into a `cond`/`switch` that "must know about all the different representations," forcing an edit to every operation whenever a type is added — the non-additive smell (p. 176–177).
- Rely on globally unique procedure names across independently designed representations as the only thing preventing a clash; the book treats "guarantee that no two procedures… have the same name" as a weakness to engineer away, not a discipline to lean on (p. 177).
- Embed representation-specific assumptions in the abstract interface or in higher-level callers, so a representation swap forces edits to code that should be representation-independent (p. 176–177).

> *Failure mode:* Adding a new representation forces a hand-edit to every generic operation's dispatch and risks a name collision across packages — branches get missed and collisions slip through, so the system mis-dispatches or silently returns the wrong value (e.g. a polar pair read as rectangular yields 3 where 5 was meant) instead of extending additively (p. 174, 176–177).

---

## 28. Data-Directed Dispatch and Additivity — Extend by Adding Table Entries, Not Editing Dispatchers
**Tag:** [ADVISORY]
**Source:** SICP (2.4.3 Data-Directed Programming and Additivity) (p. 175–182)
**Review check:** A `match`/`switch`/`cond`/`if-else` chain that dispatches on a type/kind tag and must be edited at a central site every time a new variant or operation is added — the same operation's per-type clauses spread across each generic procedure.

**Principle:** Checking the type of a datum and calling an appropriate procedure ("dispatching on type") is a valid way to get modularity, but implementing that dispatch as a hand-written conditional in each generic procedure is *not additive*: adding a representation forces editing every generic procedure to add a clause, and forces global vigilance that no two representations reuse a procedure name (p. 176). Data-directed programming removes both costs by treating the set of generic operations as a two-dimensional operation-by-type table and looking up the (operation, type) entry to find the procedure to apply (p. 177). The payoff is the test for additivity: "to add a new representation package to the system we need not change any existing procedures; we need only add new entries to the table" (p. 177). Decompose the table into rows (one self-dispatching procedure per operation) or columns (data objects that dispatch on the operation name — message passing); the choice trades which axis — new types vs. new operations — extends without edits (p. 182).

**Do**
- Replace a type-dispatching conditional with a table lookup: install each (operation, type) → procedure with `put`, and resolve it at call time with `get`, so a new type is added by installing entries, never by editing a dispatcher (p. 177).
- Route every generic call through one lookup-and-apply procedure (e.g. `apply-generic`) that finds the entry by operation name and argument type(s) and applies it; keep the generic selectors themselves unchanged when a representation is added (p. 180–181).
- Package each representation's internal procedures inside its own installation procedure and expose them only through table entries, so identically named internals (e.g. `real-part`) in different packages cannot collide (p. 179, 181).
- Make a missing entry fail loudly: signal an explicit error such as "No method for these types" rather than silently returning a wrong or empty result (p. 181).
- Pick the decomposition axis deliberately — operation-rows (intelligent operations) when new types are added most often, operation-columns / message passing (intelligent data objects) when new operations are added most often (p. 182).

**Don't**
- Spread one operation's per-type behavior across a `cond`/`switch` inside each generic procedure, so that incorporating a new representation means adding a clause to every one of them (p. 176).
- Force a global no-duplicate-names rule by exposing each representation's procedures under shared top-level names instead of hiding them behind the table (p. 176).
- Leave a "<more rules can be added here>" placeholder in a central dispatcher (as in the pre-conversion `deriv`) and call it extensible — that central edit is exactly the non-additive cost data-directed style removes (p. 181).
- Let an unknown (operation, type) combination fall through silently or return a blank/garbled value instead of erroring (p. 181).

> *Failure mode:* In a system with hundreds of representations and many generic selectors, every new type or operation forces edits to many central procedures that no single programmer fully knows; the scattered changes are "a source of inconvenience and error" and the system stops being safely extensible by independent authors (p. 177).

---

## 29. Decouple a Computation's Logical Structure From Its Evaluation Time-Order (Streams / On-Demand Generation)
**Tag:** [ADVISORY]
**Source:** SICP (Ch. 3.5 Streams)  (p. 296–300, 325–333)
**Review check:** A pipeline that materializes a full intermediate collection at every stage (enumerate → filter → map → reduce) when the consumer only reads a prefix — eager construction of a large or unbounded sequence most of which is then discarded; or laziness spliced into code that also performs time-ordered side effects.

**Principle:** A sequence computation has two separable concerns: its *logical structure* (what the elements are, expressed as composed sequence operations) and the *time-order* in which elements are actually evaluated. SICP's stream is "simply a sequence" whose key property is that "the cdr is evaluated at selection time" rather than at construction time, so a producer can build only as much as a consumer demands while the program is still "written as if we were processing complete sequences" (p. 296, 300). This lets you keep the elegance of `map`/`filter`/`accumulate` pipelines without paying to construct and copy huge intermediate structures at each step — the "outrageous" cost of scanning a million-element list to find the second prime collapses to incremental work (p. 297–299). SICP is emphatic that this is not a free win: delayed evaluation "lets us ignore the order in which events actually happen," which is "precisely what we cannot afford to do in the presence of assignment" — "mutability and delayed evaluation do not mix well," and "a grand unification has yet to emerge" (p. 325, 331, 333).

**Do**
- Express a sequence transformation as composed stage operations (map/filter/reduce) and let the *evaluation order* be a separate, deferred decision, so the structure reads independently of when each element is produced.
- Generate elements on demand — construct only the prefix the consumer actually requests — when the source is large, expensive, or unbounded, so a short-circuiting consumer never forces the whole sequence.
- Interleave production and consumption (enumerate-and-test in lock-step, stopping early) instead of fully producing one stage before the next begins.
- Keep an on-demand producer a pure function of its inputs — its output fully determined by its arguments, with no assignment or local mutable state in the deferred part.
- When you must defer evaluation, isolate the laziness behind a thin construct (a "promise"/thunk forced at access) so the rest of the code stays written against complete sequences.

**Don't**
- Eagerly build a complete intermediate collection at each pipeline stage when the consumer reads only part of it — constructing and copying large structures "at every step of a process."
- Force a whole large or infinite sequence to obtain a small finite answer (the million-element-scan-to-get-the-second-prime smell).
- Mix delayed/lazy evaluation with assignment, mutation, or order-dependent I/O in the same path — it "wreaks havoc" and the result depends subtly on an evaluation order you can no longer reason about.
- Assume laziness is free of ordering hazards once concurrency or shared mutable state enters: merging independent on-demand inputs reintroduces exactly the synchronization problems the functional style was meant to eliminate.
- Treat "use a stream/lazy sequence" as a universal default — where the model is inherently stateful and time-ordered, the eager/object form may be the honest fit.

> *Failure mode:* The pipeline's logical structure and its real execution cost diverge: code that reads like a clean three-stage transformation silently allocates and copies the entire source at each stage, so a query that needs one element pays to compute (and discard) all of them — or, conversely, laziness layered over mutable, side-effecting code makes results depend on an evaluation order no one can predict.

---

## 30. Separate Analysis From Execution — Hoist Invariant Work Out of the Repeated Path
**Tag:** [ADVISORY]
**Source:** SICP (Ch. 4.1.7 Separating Syntactic Analysis from Execution) (p. 359–363)
**Review check:** An input-independent computation — parsing, dispatch/case-analysis, validation, lookup-of-a-constant, structure-building — recomputed on every call or every loop iteration instead of being computed once and reused.

**Principle:** When a computation is run many times, any work whose result does not change between runs should be performed once, not re-derived on each pass. SICP shows this by transforming an evaluator whose "syntactic analysis of expressions is interleaved with their execution," so that "if a program is executed many times, its syntax is analyzed many times" — pure waste, since the analysis yields the same answer each time (p. 359). The fix splits one procedure into two: an *analysis* step, run once, that does all the input-independent work and returns an *execution procedure* "that encapsulates the work to be done," plus that execution procedure, run many times, that does only what genuinely depends on the per-call input (p. 360). The transformation changes nothing about the result — it is an efficiency rule, not a correctness one — and its discipline is to defer to execution *only* the part that truly varies per call, hoisting everything else.

**Do**
- Identify the part of a repeatedly-run computation that does not depend on the per-call input, and compute it once before the repetition begins.
- Split a "do-everything-each-time" routine into a one-time setup phase and a lean per-call phase, the way `eval` is split into `analyze` (run once) and the returned execution procedure (run many times) (p. 360).
- Capture the once-computed result in a closure, table, or prepared object that the repeated path closes over, rather than recomputing it (p. 360, `analyze-quoted` extracts the quotation text once).
- Recurse the hoisting: when a step contains sub-steps, analyze each sub-step once too, so nested invariant work is also lifted out (p. 361, `analyze-assignment`/`analyze-definition` analyze the value-expression at analysis time).
- Defer to the per-call phase *only* what genuinely depends on the per-call input — e.g. a value that needs the runtime environment stays deferred while its surrounding structure is prepared once (p. 361, `analyze-variable`).
- Pre-compose fixed control structure at setup time instead of re-walking it on every execution, so the repeated path runs straight-line work (p. 363, Ex. 4.23: `analyze-sequence` chains the calls during analysis rather than looping over them at run time).

**Don't**
- Interleave input-independent analysis with execution so the same parsing/dispatch is redone on every invocation (p. 359).
- Repeat an expensive case-analysis or type/shape determination inside a loop whose subject does not change between iterations (p. 359, the per-call `if`/application dispatch that "is expensive… repeatedly… wasteful").
- Re-extract a constant or re-read a fixed sub-structure on each pass when it could be pulled out once (p. 360, the quotation text).
- Build the same intermediate object or prepared form anew every time when it could be built once and reused across runs (p. 362, `analyze-lambda` analyzes the body once though the resulting procedure runs many times).
- Leave a runtime loop in the execution path whose structure was already fully known at setup time, instead of pre-composing it (p. 363, Ex. 4.23).

> *Failure mode:* The same input-independent work is silently redone on every call or iteration — "performing it repeatedly is wasteful" (p. 359) — so a routine that should pay its fixed cost once instead pays it N times, scaling effort with the call count for no change in result.
