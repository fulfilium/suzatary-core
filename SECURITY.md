# Security

Suzatary reads its owner's mail, and some of that mail is written by people
who would like it to do something else. Its safety rests on mechanisms, so a
way around one of them is the most valuable report you can send.

## Reporting a vulnerability

Please report it **privately**, through GitHub's private vulnerability
reporting: the *Security* tab of this repository, then *Report a
vulnerability*. Do not open a public issue or pull request for it.

Say what you found, the commit you found it at, and the smallest steps that
show it. A failing test is the best form, written against the fixture
deployment and its made-up cast (`suzatary_connect::cast`). The maintainer aims
to answer within a week. When a fix lands, the advisory is published and you
are credited, unless you ask not to be.

Only the latest commit on `master` is supported.

## The threat model

The adversary writes email. The triage agent reads every new message with a
model, so an injected instruction is assumed to reach that model. We designed
the system so that **at worst such a message mis-triages or writes bad todo
text**, and so that it never reaches a shell, the network, a credential, or
anything that leaves the box.

[`CLAUDE.md`](CLAUDE.md) describes the whole model, and every claim in it names
the mechanism that holds it. *Irreversibles* covers what is human-only.
*Containment* covers what the agent can and cannot reach. In short:

- **Capability records.** Each role holds a record of the effects it may
  use. The agent's has no sending effect, so a send verb would not compile.
- **The fence.** The agent's tools are denied by default except Suzatary's
  own closed, snapshotted verb list.
- **Provisional writes.** The agent's writes are cards in the owner's Inbox,
  performed only by the owner's tap; its record holds the chain read-only, with no write reachable from it.
  The secretary's writes and memory bind only in a round the owner opened that holds no
  other words, and are cards everywhere else, where a public pull request
  carries at most 4 KiB (`secretary::gate::Gate::of`).
- **Silenced senders.** The agent can only ask to leave a queued message's
  sender out of triage, as a card; the owner's tap or terminal decides.
- **The tap.** Sending mail, starting a sign-in or setting a secret takes a
  request from a named tailnet login, with the anti-forgery headers, against
  a stored proposal. Loopback, and so the box's own shell and the agent,
  can never tap. A login writes only as an actor every chain trusts, or the
  app does not start. A send's question names every recipient, in plain ASCII.
  The operator's terminal performs no card that sends or grants sending.
- **The door.** An address is not an identity: every request, loopback
  included, is admitted by tailscaled's whois alone, and one that came
  through a proxy or is addressed to another name is refused. The app
  serves https, or plain http on loopback only, with a Content-Security-
  Policy on every answer and `no-store` on every API answer.
- **The transcript.** A verb answer reaches the model as one line of JSON,
  so a page's text cannot start a line that reads as the owner's.
- **The closed Typst world.** Every authored text compiles with no HTML, no
  plugin, no file, no package and no clock, under a time and memory budget.
  A tripwire admits only the elements and attributes typst writes, and a URL
  only of a scheme that navigates (read as a browser reads it), before the
  browser parses anything. The page draws a link
  out of the app by the host it leads to, its label beside it as text.
- **Secrets are write-only from the app.** A page may set a declared secret
  by name and learn only whether it resolves. A value never comes back.
- **Plugins hold only their imports.** A WebAssembly plugin reaches the world
  through the host's `fetch`, limited to the origins its manifest declares,
  and never holds a credential. A `sink` receives one object and imports
  nothing, so the most a hostile one can do is render that object wrongly or
  send its words to a place its manifest reaches. A `mailbox` reads one
  account over IMAP, and the box keeps a message from it only when the
  message's bytes are bytes the host received in the same call
  (`app/plugin/src/provenance.rs`). No plugin sends mail: a bundle declares
  where its account submits mail, and the host sends the message the owner
  tapped.
- **The box's own configuration.** The operating system's configuration stays
  in a repository of its own. The agent's run pushes to the user repository,
  so a file that grants sudo, network access or services must be out of its
  reach.
- **CI.** Every action runs at a commit id, its version in a comment. To
  update a pin, take the tag's commit from
  `git ls-remote <repo> <tag> <tag>^{}` (the `^{}` line if any) and read the
  diff between the two releases. The job that builds a tree holds no secret,
  and the job that holds the Cachix token runs only `master`'s code. One job
  names the APK key; it holds no write token and receives only the unsigned
  APK.

## What is in scope

Anything that breaks one of those promises. For example:

- a message, attachment or calendar entry that makes the agent act outside
  its verbs, or write as an actor other than itself;
- a way for anything other than the owner's tap to send mail or perform a
  proposal, or for the tap to perform something other than what was shown;
- markup that runs script, or escapes the closed world, in the browser or on
  the box;
- a secret's value, or a redacted identity number in any spelling,
  reaching a page, a log, a transcript or a model;
- a plugin reaching a host, a file or a credential its manifest does not
  grant;
- a stored object the box adopts that verification should have refused.

Out of scope: attacks that start from the owner's own tailnet login or the
box's user account. Those are the trusted base this design assumes.

## What publication holds

Every deployment runs this public repository, and each pull request merges
into its `master` on GitHub. The merge gate runs `scripts/public-tree.sh
--check` over each pull request's tree. Before the merge, the maintainer runs
`scripts/pr-scan.sh` over its commits, their authors and its description. The
Prodrome is public too, and `scripts/public-scan.sh` reads each range pushed to
it. All three hold one invariant:

**Every byte that reaches a public tree is either plain text that both
checks read, or in a file listed by its path and SHA-256 in
`scripts/public-admitted.sha256`, a line a person admitted at a terminal.**

- **The secret scanner** is [gitleaks](https://github.com/gitleaks/gitleaks),
  pinned through the flake, with its maintained rules and the few this
  project adds (`scripts/secret-rules.toml`). It runs offline and never sends a
  finding anywhere. It decodes base64, hex and percent-encoding itself. It
  reads a copy in which every file is named by a number, so its own default
  path allowlist passes over nothing. A test's throwaway key is admitted by its finding's
  fingerprint in `.gitleaksignore`, and its bytes by the manifest, since a
  fingerprint names a path and a line, never the bytes.
- **The term matcher** (`suzatary_held::leak`) finds the owner's private
  terms and this deployment's names as whole words, folded (accents,
  invisible characters and line breaks hide nothing), and addresses, home
  paths, tailnet names and telephone numbers. It decodes nothing.
- **The admitted files.** A file the guard recognises as encoded (a binary,
  base64, hex that reads as text, or text spelled with escapes, at the
  thresholds `suzatary_held::leak` states) fails the guard until the manifest
  lists it. The guard judges the whole file, so wrapping, quoting or escaping
  the line breaks of an encoding does not hide it.
- **Admissions are held.** A new manifest line, a new `.gitleaksignore`
  fingerprint or any change to the secret rules reaches `master` only in a
  pull request that the maintainer read and admitted at a terminal
  (`scripts/pr-scan.sh --admit <path> <pr>`). The Prodrome's scan reads every
  commit of a range and takes `--admit` the same way.
- **An admission follows its bytes.** A line is a person's word about bytes;
  the path says where they stand today. Bytes core's master holds admitted at
  a path the new tree no longer holds them at, standing at a new path with its
  line in the same area (among the test trees, the directories named `tests`,
  `test`, `e2e` or `fixtures`, of one top-level directory; else in the same
  directory), are a move: no new admission, and the gate prints
  `moved: <old> -> <new>`; a `.gitleaksignore` fingerprint the master held for
  the old path follows the file when it is the same but for the path. An
  admission stands only while master holds it, so a line put back where an
  older row had it is new. A copy beside the original, two new places for one
  left, a move out of its area (a test fixture into a shipped directory such
  as `web/static/`, or into `.github/`), other bytes, and any other
  fingerprint wait for a person.

**What "at a terminal" stops.** `--admit` refuses a standard input that is not
a terminal (`[[ -t 0 ]]`), which stops cron, CI and any other unattended
run, but not a shell on the box, which can open a pseudo-terminal. The agents
that run here hold no shell (CLAUDE.md, Containment).

What each layer does **not** catch, by design:

- A term inside an admitted file is the admitting person's to see. The
  matcher reads that file's plain lines, never what it encodes.
- gitleaks finds only what its rules know. A secret in a shape no rule
  describes passes it, and the matcher does not look for secrets.
- The matcher finds only the terms on the lists and the shapes it states.
  A private fact nobody listed, written in plain words, passes it.
- The thresholds are thresholds. Below them, encoded text passes the
  matcher as text by design: a few escapes or short tokens, byte arrays,
  UTF-16, encodings the guard does not recognise, a sealed slot's ciphertext
  (neither check reads inside a `Locked(key='…', box='…')` box of 256·k + 16
  bytes), and a payload cut across files that are each under the thresholds.

The guarantees are the plain-text checks (gitleaks and the matcher), the
admission of opaque bytes by a person, and the review of every pull request
before it lands. The thresholds catch the accidental (a pasted mail body, a
fixture of encoded text); they do not stand in for that review.

## If something private was published

This repository's `master` only climbs, and no script rewrites it. A leak that
reached it is the **one stated exception**, and the owner decides at the time
whether to take it. Rewriting the history cannot recall a clone, a fork or a
cache. So the remedy for a key is always to revoke it, and the rewrite only
limits who finds it later.

1. **Stop merging.** Merge nothing until the leak is out of `master`'s
   tree. Revoke a key or a password at its issuer now, before anything
   else; nothing below makes a published key safe.
2. **Teach the guard.** Add the leaked word to the data repository's lists
   (a secret's shape to `scripts/secret-rules.toml`, or a rule to
   `suzatary_held::leak`, each with its throwaway-tree test), so the next
   check fails where this one passed. Confirm that
   `scripts/public-tree.sh --check --strict` now finds it in `master`'s tree.
3. **Remove it from the tree.** Merge a pull request that takes the text out.
   The gate's `public-tree` step must pass on it.
4. **Rewrite the history, once.** In a fresh clone, remove the path or the
   text from every commit that holds it (`git filter-repo`), and push the
   result over `master` with `--force-with-lease`. Keep each commit's
   `Source:` and `Skipped:` trailers, because a deploy reads them on older
   commits. Record the rewritten commits in a commit of the data repository.
5. **Repin every deployment.** A user repository's `flake.lock` names a
   commit that the rewrite removed. Run `scripts/deploy.sh` with the rewritten
   commit that the deployment should run.
6. **Ask the host to forget.** Ask GitHub to purge cached views of the
   removed commits, and treat what leaked as known to anyone who looked.
