# The documentation

Read in this order: the constitution lists what must stay true, the
architecture shows how the pieces fit, the specs describe what each piece
must do, and the plans record how we got here.

## Start here

- [`../README.md`](../README.md) — what Suzatary is, how it works, the quick
  start.
- [`../CLAUDE.md`](../CLAUDE.md) — **the constitution.** Every invariant and
  the mechanism that holds it: the code's rules, the FPL semantics, the
  limits, the safety model (*Irreversibles* and *Containment*), operations.
  Where any other document disagrees, this one wins. Each rule's history is a
  decision in `../memory/`: `suzatary decision list --store memory --grep
  <words>` finds one, and `decision show <id> --store memory` prints it.
- [`ARCHITECTURE.md`](ARCHITECTURE.md) — the map: each unit, the data flow,
  the stores, and the invariants a change can break.
- [`guide/guide.typ`](guide/guide.typ) — running your own, from nothing:
  the template, `suzatary init`, the tailnet, the model, mail, deploying.
  `nix build .#docs` renders it to HTML and PDF.
- [`APP.md`](APP.md) — what the app is for: each destination graded by need,
  the flows, what should and must not exist.
- [`VISION-2.0.md`](VISION-2.0.md) — where it is going: a public framework,
  private instances.

## Contracts, specs and laws

- **The Prodrome's [`SPEC.md`](https://github.com/fulfilium/prodrome/blob/main/SPEC.md)**
  — the database's contract: objects, the DAG, the folds, FPL, the laws.
- **The Prodrome's [`docs/design-register-types.md`](https://github.com/fulfilium/prodrome/blob/main/docs/design-register-types.md)**
  — the shape everything here follows: the history is the free
  join-semilattice, a type supplies an order, the application is a reading,
  replicas sync by union, caches are memoised pure functions.
- [`WEB-SPEC.md`](WEB-SPEC.md) — the web app's contract: where to start
  reading, the doors untyped data enters by, the laws no test can check, and
  the vectors. The web's other laws are its tests.
- [`../AGENTS.md`](../AGENTS.md) — instructions for a coding agent: the
  commands, the style rules for the Rust and the TypeScript, and the rules
  for written English.
- [`TS-STYLE.md`](TS-STYLE.md) — how the TypeScript is written.
- [`../OPERATOR.md`](../OPERATOR.md) and [`../SECRETARY.md`](../SECRETARY.md)
  — the manuals the triage agent and the secretary work from, pricing table
  included.
- [`OPERATOR.md`](OPERATOR.md) — the operator's notes: the settings of
  suzatary-core that let a train's tree half run on GitHub's runners, and
  where a deploy's builds come from.
- [`CODINGSESSION-ROUTINE.md`](CODINGSESSION-ROUTINE.md) — the fixed brief of
  a cloud coding session the secretary can propose.
- [`BENCH.md`](BENCH.md) — the deployed server's speed, measured.

## Audits

Reads of the whole tree at a moment, and what they found.

- [`AUDIT-UX-2026-09-12.md`](AUDIT-UX-2026-09-12.md) — the app, read as a
  person using it.

## The design plans, dated

We wrote each plan before its work and keep it as written, so it records
why a thing is the way it is. Each plan is dated and addressed to the
project's owner; where a plan and the constitution disagree, the plan is the
older text. We delete a plan whose work is all built, or was replaced; the git
history holds it. Newest first.

| Date | Plan | About |
|---|---|---|
| 2026-12-23 | [GATEWORK](GATEWORK-PLAN-2026-12-23.md) | A pull request's gate within 20 minutes |
| 2026-12-22 | [ANYLINUX](ANYLINUX-PLAN-2026-12-22.md) | Running on a Linux that is not NixOS |
| 2026-10-21 | [TOPICS](TOPICS-PLAN-2026-10-21.md) | One stream of rounds, with topics that merge |
| 2026-10-21 | [LAZYSYNC](LAZYSYNC-PLAN-2026-10-21.md) | A store's skeleton eagerly, its content by hash on demand |
| 2026-10-02 | [PLUGINS](PLUGINS-PLAN-2026-10-02.md) | The outside world behind WebAssembly interfaces |
| 2026-10-01 | [USERREPO](USERREPO-PLAN-2026-10-01.md) | A private host repository that pins the public app |
| 2026-09-27 | [CODINGSESSION](CODINGSESSION-PLAN-2026-09-27.md) | A coding session started from the phone |
| 2026-09-25 | [CHAT](CHAT-PLAN-2026-09-25.md) | Many chats, one memory |
| 2026-09-25 | [DESIGN-DECISIONS](DESIGN-DECISIONS-2026-09-25.md) | The design system's decisions for the app |
| 2026-09-25 | [REDESIGN](REDESIGN-PLAN-2026-09-25.md) | The web app redrawn in the design system |
