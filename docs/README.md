# The documentation

Each document has one subject. The code states what the code does, git holds the history, and
[the public roadmap](https://fulfilium.github.io/suzatary-core-roadmap/) lists the work that is
planned.

## Start here

- [`../README.md`](../README.md): what Suzatary is, how it works, and the quick start.
- [`ARCHITECTURE.md`](ARCHITECTURE.md): what the parts are, what each means, how a fact goes from
  a mail to a page, and the laws a change can break. It links each part's own `README.md`.
- [`../CLAUDE.md`](../CLAUDE.md): the constitution. It lists every invariant and the mechanism that
  holds it. Where another document disagrees, this one wins.
- [`../SECURITY.md`](../SECURITY.md): what the system trusts, and how to report a hole.

## To run your own

- [`../AGENT.md`](../AGENT.md): the steps from nothing to a running box, for a coding agent or a
  person to follow. A test holds its commands to the program.
- [`guide/guide.typ`](guide/guide.typ): the same road as a tour with pictures.
  `nix build .#docs` renders it to HTML and PDF.
- [`../templates/user/README.md`](../templates/user/README.md): what your own private repository
  holds.
- [`OPERATOR.md`](OPERATOR.md): the maintainer's tasks: the settings of this repository, the build
  caches, a deploy, a restore, a failed triage run.
- [`../scripts/vault-rotation.md`](../scripts/vault-rotation.md): how to replace the key of the
  encrypted backup.

## To change the code

- [`../CONTRIBUTING.md`](../CONTRIBUTING.md): how a person outside the project sends a change.
- [`../AGENTS.md`](../AGENTS.md): how to write code and English here, and how a change lands.
- [`TS-STYLE.md`](TS-STYLE.md): how the TypeScript is written.
- [`WEB-SPEC.md`](WEB-SPEC.md): the web app's contract: the doors untyped data enters by, and the
  laws no test can check.
- **The Prodrome's [`SPEC.md`](https://github.com/fulfilium/prodrome/blob/main/SPEC.md)**: the
  database's contract: objects, the DAG, the folds, the fulfillment language and the laws. Its
  [`docs/design-register-types.md`](https://github.com/fulfilium/prodrome/blob/main/docs/design-register-types.md)
  explains the shape everything here follows.
- `../memory/`: why each rule is as it is, one decision each, as a store and not as pages.
  `suzatary decision list --store memory --grep <words>` finds one, and
  `suzatary decision show <id> --store memory` prints it.

## Read by a running program

A change to one of these changes what a model does.

- [`../OPERATOR.md`](../OPERATOR.md): the triage agent's manual, the pricing table included.
- [`../SECRETARY.md`](../SECRETARY.md): the secretary's manual.
- [`CODINGSESSION-ROUTINE.md`](CODINGSESSION-ROUTINE.md): the fixed brief of a cloud coding session
  the secretary can propose.

## Designs still being built

Each guides one open task of the roadmap, and leaves the tree when the task completes
(the `in_force` table of `context.toml`).

- [`design/todosfirst.md`](design/todosfirst.md): the Todos page shows what to do first.
- [`design/stillpage.md`](design/stillpage.md): a page moves only when its reader acts.
- [`design/writepath.md`](design/writepath.md): what a person decides on a device, from the tap to
  the box.
- [`design/gatework.md`](design/gatework.md): a pull request's gate within 20 minutes.
- [`design/accountreads.md`](design/accountreads.md): how the assistant asks a person for a page of
  their own account.
