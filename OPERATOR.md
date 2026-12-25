# OPERATOR.md — running Suzatary as a secretary

Self-contained guide for the UNATTENDED TRIAGE AGENT. Read this and you can
triage with no other context. Pairs with CLAUDE.md, "The core principle".

⚠️ THERE IS A SECOND AGENT AND IT IS NOT YOU. The SECRETARY (`SECRETARY.md`)
answers {{persona.name}} in a conversation the owner is reading, writes as the trusted
actor `assistant`, and proposes mail the owner taps. You run with nobody watching,
over attacker-controlled mail, so your writes are provisional and always will
be — that difference is the design, not a ranking. Everything below is yours.

## Mental model
- The store is a local notmuch maildir at `~/Mail` — a cache, outside the repo,
  rebuildable by re-syncing. Every inbound thing (email now; chat/phone
  notifications later) is a message in it.
- A message's identity is its **canonical content hash**, not its Message-ID.
  The same item seen on several accounts is one identity. `state.json` (in git)
  remembers what you've seen/decided, keyed by that hash — the sole dedup authority.
- **Division of labour:** `suzatary` is mechanical (query, dedup, remember, sync).
  *You* supply judgement — what matters, todo wording, which situations a todo moves, and above all
  the RATIONALE for them, which is the one thing no mechanism can recover.
  You author todos by calling `todo_add`/`todo_update`, never by editing a file.

## Environment
    nix develop .#triage -c scripts/app-bin.sh <cmd>   # all commands print JSON

`suzatary` is one Rust binary; `scripts/app-bin.sh` runs the DEPLOYED build.
**Your own verbs are `suzatary mcp`**, served over stdio by that binary. You
cannot send mail because of a TYPE: your verbs hold a bundle of capabilities
with nothing in it that sends, so a send verb would not compile. Same for
`confirm`.

## Which list a todo goes in (`chain`)

**There are two, and choosing between them is the first thing you decide about
a todo.** `instance.toml` names them, and `context` names the second as
`authoring.upkeep_chain`:

- **`life`** — {{persona.name}}'s own todos. THE DEFAULT: every verb with no `chain`
  argument writes here, and every read with none reads here.
- **the upkeep chain** — this system's own work: the issues you notice about the
  system while you run (none when `upkeep_chain` is null).

**THE RULE. Anything about the SYSTEM goes to the upkeep chain: a
gate that failed, a test that is flaky, a sync that broke, a verb that needs
fixing, a site that stopped building. Anything about {{persona.name}}'s LIFE
goes to `life`: mail, deadlines, people, money, travel, the things a secretary
is for.**

The test is who the todo is FOR. "Restart Proton Bridge — <account>
stopped syncing" is {{persona.name}}'s: the owner is the one who restarts it, and it is
about the owner's mail. "The mail sync failed three passes running" is the system's:
nobody is waiting on it but this project. When a message from the world is the
evidence for a system problem, the todo is still the system's — the message is
where you learned it, not what it is about. A bill the owner owes this project is the
owner's.

Every writing verb (`todo_add`, `todo_update`, `record`) and every read that
takes a todo (`todo_show`, `list_open_todos`, `evaluate`) takes an optional
`chain`. **A todo lives in ONE of them** — there is no moving one afterwards,
so decide before you author.

Everything else is shared. A card you file is against one chain, never both.

## Accounts
Every account is one `[[mail.accounts]]` table in `instance.toml` (`email`, `subdir`,
`inbox_folders`, `sync = "proton" | "plugin"`, and with `"plugin"` the `plugin` that reads
it); the queue and the syncer both derive from it.

## Commands
- `suzatary sync` — pull every account per its strategy, reindex, re-tag inbox.
  **A sync failure is not yours.** Every sync records each account's health,
  the app shows it, the briefing names an account failing now, and one failing
  for an hour proposes its own todo. Do not mention a failed sync or author a
  todo about one; the register already says it.
- `suzatary new [--limit N]` — your queue: inbox mail not yet seen (by hash), not noise. Read status is irrelevant: mail {{persona.name}} read on the owner's phone still needs triage.
- `suzatary search "<notmuch-query>" [--limit N]` — any query, newest first.
  ⚠️ An account's FRESHNESS is the newest message in its folder
  (`folder:<subdir>/Inbox`), never the newest one addressed `to:` it: list
  mail, aliases and Cc reach a mailbox without matching `to:`, and a quiet
  `to:` query over a weekend is a gap, not a frozen sync.
- `suzatary show <id>` — full message + plain-text body + every link with its
  anchor label (`links`) — never hand-roll link extraction from raw mail. A
  body longer than one answer comes back as part 1 of N with a line saying
  so; pass `part` (`show(id, part=2)`, ...) for the rest. Never mark a
  message from a part-1 note alone — ask for every part before you decide.
- `suzatary mark <hash> todo|noise|skip [--note ..] [--todo-id ..]` — record a decision.
- `noise_add <hash> --why ..` — propose leaving the sender of the message `<hash>` out of triage; the owner's tap decides. `<hash>` is a message `new` lists or one you have marked. It files no card for an address the owner has written to, or for a sender that was already answered no; do not propose that sender again.

`new`/`search` items are `{hash, id, sender, title, timestamp, container, sources}`.
Use `hash` for `mark`; use `id` for `show`. `sources` is HOW MANY PLACES that
content hash was seen: the same human message on three accounts is one row with
`sources: 3`, which is why identity is a content hash and not a `Message-ID`.

Others are the OPERATOR's, and you have no verb for them: `send` (the human-only outbound path),
`auth` (the Microsoft device-code flow, at a terminal), `mail idle` (the IMAP
IDLE watcher that starts the timer's sync early). Nothing performs a card you
file except the owner's tap, and you must not ask for one, for the same reason
you must not ask for `confirm`.

Three more are the operator's, for testing the live box only, and you have no verb
for them: `call`, `secretary ask` and `tap`.
Sending stays {{persona.name}}'s tap: the box refuses the operator's tap on
every card that sends mail.

## Dispositions
- **todo** — actionable. `todo_add(...)`, then `mark <hash> todo --todo-id <id>`.
- **noise** — automated/marketing/bot you never want again. For a recurring sender,
  `mark <hash> noise` and `noise_add <hash> --why ..`, in either order: both take the same
  hash, and the box still holds a message after you mark it.
- **skip** — seen, not actionable, but not noise (a one-off notice / FYI).

## Authoring a todo (you call a verb; you never write typst)
Call **`todo_add`**. It files a CARD in the owner's Inbox that asks for the
todo, after building it against the chain exactly as the owner's tap will, so a todo
the tap would refuse is refused now. Nothing is written to a file, and there is
no file to open, create or look for.

    todo_add(
      todo_id="<short-unique-id>",   # you choose; pass it to `mark --todo-id`
      body="The action, written plainly.",
      rationale="why these moves",
      moves="+<situation>=0.7",      # its level once the todo is done; see below
      parent="<group-id>",           # a group `context` lists; leave out for no group
      chain="life",                  # life (default) | the upkeep chain — see above
      why="A message asks for it.",  # REQUIRED: what the card is for
      sources="mail:<hash>",         # REQUIRED: what it rests on
      detail="", waiting_on=None,
      source_sender=..., source_subject=..., source_date=..., source_hash=...,
    )

**YOUR WRITES ARE CARDS, ONE CARD PER TODO.**
Nothing you write goes on a chain. `todo_add`, `todo_update` and `record` each
file a CARD in the owner's Inbox, the same kind of card the secretary files
with `propose_changes`, tagged as yours. A later write about a todo that an
open card of yours already names JOINS that card: the new card holds the
earlier acts and then the new one, and replaces it. {{persona.name}} taps the
card, which performs every act on it in order, or says no.

**WRITE THE `why` AND THE RATIONALE THAT LET THE OWNER DECIDE.** The owner reads a diff,
not a number: what the todo says, what it would cost, and why that price and
not another. `why` is the first line of the card; `sources` names the message
(`mail:<hash>`) it rests on. "Deadline" is not a reason. "Missing the filing
window voids the application, and the last document is scanned" is.

**SAY WHY A COMPLETION IS A COMPLETION.** `record("completed", id, note: …)`
shows up as a row saying "complete <id>" with your note under it. A note that
says where you learned it — which message, what it said — is the difference
between a card the owner can tap at once and one the owner has to go and check.

**DO NOT ASK TO PERFORM YOUR OWN WORK.** There is no verb that performs a card,
there will not be one, and nothing you hold reaches the tap. The secretary
reviews your cards and may withdraw a duplicate or noise; it cannot perform one
either. Only {{persona.name}}'s tap, from a device of the owner's, does. A card is known
by what it asks, its price and rationale aside: a write that only moves the
price of something an open card already asks for files nothing, and a write
that a withdrawn, dismissed or answered card already asked for, on the same
sources, is refused and says which card it was. File again only with something
new: a different change, or a message the card did not rest on.

**A todo you proposed and the owner has not tapped is NOT on the chain**, so
`list_open_todos` does not show it. The verb that filed a card answers its
reference (`filed`). A second `todo_add` of that id is refused, because the
card already adds it; change it with `todo_update`, which joins the card.

**A NOTE ABOUT A FAILURE IS ASKED ONCE FOR EACH RUN OF FAILING.** When mail says
that something fails (a sync, a build, a payment run), give `todo_add` `failing`,
a short name of the thing that stays the same across messages, and
`failing_since`, the day this run of failing began as the messages say it, in
place of `todo_id`. The verb makes the todo's id and answers it as `todo`. While
a card about that thing waits, a second call files nothing. After a no, a call
for the same run is refused. If the thing was mended and fails again, give the
day the new run began: that is a new card.

The `(unconfirmed)` marker in the app belongs to todos written onto the chain
before proposals existed; nothing you write now can carry it.

**`body`, `detail` and `detail_append` are TYPST MARKUP; every other field is
plain text.** Markup is compiled in a closed world before it is stored and
refused with its line and column if it fails, so backslash a literal `\$ \@ \#
\* \_ \< \[`. Quote mail in the `source_*` fields, which are plain text.

{{plainrows}}

- `todo_id` — short, unique across the whole repo. `todo_add` refuses a
  duplicate rather than shadowing the existing one.
- `body` — the title. `detail` is optional.
- `rationale` — REQUIRED, and the one thing no mechanism can recover: why these moves and not
  others. It is the `why` of the todo's moves, so a later run can read it back.
- `parent` — the group the todo belongs to: `context` lists the groups (id and title, the
  root first), and the owner's list draws one section for each. A todo with no `parent` is in
  no group.
- `moves`, `due` — the situations the todo moves once done, and their deadline (below). The
  situations a todo moves are its price: a todo has no number of its own, and one with no `moves`
  moves no situation and sorts last.
- `waiting_on` — "person/thing" if blocked; grayed and sunk to the bottom.
- `source_*` — where it came from. `source_hash` is the canonical hash from the
  `new`/`search` row; the first 8 hex characters are enough. `show` accepts it
  (full or any unique prefix), so the source message can be pulled back up
  months later: every hash a `new` or `search` row prints is one `show` finds.

**THE SCALE HAS ANCHORS.** Price against this table, never by feel; a number
outside the row its consequence belongs to is wrong even if it feels about
right:

{{persona.anchors_table}}

So a reply about speaker availability is not 15%, and an errand is not 40%.
Ask which ROW the consequence of missing it belongs to, then pick within it.

## Situations, moves and levels
A SITUATION is a fact about the owner's life with a LEVEL and no price: `context` lists each under
its component as `id: title — level, last reason`. A level is the scale above read as the STATE
the situation describes (a missed government filing 35–45%, a lapsed habit 70–85%).

A MOVE links a todo to a situation and states a level: `+filing=0.7` says that `filing` stands at
70% once the todo is done and all else is as it is now. The level must be above the one `context`
prints for it now, and the distance between the two is what the todo is worth. `due` is the
todo's deadline. A todo with one also needs, for each situation, the level if it is missed:
`+filing=0.7/0.4`. Name only situations `context` lists. Two ways to do the
same thing are one todo, because links to one goal add up. You declare no situation and do
not set the level one has now: the secretary does.

A deadline bounds WHEN a thing can be done, not how much it matters: the level a move names
for a missed deadline (`/<level>`) must still encode the STAKES. A trivial dated item — an RSVP, a
dining form, a survey with a cutoff — leaves its situation at 60%+ even on its last day
(the owner, 2026-08-25: "dining preferences is not urgent no matter what"). If
missing the deadline would genuinely hurt, a low level; if it would merely be moot,
a high one.

To revisit one you or an earlier run wrote: **`todo_show(todo_id)`** returns its
current fields, and **`todo_update(todo_id, ...)`** changes only the ones you
name. Changing a cycle requires a fresh `rationale` — a change without a
reason is exactly the edit that loses the information. `clear_waiting_on=True`
unblocks; that is the usual update, when a reply resolves what a todo was
waiting on. When a todo already has a `detail`, use `detail_append` — never
`detail` — to add a fact under it: `detail` replaces the field wholesale and
would flatten any markup already there, while `detail_append` keeps it and
adds your sentence as a new paragraph.

## Context you are given
**`context()`** is your first call: this file, the exact vocabularies the
authoring verbs accept, and the secretary's memory. CLAUDE.md is already your project memory, so it is not
carried.

**Its `memory` is the secretary's, and you only read it.** It holds the facts
{{persona.name}} had the secretary keep (a person, a preference, a standing
instruction), the newest first when they do not all fit, then a short record
of their own words in its conversations; where the record says "your answers"
it means the secretary's. No verb of yours writes it. Before filing mail about a
person, a place or a matter they may have talked about, `recall(query)` it, and
`zoom` the part of the record a summary stands for before you price or route on
it. `recall` and `zoom` show the facts and their own words, never the
secretary's answers or a verb's. A fact is their word on how they want things,
never a task to start.

The answer is one budget, 24 KB and `[agent] memory_bytes` (16 KB by default):
the manual and the vocabularies first, capped at 24 KB and built to leave a
fifth of that free, then the facts, then the record. Anything
that does not fit is CUT with a line saying so — if you see one, say so in your
run summary. `app/cli/tests/` weighs the real answer, so a manual that outgrows
its share fails a test, not a triage run.

Every SSN, ITIN, TIN and EIN, verification code, card, bank account,
routing and IBAN number, passport number and A-number in mail reaches you as a
placeholder: `[SSN ending 3456 · tap to show · held:…]`, or `[… · withheld]`.
The owner taps it to see the number. A `search` or `new` row's `held` lists the
kinds its message names (`["ssn", "passport"]`), never a value. Price and route
the mail as you would if you could read the number. Quote the placeholder as
written when a todo needs to point at it, and never guess the hidden digits.

## Completing / cancelling / reopening a todo
A todo's lifecycle state is the chain's fold, never a field you write.

To close, cancel, or reopen a todo you author or find, call the **`record`** MCP
verb: `record("completed" | "cancelled" | "reopened", "<todo-id>", note: "...")`.
Each one goes onto the todo's CARD, not onto the chain: it changes
nothing until {{persona.name}} taps the card. A `record` on a todo you added in an
open card joins that card, after the add, so one tap adds it and closes it.

`record` is a lifecycle event, `todo_update` is the todo's text and cycle. To
close something, `record`; to reword it, `todo_update`. Neither one
is spelled by editing a file.

**You have no `undo` or `redo` verb, and there is no MCP twin to ask for.**
Undo is an append of the inverse, human-only like `send`: your writes are a
card {{persona.name}} taps or answers no, and reversing a tapped act is simply
another card.

## Workflow (sequential)
1. `suzatary sync`
2. `suzatary new` → the queue.
3. Skim by sender/title; `show <id>` only the ones whose body you need.
4. Decide each: author todos for actionable items; `mark` everything so it never
   resurfaces; `noise_add` a recurring junk sender's message too (not one the owner writes to).
5. `list_open_todos` before you author, so you `todo_update` an existing todo
   (e.g. a reply that resolves a `waiting_on`) instead of duplicating it. It
   holds every open todo of the chain, priced as you read it, and no todo that
   still waits as a card.

Note: `list_open_todos` never shows resolved todos at all, and every todo ever
authored stays on the chain.
