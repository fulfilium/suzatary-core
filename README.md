# Suzatary

A secretary you run on your own machine. It reads your mail, keeps your todos,
and drafts what should be sent — and nothing it writes leaves the machine until
you tap it on your phone.

<p align="center">
  <img src="docs/images/list-phone.png" alt="The todo list on a phone, grouped by urgency: the most urgent first" width="260">
  &nbsp;
  <img src="docs/images/todo-phone.png" alt="One todo on a phone: its number, its detail, and why the number is what it is" width="260">
</p>

Every todo carries a **fulfillment**: a number in `[0, 1]` that gives, as a
function of time, how well it is being met. A deadline that is close and that
hurts to miss reads low; an errand that can wait reads high. The list is
sorted by it, so the top of your list is what matters most *now*. Todos live
on a [Prodrome](https://github.com/fulfilium/prodrome), a small
content-addressed database whose history is a grow-only set of objects, so
every device holds a full replica, writes offline, and converges by union.

## Who it is for

- **A person who wants an assistant over their own mail** and will not hand
  their inbox to a hosted service. You need a small Linux box that is always
  on, [Nix](https://nixos.org), a [Tailscale](https://tailscale.com) network
  for your box and your phone, and a Claude subscription.
- **Someone curious about local-first applications** built as readings of a
  CRDT: every page is a pure function of the replica it holds, every cache is
  a memo of a pure function, and every effect is an intent the history
  eventually subsumes.

It serves one person per deployment, and it is young (see
[what is still rough](#what-is-still-rough)).

## How it works

```mermaid
flowchart LR
  mail["Your mail<br/>(Gmail, Microsoft, Proton)"] -->|every 5 minutes| triage

  subgraph box["Your box"]
    triage["Triage agent<br/>behind its fence"] -->|cards: a todo, a completion| inbox[("Inbox")]
    secretary["Secretary"] -->|reads, writes what you ask| chain[("Prodrome<br/>todos priced by fulfillment")]
    secretary -->|proposals: an email, a sign-in| inbox
  end

  chain --> app["The app<br/>phone and desktop, over your tailnet"]
  inbox --> app
  app -->|"your tap, and only your tap"| out["Mail sent · a sign-in started"]
```

1. **Mail is synced** every five minutes, and sooner for an account whose plugin signs in to IMAP (IDLE).
2. **The triage agent** reads each new message and writes what it implies —
   a new todo, a change of deadline, a completion — as a *card in your Inbox*.
   Nothing reaches your todos until you tap the card. It runs behind a fence
   that permits only Suzatary's own verbs, and it has no way to send, sign in
   or reach the network.
3. **The secretary** reviews the agent's cards: it withdraws duplicates and
   noise, corrects a card that says something wrong and leaves the rest for
   you, with its reasons. It is also the conversation you have in the app.
4. **The app** reads the store. It is a web app you open on your phone or
   desktop over your tailnet, with an optional [Android app](#on-your-phone). Your writes are
   sealed on the device and synced; the box verifies every object it adopts.
5. **Anything outward** — sending an email, starting an account sign-in,
   storing a secret — is a *proposal* in the Inbox, shown with every field
   and the reasons behind it. It happens when you tap it, and not otherwise.

<p align="center">
  <img src="docs/images/list-desktop.png" alt="The app at desktop width: the list beside a todo's reading" width="720">
</p>

<p align="center">
  <img src="docs/images/inbox-desktop.png" alt="The Inbox: the cards waiting for a tap" width="720">
</p>

The pictures are of the test suite's fixture deployment, taken with its
browser client: Ada and her made-up correspondents, never a real person.
`scripts/web-e2e.sh shots` photographs every page at three widths and in both
themes.

## The safety model

The triage agent reads mail written by strangers, so an injected email is the
threat this design starts from. At worst it can mis-triage or write bad todo
text; it cannot reach a shell, the network, a credential or the outside world.
Each of those is a mechanism, not a rule someone must remember:

- **Capability records.** Every effect is a trait, and each role gets a
  record of the effects it may use. The agent's record has no field that
  sends, so a send verb for it would not compile. The verb list is closed and
  snapshotted in a test.
- **The fence.** The agent runs under a hook that denies every tool except
  Suzatary's own verbs, including tools that do not exist yet: deny by
  default, never a blocklist.
- **Provisional writes.** What the agent writes is a card in your Inbox, and
  nothing reaches a chain until you tap it. Every reader marks the agent's todos
  `(unconfirmed)` until you confirm them; nothing hides them.
- **The tap.** Only a request from a named login on your tailnet, carrying
  the browser's anti-forgery headers, can turn a stored proposal into an
  act. The tap carries an index, never a body, so what is sent is exactly
  what you were shown. The box's own shell and the agent arrive over
  loopback, which can never tap.
- **The closed Typst world.** Every piece of text anyone writes — you, the
  secretary, the agent — is Typst markup, compiled in a world with no HTML
  element and no plugin, killed if it runs too long, and checked by a
  tripwire before the browser shows it.

[`SECURITY.md`](SECURITY.md) says how to report a vulnerability, and
[`CLAUDE.md`](CLAUDE.md)'s *Containment* and *Irreversibles* sections are
the full threat model.

## Quick start

What you need: a Linux box that stays on, NixOS or another Linux with Nix,
[Tailscale](https://tailscale.com) on the box and your phone, and a Claude
subscription. [`AGENT.md`](AGENT.md) section 1 says how to set each one up.

Setting up is a series of commands, each with a check of what it must print:
[`AGENT.md`](AGENT.md) holds them, written for a coding agent working on your
box and just as readable by you. The guide,
[`docs/guide/guide.typ`](docs/guide/guide.typ) (rendered to HTML and PDF by
`nix build .#docs`), walks through a demo deployment and describes each part of it. It
shows the same commands, but AGENT.md's checked steps are the ones to follow.

`init` writes `instance.toml`, the one file that makes a deployment yours,
begins your stores, and prints what only you can do next: the model's token
typed at `secretspec`'s prompt and your account's sign-in. No secret is ever
an argument. The app answers only on your tailnet, to the logins you named;
there is no login page and no public endpoint, by design.

### On your phone

The Android app opens your box. It holds nothing of yours, and one app serves everybody.

1. **Get it.** Open the [releases](https://github.com/fulfilium/suzatary-core/releases) on
   your phone, download `suzatary.apk` from the newest one and open it. Android asks once whether your browser may install apps.
2. **Keep it new.** The file does not update itself.
   [Obtainium](https://obtainium.imranr.dev) does it: add the address
   `https://github.com/fulfilium/suzatary-core` there, and it installs the app and each update.
3. **Name your box.** Connect Tailscale on the phone. Open Suzatary in a browser on your
   computer, go to Settings, and scan the code there with the phone's camera. The app opens with
   your box's name filled in; tap Connect. You can also type the name. The app then keeps this
   box; to name another, clear the app's storage in Android's settings.
   If the app cannot find your box, check that Tailscale says Connected and, if you chose apps
   there under **App split tunneling**, that Suzatary may use it. Then check the name.

If you also have an app of your own, built from [your repository](templates/user/README.md),
the two stand side by side, and Android asks which one opens the code. A `label` in your
profile gives yours a name of its own there.

### What is still rough

- **Mail setup is by hand**, once per account and per provider: Gmail and Microsoft
  through their plugins' sign-ins, Proton through its Bridge.
- **The deployment needs systemd user units.** On NixOS the module declares
  them. On another Linux with Nix, `nix run git+<app>#box -- install` installs
  them, and `install --system` the root parts, the certificate's renewal among
  them ([`AGENT.md`](AGENT.md) section 4.8); this is tested on Ubuntu,
  Debian 13 and Fedora 45.
- **Only an arm64 box downloads the app.** The project's public cache holds the arm64
  builds, so a box whose `uname -m` prints `aarch64` fetches the app once its Nix names that
  cache (AGENT.md section 1; the NixOS lines are there too) and the commit it locks is
  published. On GitHub's arm runner, with Nix
  and the tools installed, the server answered after a little over a minute and 1.7 GiB.
  An `x86_64` box builds it from source: about 45 minutes on a 4-core machine.
- **One person per deployment**, reached only over a tailnet. There is no
  login page by design, and no public endpoint.
- **Push on the phone** needs a Firebase project of your own, which your box names to the app.

## The pieces

| | |
|---|---|
| `app/` | The Rust workspace, one crate per concern (`context.toml` at the repository root names each and what it depends on): `record`, `store`, `inbox` and `secretary` hold the meaning; `os` and `io-*` hold the effects; `server` and `cli` (the one binary) run it; `pages` holds the app's pages; `wasm` is the same core for the browser; `plugin` hosts WebAssembly plugins and `plugin-ics` is the calendar one |
| `web/` | The browser shell: TypeScript in one esbuild bundle, no framework, no npm. It paints the view trees that `app/pages` compiles to wasm |
| `android/` | The portal: a WebView onto your box, holding nothing |
| `nix/` | The units as data, which the NixOS module and the `box` command both print, and the service derivations |
| `scripts/` | The operator's shell, the merge gate, the tests' drivers |
| `templates/user/` | The template of your user repository: your data, and a flake whose lock pins the app you run |
| `docs/`, `memory/` | The architecture, the guide and the designs being built; the project's recorded decisions |
| `tokens.typ`, `web/typst/` | The Typst tokens and the app's Typst kit |
| `OPERATOR.md`, `SECRETARY.md` | The triage agent's and the secretary's manuals |
| `CLAUDE.md`, `AGENTS.md` | The rules every session obeys; the style guide |

[`docs/README.md`](docs/README.md) lists every document and says what it is
for. Read [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) and
[`CLAUDE.md`](CLAUDE.md), the project's constitution, first.

## Built on

- **[Prodrome](https://github.com/fulfilium/prodrome)** — the database: a
  temporal, content-addressed event store with fulfillment semantics, its
  laws tested in its own repository. Its `SPEC.md` is the contract.
- **[Prosopon](https://github.com/fulfilium/prosopon)** — the page framework: the view trees `app/pages` builds, and the TypeScript that paints them. Taken by revision, as the Prodrome is.
- **[typst-design](https://github.com/bmabsout/typst-design)** — the design
  system: the documents' template, the marks and the colour ramps the app's
  tokens are sampled from.
- **[suzatary-plugins](https://github.com/fulfilium/suzatary-plugins)** — the public repository whose flake builds the plugin bundles a deployment may pin.
- **[Typst](https://typst.app)** — every page you read, compiled on the box
  or in your browser.

## Contributing

[`CONTRIBUTING.md`](CONTRIBUTING.md): the gate a change passes, the rule
that a change lands as a series of small commits, and the style guides.

## Roadmap

The project's open tasks, most urgent first, drawn from
[the roadmap's own repository](https://github.com/fulfilium/suzatary-core-roadmap)
at each of its pushes. The picture links to the list, where each task has a
page with its history.

<a href="https://fulfilium.github.io/suzatary-core-roadmap/"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/fulfilium/suzatary-core-roadmap/master/roadmap-dark.svg"><img alt="The open tasks, most urgent first" src="https://raw.githubusercontent.com/fulfilium/suzatary-core-roadmap/master/roadmap.svg"></picture></a>

## License

Either the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)) or
the MIT license ([LICENSE-MIT](LICENSE-MIT)), at your option.
