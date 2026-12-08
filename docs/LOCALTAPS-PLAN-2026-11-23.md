# Taps and settings writes as local writes (2026-11-23)

The design that stage 4 of `docs/LOCALWRITES-PLAN-2026-11-01.md` builds from: what is left of
the roadmap task `localwrites` once a message, a rename, a topic and a todo act are objects the
tab seals. Nothing here is built. It revises that plan's §4.5, §4.6 and stages 4 to 6 where
they disagree, and says so. Paths are relative to the repository root, measured on 2.1.230.

## 1. What is left, counted

| Write | Route today | Its client | What makes it the owner's | What stops a replay |
|---|---|---|---|---|
| tap a card (and a card's fix) | `POST …/proposals/{n}/tap` (`app/server/src/serve/proposals.rs`) | `api.ts` `tapProposal`, `fixProposal` | a `Tap` minted by `Tap::of` from the request's device signature and the CSRF triple (`app/signatures/src/signatures/tap.rs`) | the request's name (`request_name`: method, target, `at`, nonce, body digest, key) answered from `requests/` within `WINDOW_SECONDS` (600 s) |
| dismiss, acknowledge, drop | `…/dismiss`, `…/acknowledge`, `…/drop` | `api.ts` | the same door | the same record |
| forget a fact, retract a summary, cancel a watch, erase, build a coding card | five routes under `/api/secretary`, `/api/mail`, `/todo/{id}/build` (build: now an ask) | `api.ts`, `pages/` | the door's signed request | the same record |
| push token | `POST /api/act/device` | the page inside the APK's WebView (`app/pushtoken.ts`); the APK's Java posts nothing | the page's device signature | the token is a register: posting it again changes nothing |
| ask to trust this device; a pairing code | `POST /api/act/key`, `POST /api/act/pair` | `pages/settings.ts`, `app/pairing.ts` | nothing yet: the device is untrusted, and the code or the owner's tap on the filed card proves it | the pairing file's lock: one use, five tries |

That is 12 POST routes, 7 request bodies in `app/api/src/wire.rs` (`Tapping`, `Endorsing`,
`Reasoning`, `KeyAsked`, `Pairing`, `Registering`, `Erasing`), 12 `http.act` calls in
`web/src/wire/api.ts`, 298 lines of in-memory pending state (`intents.ts`, `intentsync.ts`,
`asks.ts`) and one more record of what happened (`requests/`), beside the stores. A message, by
contrast, is one thing: a signed object in a store the tab replicates, drawn at once, whose
receipt is more objects (stage 3). The settings page writes nothing of its own: its writes are
the setup cards' taps and the two device asks.

The aim is that a tap, a message and a settings write are one kind of thing, and that an effect
is two kinds of object and no more:

1. **the tap**, the owner's signed object that says an effect is to take place on a card;
2. **the outcome**, an object the executor writes that composes with the tap to say the effect
   took place, or was refused, or failed, each in words. Only the deployment's own performer writes
   one: the inbox's admission rule takes an outcome from its key alone.

A card is a fold over the two. There is one executor, on the host `<data>/FETCHER` names
(`suzatary up` refuses elsewhere), so nothing arbitrates between executors, and a tap is performed
whenever the executor comes to hold it.

**Counted, for an effect on a card.** Today: 4 routes (tap, dismiss, acknowledge, drop) with 3
request bodies, the `requests/` record, a submit that holds `submit.lock` for the whole effect,
and 7 responses written into the inbox (`Sent`, `Applied`, `Acted`, `NotSent`, `MayHaveGone`,
`Checked`, `Dismissed`): 16 things. The first draft of this note kept the 7 responses and added a
replicated claim (`Trying`), an epoch rule and a stale-tap rule: 10 things, beside the objects.
After: 2 kinds of object (the tap, the outcome), the one executor, and its look at start: 4
things, beside the store objects every write already has (acceptance is the box's frontier
holding the object; a refusal at the store's door is a `Refused` in the asks store). What
stays a request is what cannot be an object: the untrusted device's ask (it can sign nothing the
box trusts), the held value's reveal (a read) and the client-error beacon.

## 2. A tap is an object

A tap is a change to the inbox, `Tapped { proposal, answer }`, sealed in the tab over the heads of
that proposal's register as the tab drew them, signed by the device key, kept in the device's row
and drawn at once. `answer` says what the owner asked: perform it (with today's `Tapping` without
the transport: the note, `always`, a Device card's endorsement, and for a Secret or GoogleClient
card the value sealed to the card's one-time key, LOCALWRITES §4.6), dismiss it with a reason, or
drop a coding session with a reason. A dismissal is a tap whose effect is that the card closes;
there is no acknowledge, since nothing is left for the owner to check (§4).

- **Why it is the owner's.** The inbox's admission rule takes a `Tapped` only under a `Signed` by
  a key the history trusts for an actor of `web.act_as`, at the seat its key speaks from, and
  refuses a `Tapped` of a card that sends mail (`Sending::of`) signed by the root key: the rule
  `Tap::performs` applies today, moved to the store's door. The actor is the poster's mapping,
  never a field the tab chose (the replica write rule of CLAUDE.md).
- **Why it is this card.** It names the proposal by its `ProposalId`, the content name of the
  filed proposal, so the signature covers the message that was shown, not an index into a
  transcript that a later line can move. Its `deps` are the proposal register's heads the page
  drew, so a tap of a card revised or answered since is concurrent with that answer, and the
  executor refuses it in words (§4).
- **Why a replay is no second tap.** The object's name is the SHA-256 of its literal, which holds
  the store's genesis, the deps, the event with its `at` and actor; its `Signed` holds the key. A
  retry posts the same bytes, so the box answers `already` with no time window: the request hash
  is the object's name, and the store is its record. A new tap needs a new signature, which only
  the device's non-extractable key makes. `requests/` keeps only the pairing ask and the reveal.
- **What a request hash no longer does.** It no longer stops a second effect: the request is the
  tap, and the effect key is the proposal (LOCALWRITES §2.2). Two devices tapping one card are
  two taps and one effect.

## 3. The card is a fold, and what is drawn when

Every state below is a reading of the tab's replicas of the inbox and the asks, so a reload, a
second tab and a second device draw the same thing. The tab never draws an outcome from its own
tap.

| The replicas hold | Drawn on the card | Why it is true |
|---|---|---|
| the own tap, not in the box's frontier | "Tapped 14:02 · not at the box yet"; after 5 s offline, the shell's outbox line | the device holds the tap; nothing has happened in the world |
| the tap in the box's frontier, no outcome | "Tapped 14:02 · at the box" | the executor holds it, and performs it or finds it done |
| an outcome that it took place | "Tapped 14:02 · sent 14:03" (or applied, or acted), and "found in Sent" where the executor found it rather than performed it | the executor's object, from the sink's answer or from the sink's input |
| an outcome that it failed | "Tapped 14:02 · not sent: <why>", Tap again | the sink said nothing left |
| an outcome that it was refused | the card as the box holds it, with the refusal in its words, until the person dismisses the notice | the executor performed nothing |
| a `Refused` of the tap at the store's door | the same, in the door's words | the box never took the tap |

A tap drawn as done before its effect ran would be a lie, so "sent" is drawn only from an outcome.
Each outcome is a climb of the inbox's `Phase`, so the drawing only moves forward, except to a
refusal, which returns the card to the box's state. "In flight" is not a state of its own: a tap
the box holds with no outcome is "at the box", which is all the owner can know.

## 4. The executor, and the objection

**The objection, as strongly as it can be put.** Convergence is a statement about states: two
replicas that hold the same objects read alike, whatever order they received them in. An effect
in the world is not a state. Sending a mail twice is not sending it once, and no join undoes the
second. Worse, a replicated tap is read by more than one process over time: the executor after a
restart, a box restored from the vault. Each sees "tapped, no outcome", and an executor that
performs every such tap would send again whatever a run that died had already sent. And a tap
delayed by a train journey is performed hours after the owner decided. The HTTP route avoids this
by making the tap and the effect one exchange the owner watches.

**What the design does about exactly that.** It does not make mail idempotent, which it cannot
be. It uses what the effects plan already holds: every sink is confirmed by its input (EFFECTS
§9.5), and names its effect by the proposal.

1. **One executor performs.** It reads the taps that no outcome answers, in the store's order. A
   tap accepted while this run of the executor lives is performed at once: no earlier run could
   have held it.
2. **A proposal held at the executor's start is looked for first.** A proposal that holds a tap
   no response answers when the executor starts may have been performed by a run that died before
   it wrote its outcome, or by a box whose outcomes a restore lost. The look is per proposal, not
   per tap: a second tap of the same proposal that arrives after the restart would otherwise
   perform at once and send what the dead run sent (the law of §8 found this). So until some
   response answers the proposal, every tap of it waits for a read of the sink's input for the
   effect the proposal names:
   - found: it writes the outcome (taken place, found, with the reference that found it) and
     performs nothing;
   - not found, by a read of that input that began at least the sink's filing bound `F` after
     the executor started: it performs the tap.
   The read must begin after the start so it cannot be a read from before the effect; it must
   wait `F` so that an effect handed to the sink just before the death has had time to show.
   Meanwhile the card reads as any tap the box holds with no outcome ("Tapped 14:02 · at the
   box"): the look is no state of its own. A read that fails (the sink's server away) is a read
   not made: the executor reads again, performs nothing, and the card stays as it is, however
   long that takes. A sink with no input to read (`Sink::Immediate`) performs at once.
3. **Each sink names its effect by the proposal, and files where it is read.** Built: every sink
   that acts in the world takes `suzatary_base::effect_name::EffectName`, which
   `ProposalId::effect` mints (`e` and 32 hex digits of SHA-256 over the id), so it cannot be
   called without one:
   - **mail** (`Email`, `Forward`): `Post::send` takes the name, and the message's
     `suzatary_mail::mail::message_id::MessageId` is `<name>@<the sender's domain>`. The account's
     Sent, which the server files, is read by a sync of that folder alone. `F` is 120 s.
     `suzatary send` at a terminal names its message `Named::Typed` (its instant and process),
     which nothing looks for again. `AuthSend` is a consent, not a send (below).
   - **calendar event**: the name is the Google event's `id` and the Microsoft event's
     `transactionId`. An insert of an id Google holds answers 409, read as `Inserted::Held`, an
     outcome that names the event, so the insert is its own look. `F` is 0.
   - **patch**: the branch is `secretary/<name>`, and a push of the same commit to it changes
     nothing. `F` is 0.
   - **coding session**: its link is the name's first 12 hex digits; its input is its report on a
     `claude/` branch that carries the link.
   - **sign-ins** (`Auth`, `AuthSend`, `GoogleSignIn`, `SignIn`, `SignInCode`, `UnlockStore`):
     their effect is a consent the owner gives in a browser; performing again offers the consent
     again, and changes nothing until the owner answers.
   - **reads** (`Web`, `DriveRead`): no effect in the world beyond the request; performed again,
     the request goes again.
   - **writes to the box's own stores** (a todo change, a remember, a device, a secret, an
     instance edit): state updates under their store's hold and compare-and-swap, which the
     executor applies once by the tap's name in that store.
4. **The windows that remain, named.**
   - **mail filed late.** A message the server accepted from a run that died, and files into Sent
     more than `F` after the executor started, is sent again. The read waits `F` from the start,
     not from the death, so the window is the server's own filing delay past `F`.
   - **a coding session.** Its report arrives minutes to hours after it fires, so a session fired
     by a run that died is not seen by the look, and fires again. No `F` closes this; the window
     closes only if the routine answers a second fire of the same name with the first.
   - **reads** run again, as above.
**Taken out of the earlier draft, one sentence each.**
- **The replicated claim (`Trying`):** with one executor there is no other to exclude, and the
  look at start covers a run that stopped by reading the world rather than a record of intent.
- **"May have gone: check Sent" and `Checked`:** the look reads the same Sent the owner would
  check and writes the outcome itself, so nothing is left for the owner but the windows above.
- **The epoch rule for a restored box:** a restore leaves taps with no outcome, which the look
  covers as it covers a restart (point 5), with the same windows and no other.
- **The stale-tap rule:** a tap is performed when the executor holds it, and the card shows when
  it was tapped and when it was performed.

**The seam.** "Who performs a tap" is the one executor today. Should a second executor ever be
wanted, that sentence becomes "the holder of the tap's claim", a lock to be designed in the store
library then; no object stored under this design would change, since the tap and the outcome name
the proposal and not their executor.

5. **A restored box** holds taps whose outcomes the restore lost; they are taps held at the
   executor's start, so the same look covers them, with the same windows. Mail is a cache rebuilt
   from the server, so the Sent it reads is the server's, not the vault's.
6. **A late tap is performed.** A tap delayed by a train is performed when the executor holds it;
   the card says when it was tapped and when it was performed, so the owner sees both. The tap
   rests on the card as drawn, so a card revised or answered since is a different card (§2).
7. **The card that is gone.** A tap that arrives after its card was dismissed, withdrawn, revised
   or performed from another device is answered by that settled response, which the card draws in
   words ("dismissed on another device at 13:40"; "sent from another device at 13:41"). The
   state register only climbs, so no response can be written over a settled card: the executor
   writes nothing for such a tap and performs nothing. A tap the executor tries on a card that can
   still be performed and the sink or the box refuses is answered by a `NotSent` with the words.
   A dismissal and a tap held at once are a conflict shown whole, and the executor performs
   nothing in conflict (`inboxschema`).

## 5. On a train with no signal

The person taps Send. The card reads "Tapped 14:02 · not at the box yet" at once, and the shell
says the tab is offline. That is true: nothing has left the device. The tap is in the device's
row, so closing the tab, rebooting the phone or opening a second tab keeps it and draws it the
same. When the network returns, the exchange posts it once; the post is idempotent by name, so a
post whose answer was lost is posted again and costs nothing. If the card is gone by then, the
refusal says why (§4.7); if not, the executor performs it, and the card reads when it was tapped
and when it was sent. The person never reads "sent" for a mail that has not been sent.

## 6. The Android client

The APK's Java posts nothing: it reads `GET /api/portal` (`Pairing.java`) and `GET /api/fold`
(`Widget.java`) and hands the push token to the page. Every write comes from the box's bundle in
the WebView, which the box serves, so it moves with the box and a page of an older contract is
told to reload by `CLIENT_MIN`. So a client two releases old keeps working as long as two
contracts hold, and every stage pins them: `GET /api/portal` and `GET /api/fold?limit=` answer
the shapes the APK reads, and the CSRF check keeps taking a WebView request that carries no
`Sec-Fetch-Site` label (`csrf.rs`'s "the Android shell's own registration carries no bundle").
The push token becomes an `Asked { Push }` object the page signs, so the APK is untouched.

## 7. Which routes go, and when

- **Stage 4, taps.** The inbox becomes a store the tab writes (`Written`), with its admission
  rule (signer, seat, sending cards, the card's `ProposalId`). The tap and the outcome; the one
  executor with its look at start; each sink naming its effect by the proposal (the mail's
  Message-ID first); the secret sealed to the card's key. Goes: `…/tap`, `…/dismiss`,
  `…/acknowledge`, `…/drop`, `Tapping`, `Endorsing`, `Reasoning`, `proposals.rs` (258 lines),
  `submit.lock`'s hold over an effect, and `MayHaveGone` and `Checked` as things written
  (stored ones are read forever). The setup cards are taps, so the settings page's writes move
  here.

  **The cut, five pull requests, each landing alone with the laws it makes true.** The routes
  stay until the page that replaces them ships, so every pull request leaves a working tap.
  1. **The door** (built first). `Said::Tapped` in the inbox schema, in a register of its own
     (`InboxRegister::Tap`), as three constructors, `Tapped` (perform, with the note and
     `always`), `TappedDismiss` and `TappedDrop` (each with a reason); the inbox as a store the
     tab writes (`InboxRule`, `WrittenName::Inbox`); the rule's refusals: anything but a tap, a
     tap of a proposal the store does not hold, and a perform of a card that sends mail under the
     root key. Law 6 (only the owner's device sends: `inbox_rule::only_the_owners_device_sends`).
     Law 3 (a retry is the same request) is the shared door's: `lines_rule::a_tab_s_lines_sealed_as_the_box_seals_them_are_taken_once`
     tests it, and `cli/tests/stores.rs` posts a tap twice. Only a
     perform is refused to the root key, as the route refuses it today: a dismissal sends nothing.
     No route, body or page changes; the web's `stores.Written` leaves the inbox out until the tab
     seals a tap (3). The outcome objects need nothing new here: the inbox already
     writes each outcome as a `Responded` (`Sent`, `Applied`, `Acted`, `NotSent`, `Refused`,
     `Dismissed`), the box appends them past the door, and the door refuses every one posted. A
     tab has no right to write an outcome, so the plan's "an outcome from the root key alone"
     is the same refusal, and no clause of the rule holds the root key for it.
  2. **The executor** (built). `serve/executor.rs` holds the one function that performs a tap
     (`State::perform`, through the `Perform` the route called before) and the loop that reads
     the taps no response answers; the pure decision is `suzatary_inbox::secretary::executor`
     (`Executor::due`), with the look of §4.2 per proposal held at the start. The mail's
     Message-ID already names the effect (`EffectName`); its look is a notmuch query for
     `mid:/^<name>@/`, read after `F` = 120 s. The tap, dismiss and drop routes write a `Tapped`
     (after the checks they make today, the sending seat included) and call `State::perform`;
     the loop is nudged by a tab's post and reads on its own each minute. A tap that carries a
     value, an endorsement or a fix is performed by the same function without a `Tapped`, since a
     stored tap holds none of those until stage 4. `Tap::of_stored` mints the loop's witness at
     the device seat: the door and the route have judged the seat already, and a stored tap
     does not say which key signed it. The `found` response is `Done::Found { reference }`; it
     reads as `Phase::Sent`, so the order of phases and the wire do not change. Laws 1 and 2.
  3. **The tab taps** (built). The inbox is one `object_rows::Store` over the inbox's skeleton,
     the generic store the topic stores and the chains are, so the tab's own writes, their
     signing, hand-over, refusals and let-go are that store's, not a second path. The wasm module
     spells a `Tapped` (`tap_event`), `Store::append` seals it over the proposal's heads,
     `written.own` signs and keeps it, and the exchange posts it as it posts every store's
     writes. The card is `tap_drawn::drawn`, a function of the card's reading and of what the
     device holds of its own taps (`Here`): "not at the box yet" for a tap the box's frontier
     lacks, "at the box" for a tap held and unanswered, the box's words for a tap refused at the
     door; a response, never the tap, says "sent". A refusal stands until the person taps the
     card again or a response settles it, so the plan's "until the person dismisses the notice"
     is no control of its own. The check of a send that may have gone is a constructor of the
     tap (`TappedChecked`), performed only on a card that reads `MayHaveGone`, and the executor
     records it as `Checked`. Goes: `…/dismiss`, `…/drop`, `…/acknowledge`, `Reasoning`, the
     `always` field of `Tapping`, the plain branch of `…/tap`, `State::file_tap` and
     `State::gate`. The page's wire changed, so `CLIENT_MIN` rose to 19. Laws 4 and 5.

     Revised by the code: `…/tap` stays for a value, an endorsement and a fix until (4), so
     `Tapping`, `Tap::of` and `sending::performs` stay with it; the door makes the route's other
     checks (the sending seat, a card the store holds, the signer, the actor). A drop is performed
     whatever its card reads, and answered by its session's end, which the conversation holds; one
     of a card with no session is refused in words, and one of a card whose session already ended
     is answered by the card's settled reading. The tab does not re-plan a refused tap over a
     later epoch of the inbox (the topic stores' `rebase`): a tap rests on a card, and a card of
     an earlier epoch is refused in the box's words.
  4. **Secrets and endorsements as taps** (built). The value, a Device card's endorsement and the
     card's fix are constructors of the tap, `TappedValue`, `TappedEndorsed` and `TappedFix`,
     sealed and posted by the path (3) built; the door treats each as a perform, so a card that
     sends mail is refused to the root key as before. A value is sealed in the tab to the card's
     one-time X25519 key (`suzatary_inbox::secretary::sealed_value`): a fresh exchange key per
     seal, the key agreed with the card's public half, and the value locked under it by the
     lines' own cipher (`locked_text`), bound to the card's id and padded. The box keeps the
     private half in `secretary-card-keys`, one file per card, beside the conversations and in no
     list of the vault, which `script-guards` pins. The executor opens a value with that key
     (`serve::executor::opened`), and each pass destroys the key of every card that no tap can
     perform any more, so the stored tap's value opens for no one (law 7). Goes: `…/tap`,
     `Tapping`, `Endorsing`, `sending::performs` and the route's copy of its check, `proposals.rs`'s
     `Answer`, and the page's two routes to the box (`tapProposal`, `fixProposal`); `CLIENT_MIN`
     is 20. The settings page wrote nothing of its own: its setup cards' taps are these taps.

     Revised by the code: the plan has the box draw the key and carry its public half in the
     card when it files it. A card that takes a value is filed at three places (a secret, a
     sign-in's code, the Google client's file), and the card's row is built by pure functions
     that hold no key store, so the key is drawn on the first ask of `GET …/proposals/{n}/key`,
     which answers a card that takes a value (`Proposal::takes_value`) and stands. `Tap::of`
     stays: the door mints a `Tap` with it for every route that still takes one. A value tapped
     while the box is unreachable waits for the key: only the key's fetch needs the network.
  5. **The hold goes** (built). `inbox::submit` takes an outcome and runs no effect: the effect
     runs first, with no lock held, and the lock covers the read and the append of the response
     alone. The executor is the one performer and runs one pass at a time, so law 1 holds
     without the hold (it is `app/stores/tests/executor.rs`, over taps, deaths, restarts, restores
     and now a send whose answer is lost). `MayHaveGone` and `Checked` are no longer written; a
     stored one, and a stored `TappedChecked`, are read forever (the executor answers the tap with
     nothing). `proposals.rs` is deleted: the `drawn` read joins the conversation's routes in
     `serve/secretary.rs`, and the key's read joins the keys in `serve/card_keys.rs`. `CLIENT_MIN`
     is 21, since the card lost its `check` label and the page its acknowledge.

     Revised by the code: a send whose transport loses the answer was the one writer of
     `MayHaveGone` that needed the owner's check. It is now `Performed::Unknown`: nothing is
     recorded, and `Executor::performed` marks the proposal as one to read in Sent, after the
     filing bound, before it is performed again, as for a tap held at the start (§4.2). The
     other writers say what they know: a coding session that may have started and a calendar
     event that may have been added are `NotSent` notes (a tap again names the same event, and
     starts a second session only in the window of §4.4); a session whose line was not written is
     `Acted`; a changeset that may be partly applied is `Refused` in words. The `drawn` read stays
     a route of the box, since no replica in the tab holds the todo chains whole. What the hold
     no longer excludes is a withdrawal written while the effect runs: the card then reads
     withdrawn and the effect has happened, which is the window of §4.7 for a tap that is
     performed from another device.
- **Stage 5, asks.** (Unblocked by stage 4, pull request 5: an ask is performed by the loop of `serve/executor.rs`
  with no lock to design, and answered by one outcome the same way.) Forget, retract, cancel a
  watch, build, the push token: `Asked` and `Answered` in the asks store. Erase: an `Erased` line.
  Goes: their five routes, `POST /api/act/device`, `Registering`, `Erasing`, and `intents.ts`,
  `intentsync.ts`, `asks.ts`.

  **What an ask is.** One object, named by what it says, when and by whom (the SHA-256 of its
  print without a name), so asking twice at one instant is one ask and a retry is the same
  request. The box answers it with one object resting on it: `AnsweredDone` (it did it),
  `AnsweredFound` (the effect stood already when it looked, so it did nothing) or
  `AnsweredDeclined` (it would not, in words). An ask no answer rests on waits; two different
  answers beside each other are a conflict shown whole, and nothing is performed for a conflict.
  The effect says whether it stands (a fact forgotten, a summary retracted, a watch that no
  longer waits), so the loop reads that before it performs and a run that died between the
  effect and its answer writes the answer and nothing more. No lock is held while an effect
  runs; the asks' lock covers the question "does it still wait?" and the append of the answer.

  **The cut, six pull requests, each landing alone with the laws it makes true.** The routes
  stay until the page that replaces them ships, so every pull request leaves a working page.
  1. **The door and the performer** (built). `AskEvent` takes `Asked` and `Answered` beside
     the box's refusals, which print as they always did; `Ask` is `Forget`, `Retract` and
     `CancelWatch`, and a kind added later is a constructor of its own. `AskRule` makes the asks
     a store the tab writes (`WrittenName::Asks`): it takes an ask named by its content and
     refuses an answer, a refusal and an ask under another name. The loop of `serve/executor.rs`
     performs the asks after the taps, each once, through the effect functions the routes call
     today, and answers each once. No route, body or page changes; the web's `stores.Written`
     leaves the asks out until the tab seals an ask (2). Law 1 and 2 of §8 over asks, extended
     from `app/stores/tests/executor.rs`: its script gains `Ask`, and its deaths, restarts and
     restores apply to the asks too.
  2. **The tab asks** (built). The wasm module spells an `Asked`; forget, retract and cancel a watch are
     sealed in the tab, drawn at once as "forgetting", "retracting", "cancelling", and ended by
     the answer the asks store holds. Goes: `…/memory/{id}/forget`, `…/record/{node}/retract`,
     `…/watches/{id}/cancel` and the three `http.act` calls; `CLIENT_MIN` rises. The
     refusal shown until the person acts is the asks' own (law 4).
  3. **The push token** (built). `Ask::Register { platform, token }`, sealed by the page the APK
     holds, so the APK is untouched (§6): `pushtoken.install` hands each fresh token to
     `intentsync.answered`, which seals the ask as the forget ask is sealed, and the token is
     marked reported only once the box answers `Done` or `Found`. Goes: `POST /api/act/device`,
     `Registering`, `DevicePayload`, the `Registrant` guard and `reportPushToken`; `CLIENT_MIN` is
     23. The token is a register, so an ask repeated changes nothing: the box looks first
     (`devices::holds`) and answers `Found` when the asking actor holds the token for that
     platform under the signing key. A later ask of a held token by another key is performed and
     replaces the earlier one, as the device log always folded it.

     Revised by the code (3): the plan has no field for the key that registered a token, and the
     revocation of a key drops its tokens (`forget_device`), so the performer needs that key. A
     stored ask does not name its signer, so the performer reads the signature of the ask's change
     from the asks store (`asks::signers`); an ask whose signature has not arrived waits
     (`Effect::Unread`) and is never performed unsigned. `asks::due` therefore hands its look the
     whole `Held`, since whether a registration stands depends on who asked. The token and the
     platform are parsed once, at the wasm edge (`PushToken::new`, `Platform`), so the box holds
     no check of a body. The page's seven-day report of an unchanged token is a new ask answered
     `Found`, and no longer refreshes the day the log keeps for a phone, which nothing reads. The
     bench's push-token line went with the route. `CLIENT_MIN` is 23: a page of 22 posts the
     removed route.
  4. **Build** (built). `Ask::Build { todo }`; the box files the card that serves the todo under a name
     the ask gives it, so a repeat finds the card it filed. Goes: `…/todo/{id}/build`, `Body::Build`
     and `Question::Build`; `CLIENT_MIN` is 24.

     Revised by the code (4): the card is named by the first sentence of its task, `Build <todo>,
     asked as <name>.`, since a `CodingSession` act holds nothing else a name can enter without a
     new constructor of a stored kind. `build::filed_by` reads that sentence and the performer
     writes it from one function, so `look` answers `Stands` for a card filed by an earlier run, and
     a crash between the card and the answer writes the answer and files nothing. The route's
     counted "attempt N" is gone: an ask's name tells one request from the next with no count, and
     two asks of one todo are two cards. The route took the filing lock itself to number attempts;
     the performer calls `filed::file`, which takes the inbox's hold as every filer does. The
     page waits for the answer as a forget does (`Told::Held`); a second tap is
     answered `Already` and does nothing; it goes to the build conversation on `Done` or `Found`; a refusal (`Declined`) is
     a toast in the box's words, as the route's 409 was. The route's integration test keeps its
     laws (a closed todo and another chain's are refused, two at once, a dismissed card frees a
     slot, a dropped session builds again) and asks through the asks store.
  5. **Erase** (built). An `Erased` line in the lines, sealed in the tab, and the box deletes the keys
     when it holds the line. Goes: `…/{id}/erase`, `Erasing`. The line, not an ask, because the
     erasure is a fact about a conversation's words and the device deletes its keys when it
     holds that fact (LOCALWRITES §4.3).

     Revised by the code (5): the tab names lines and the core names their keys. The page sends
     the lines it drew for the turn (`Sealing::Erase`), and the core reads each line's slot keys
     from the skeleton it holds, which is what an `Erased` line names (a reseal gives the key of
     the slot it seals again). The lines' rule takes an `Erased` line from a tab when it is the
     poster's own (`Erasure::Asked`, never the box's `Forgot`) and names some keys, each the
     first key of a slot of its conversation (`Transcript::slots`, which `transcript::erase`
     reads too). The box acts when it holds the line, whether the post adopted it or found it
     held: it stops the conversation's round, sweeps the dead keys, takes the summaries and
     the upload index that read them. The sweep reads the lines and removes what they call dead,
     so a post repeated, or made again after a crash between the line and the sweep, finds
     nothing left; the tab repeats a post until the box answers it, and the startup sweep
     covers a box that does not hear it again. The route's `{"whole": true}` goes with its body:
     no page ever sent it, and a tab may name every line. The route's `Tap` witness and the
     lines' door ask the same of a device (a trusted key signs, from a peer `web.act_as` names).
     The tab draws the turn erased as its own line folds, and the line that lands in the rows
     is the erasure the device's purge reads, as for an erasure the box wrote. `CLIENT_MIN` is
     25.
  6. **The pending reading replaces the intents** (built). The reading of §2.5 over the tab's
     replicas draws every pending write, including the seal, topic, rename and answer asks the
     in-memory set still carried after (2) to (5). Goes: `intents.ts`, `intentsync.ts`,
     `asks.ts`, the pages' `intents` module and `Local::Intents`. These three went last, not
     with the forget route, because `Seal`, `Topic`, `Rename` and `Answer` asks still lived in
     them until this reading existed.

     Revised by the code (6): the plan has one reading for every pending write. The code has the
     three stores a write lands in, each already read, and one type over them: `Pending`
     (`app/pages/src/pending.rs`) is `Quiet`, `Waiting` or `Refused`. An ask of the box is read
     from its latest asking in the asks store (`asks::latest`, the wasm `Asks.asked`, the
     page's `Local::Asks`); of the asks that say the same, the one asked last counts, so asking
     again after a refusal is the person acting and clears it, in every tab and after a reload
     (law 4). A card is read from its own row's `TapDrawn` (law 5). A line or a topic write is
     read as it always was, by `Local::Unsent` and the refusals the shell says. Only a write the
     tab has not yet kept is drawn from the page itself, as its effect in flight
     (`Cards.sealing`): no replica holds it, and it claims no outcome. The page has no set of its
     own, so the settle, the read-back and the 30 s poll of the box are gone, and so are
     `Told`, `Outcome`, `Said`, `Asked.from` and `Cards.lost`. A rename is a `Sealing::Rename`
     line like the others and its title is read from the lines, not from a copy.

     What changed in what a person sees: an ask the box has not answered is drawn "Cancelling…"
     until it does, since the replica says no more (the old "the box may still do this" line
     came from the poll's bound); a fix goes on once its card moves (`Cards.following`) and not
     when a poll sees it; a tap the tab could not keep is a toast, since nothing was written to
     draw; the push token is marked reported when the tab keeps the ask and not when the box
     answers it, so a declined registration is asked again after a week, not at the next load.
     The asks store holds the idempotence the set held: asking while the latest asking of the
     same ask waits is no new asking (`Asks.waits`, inside the asks' turn), so a double tap, or a
     page loaded again before the box answered, asks once. The pages read the asks through a
     `Heard` that says which askings the box did since the last reading, naming the asking, so a
     reading that skipped the waiting state still makes the page read the box again.
     `CLIENT_MIN` is unchanged: no route and no object's shape moved, and an older page asks
     the box the same objects.

     **Stage 5 is done.** Every write the cut named is an object the tab seals, and no page
     holds a record of what it asked.

  Revised by the code (1): the plan has `Asked < Answered` as a register of its own and a
  `Refused` incomparable with it. The asks keep no `Phase`: an answer rests on its ask, so
  ancestry already says it is later, and an `Answered` of an ask no tab wrote has nothing to rest
  on. A `Refused` is keyed by the request it refuses and never by an ask, so the two share no
  entity. The plan has the outcome as a field of `Answered`; it is three constructors, since a
  shipped constructor's fields are frozen. The store's schema is one hand-written event over the
  refusal body, not `Both<RefusalEvent, Asked>`: the Prodrome's `Union` vocabulary has no
  `Default`, which every generic store path (`receive_changes`, the wasm rows) asks of a schema.
  Where `Union` gains one, the asks become `Both` and the file shrinks. The box begins the asks
  store as it begins the topic stores, since a replica may not begin one, and the wasm `Asks`
  stays a store the tab reads until (2) makes it `written`. `refusals` is now read
  over the asks' own events, a copy of `receipt::refusals`' join that `app/store` can take back
  once it takes events rather than envelopes.

  Revised by the code (2): the asks are sealed by the path the inbox's taps take (`written.of`'s
  `own` and `handOver`), and the wasm `Asks` store is `written`, its `asked` arm gone. The
  wasm module spells the ask (`ask_event`, which also says its name) and reads where one stands
  (`Asks.standing`, through `asks::read`, the reading the executor uses). The plan has a
  refusal drawn until the person acts, in every tab and across reloads; this pull request draws
  it from the intents the page already holds, so it survives a second tab or a reload only as far
  as the in-memory intents do, and the pending reading of (6), which is built, makes it a
  function of the stores alone. The tab waits for the answer by pulling the asks store and reading `standing`,
  for as long as a fix waits (30 s); an ask the box has not answered by then is drawn as one the
  box may still do, and asking again is a new name. A door refusal of an ask is said by the shell
  as any refused write is, and the wait ends by the same bound. The asks store does not read its
  own refusals (`refused_in` of the asks into the asks would borrow one object twice), so an ask
  the box refused waits the bound. The cancel of a watch had no `Act` of the intents, so it
  gains one beside `Forget` and `Retract`. `CLIENT_MIN` is 22.
- **Stage 6, devices.** `/api/act/key` and `/api/act/pair` become one request route for the
  untrusted device, `POST /api/devices/ask`, answered idempotently by key (LOCALWRITES §4.1).

  **The cut: two pull requests, each merging whole.**

  1. **The route and the rule.** `POST /api/devices/ask` takes `{ code }` or `{ key }` and
     replaces both old routes in the same pull request (no shim, no second path). The pairing
     file's used state keeps the key it trusted and the code's hash, and answers that key
     presenting that code again as trusted (it trusts the key again on every chain, which is
     idempotent) and every other key or letters as used. The page's two acts post to the new
     route and still wait for the answer as they do today. `CLIENT_MIN` is 26, since an older
     page posts to a route that is gone. *Laws:* a code posted twice by the key it trusted is
     trusted, by another key used; the door's generated law now also asks the store's
     acceptance (`Trusting::admits`), so a key revoked on one keyed chain is refused on every
     one.
  2. **The page does not wait.** The page posts the code and draws "trusting this device" at once
     from its own act, says a wrong code's refusal ("4 tries left") when an answer comes, and
     switches to trusted from its reading of `KeyAdded` on a chain it pulls, whatever became of
     the answer. A lost answer is asked again by the same code, which pull 1 made safe.

  Revised by the code (1): §4.2 needs no work in this stage. Revocation was already read as the
  union: `Trusting::admits` refuses a key that any keyed chain revoked, at every acceptance of an
  object (`receive_changes`, which `stores::take` and `POST /api/objects` both call under the
  store's lock), and `Asking::trusted` does the same for a request. Only chains keep keys: a
  store takes unsigned objects as its request's proven actor, and that request met the same
  union. What was missing was the law, so the generated door law asks both. The plan has the
  used state keep only the key; it keeps the code's hash too, so the same key typing other
  letters is answered as used and spends no try. The used state's stored shape gains three
  fields, and a pairing file written before this release does not read: the next `suzatary
  device pair` fails on it until the file (`pairing/<instance>.json` under the box's state
  directory) is removed. It holds only a dead code.

  Revised by the code (2): the page keeps the ask as a state of its own, `Pairing::Asked`, since
  an answer that the box took must not end it: only the chain's reading of this key ends it. The
  state holds the ask (`Trust::Code` or `Trust::Key`) and whether an answer is awaited or lost.
  The plan has "a lost answer is asked again" as the page's act. A lost answer (status 0) offers
  "Ask again" with the same code or key and does not post by itself, since an unbounded retry
  loop on an offline phone costs more than a tap. The reading that ends the ask is the one the
  page already has, `Signing::Keyed { standing }` (the core's `standing` over `KeyAdded`, read
  again when the replica moves), so no second copy of "this device is trusted" exists. The old
  toast "This device is trusted." is gone: it spoke from the answer. An answer of `Done` to a
  code asks the exchange to pull at once, so the chain says the key sooner. The card ask draws
  "Waiting for a trusted device to tap the card in the Inbox." from its act and ends on the same
  reading. A card the owner dismisses is not read by the page: the ask stands until the person
  leaves Settings, and `Ask to trust this device` is offered again on the next visit.

  **Stage 6 is done.** An untrusted device posts its one request, draws what it asked from its
  own act, and learns it is trusted from the chain it pulls.

- **Stage 7, authoring and uploads.** The stage deletes `POST /api/{chain}/author` and
  `POST /api/secretary/attachments` (LOCALWRITES §5.7 and §7 item 7). Four pull requests, each
  merging whole and each deleting the route or variant it replaces.

  The code says four things the first plan did not. (a) The tab's exchange (`replicasync.ts`,
  `linesync.ts`) is another change's ground while this stage is written, so the put cannot yet ride
  the exchange: the page still waits for a put's answer, as it waits for an upload today, and the
  exchange puts the bytes first only in pull 4. (b) `Authoring` has five variants, and the route
  stays until the last one moves, so each pull shrinks the enum. (c) A put is no JSON body, so the
  write guard's CSRF check, which asks for `application/json`, also takes
  `application/octet-stream` (a cross-site page can send neither without a preflight this server
  never answers), and the request's signature is over the body's bytes, which the page's signer
  (`web/src/wire/box.ts`) reads as text today. (d) A line naming an upload the box does not hold yet
  is refused with `RefusalKind::Later`, not `Trust`: the store's `Ruling::Later` is "taken once what
  it waits for arrives", and `Trust` is for a signature the box cannot yet prove.

  The pulls are in this order because a new kind of effect (a binary put) needs a new case in the
  page host's effect switch, which another change is editing, while confirm, undo and redo ride the
  acts the tab already keeps (`Act`, in `web/src/stores/acts.ts`).

  1. **Confirm, undo and redo in the worker.** The worker reads the todo's stream from its replica
     and calls `authoring::confirm_todo`, `undo` and `redo`, the functions the box called, from the
     one wasm module (`Todos.confirm`, `undo`, `redo`). The page keeps the act as `Act::Revise` and
     the worker seals what it spelled. The three variants of `Authoring` and `ConfirmTodo` go, and
     with them the route's confirm test (the two refusals are `authoring.rs`'s own tests). The
     route stays for add and update. *Law:* the one function. A tab and the box cannot print
     different events from one stream, since the box no longer has a copy.
  2. **Uploads by hash.** `PUT /api/uploads/<sha256>` stores the bytes once and refuses bytes
     whose hash differs (400); `?private=<name>` keeps them in the owner's Drive instead, and the
     withheld answer is the old `Uploaded::Sensitive`. The page names the hash from the bytes and
     the host puts them. The lines' rule refuses a line naming an unheld upload with
     `RefusalKind::Later`. `POST /api/secretary/attachments` and `Uploading` go, and `CLIENT_MIN`
     is raised. *Laws:* a put stores bytes once and refuses a wrong hash; a line naming an unheld
     upload is asked again later, never held back for good.

     The code said four more things. (a) The route table gains a method, `Route::put`, beside
     `get` and `post`, so a put goes through the same door, claim and record as every write, and a
     put sent twice by one request is answered from its record. The body is the bytes under the
     largest PDF's cap, and the hash and the `private` name are the route's params. (b) The
     operator's `suzatary call` takes the new method in its exhaustive matches (and `io-access`'s
     `Method` gains `Put`), but gains no verb: nothing asks the box to take a file from a shell.
     (c) `GET /api/secretary/attachments/<id>` stays, since it reads a file by its name and the
     thumbnail draws from it. (d) The answer to a put stays `Uploaded::Kept`, which carries the
     file as a person's turn holds it: the tab seals that into its turn, so the page still waits
     for the answer until pull 4 lets the device build the file itself from its bytes. A pick whose
     base64 does not read is refused on the page with a notice and puts nothing.
  3. **Add and update in the worker.** `build_todo` and `update_todo`, with the term from a price,
     run in the worker; the markup's closed-world check moves to the chain's admission rule, and the
     row draws the source until the box renders it (as an unconfirmed todo's source is drawn).
     `POST /api/{chain}/author`, `Authoring`, `AuthoredPayload` and `Question::Author` go.
     `CLIENT_MIN` is raised. *Law:* a todo authored in the tab and by the box from the same fields
     prints the same event. The page learns a new todo's id from the answer today; it will spell
     the id itself from the ids the replica holds.

     The code said six more things. (a) One function, `authored::add` and `update` in `suzatary-api`,
     spells a write from the replica's nodes, and the route's body moved into it unchanged; the
     worker calls it through `Todos.add` and `Todos.update`, which take the page's `Setting` (the
     chain, the deployment's categories, the owner's zone) because the worker holds none of them.
     (b) The tab holds no compiler, so it passes a record's markup through typst's parser alone and
     the box's admission rule (`sync::receive`, which now takes the typeset) compiles it in the
     closed world before it takes the record, whoever posted it; the refusal keeps the words the
     route used (`body is typst markup, and this is not markup this box renders: …`). A person sees
     only a parse error at once, and a compile error once the box has refused the object. The
     module grew by 98 KB of brotli, which is the parser and the zone database. (c) The core's
     output is named for what it is, `Spelled`, where the route's answer was `AuthoredPayload`: the
     todo, its event and the revision of a subtodo's parent. (d) The page learns a new todo's id
     from the act's answer (`Added`), which the core spelled from every id the replica holds,
     cancelled ones too; a chosen `id` still conflicts if the chain ever mentioned it. (e) With no
     printed step left, a page's act is one ask answered once: `Phase`, `Seal` and `Came` and the
     printed step of the list page's sheet go. (f) `suzatary todo add` and `update` never used the
     route and keep their own copy of this function's body: they differ in what they accept (an id
     the caller names, a blank rationale refused, a category left blank for a kind that sets its
     own), so moving them onto it is a change of the verbs, and the next stage.
  4. **The exchange puts first.** The device keeps an upload's bytes and draws the thumbnail at
     once; the exchange puts the bytes before it hands over the line that names them. The page no
     longer waits for a put's answer.

     The code said five things the plan did not. (a) The hand-over is `web/src/stores/written.ts`,
     one engine for every store, not `replicasync.ts` or `linesync.ts`, so the put is a hook of a
     store's entry (`Entry.ready`) that only the lines' entry sets. (b) The core says which files a
     line names: only it can open the line's locked words, so `unsent()` gives each line's `uploads`
     beside its keys. (c) The content store sweeps every row no store keeps (`content.keepOnly`), so
     bytes there would be swept as foreign; the bytes live in a store of their own,
     `uploads`, keyed by hash, one row for each file the box does not hold yet. A row is deleted
     when the box answers `Kept`, so no row stands for a file the box has. (d) The device learns
     `Uploaded::Sensitive` from the put's answer, and the put no longer waits for the line: the
     host puts a pick as soon as the device keeps it, so the person is offered the private keep
     while still choosing, and the exchange puts any row still owed before it posts a line naming
     it. The row's standing (`Owed` or `Withheld`) is read by the composer as a source,
     `Local::Uploads`; the keep-private button is the one write that still answers, since only the
     box knows the private copy's path, which the turn's attachment must name. A line that reaches
     the exchange naming a withheld file is refused for good in the words of the withholding, and
     the composer takes its words and files back. (e) A thumbnail from the device's own bytes needs
     `img-src blob:` in the page's policy; no other source of images is opened.

- **Stage 8, the RPC write routes deleted.** What answers a POST is the objects routes (each
  chain, each tab-written store), the untrusted device's route and the client-errors beacon;
  the upload is a PUT; the reveal is a signed GET. Two pull requests, each merging whole and
  each deleting the route it replaces. Stage 8 is done when the second lands.

  What still stands, by grep on master: `POST /api/secretary/replace/{handle}` and `POST
  /api/held/reveal` in `table.rs`; `http.act` once (the reveal); `Guard::Tap` and `Body for
  Revealing`, which only the reveal uses; `GET /api/act/{*verb}`, a 405 for verbs removed
  stages ago; and `writes.rs`' test of it. `intents.ts`, `intentsync.ts` and `asks.ts` went in
  stage 5.

  1. **Replace is an ask.** The route files the box's Secret card for a stored secret. The card
     is a proposal of the box, which no tab may write, so the object that replaces the request
     is an ask on a store the box alone holds, as a build is: `Ask::Replace { handle }`
     in the asks store, performed by the executor. A request is not kept: the ask is the
     object, its name tells one tap from the next, and the box answers it. The card is the
     ask's effect: an open card for the secret stands for the ask, so the executor answers it
     `Found` and files nothing, as a build does, and `Fold::held` already files one card per
     need. The ask's own instant cannot be the card's `since`: it is the device's claim, and a
     wrong clock would find an old answered card or miss the new one. A run that dies between
     the card and its answer, with the owner tapping the card before the next run, files a
     second card; the owner can dismiss it, as the old route could be tapped twice. The
     settings page's `Act::Replace` becomes an act the tab seals (as `Build`), the page no longer
     reads the overview again at the answer (the card comes by the inbox's replica), and the
     route, its handler and `Question::Replace` go. `CLIENT_MIN` is raised. The three door tests
     that used the route as a signed write name the reveal instead. *Law:* the ask rule's
     cases take a `Replace`, as they take every kind.
  2. **Reveal is a signed GET.** `GET /api/held/reveal?handle=…&conversation=…`, answered under
     a signature by a trusted device, as the box's `Trusted` proof already asks of a PUT. The
     reveal is a read that must not be kept, so it is the one GET that is claimed and recorded
     as a signed request is: a replay of it is answered `NotKept`, as today. The target the
     record keeps loses its query, since a handle names a mail or a file. That rule is the
     request's params', not its body's, so `Body::recorded` moves to `Params` and the upload's
     hash segment is dropped there. `Guard::Tap`, `Body for Revealing` and `Method::Post` for
     it go, the page reads with `http.get` (kept `Never`), `http.act` goes, and
     `web-static.sh` fails on a page that awaits one. `GET /api/act/{*verb}` and its test go,
     with `Refusal::method_not_allowed` if nothing else asks for it. `writes.rs` lists the POST
     routes and nothing else answers one; `surface.golden` follows. `CLIENT_MIN` is raised.
     *Laws:* the reveal's refusals (unsigned, a key the history does not trust, a replay, a
     conversation that never read the file, a handle of another place) are cases of the
     existing reveal test, not a test beside it.

  The plan said the `requests/` record keeps only pairing and reveal. The code keeps the
  record of every signed request, and the upload is one: a put's signature is its authority
  (a stranger's put would fill the disk), and a put sent twice is answered from its record.
  Dropping the record would be a second door for a signed write, so it stays, and the record
  keeps pairing, reveal and uploads.

## 8. The laws to generate

Each over generated sequences of taps and outcomes, run at 20,000 cases once before the stage is
called ready:

1. **At most once per effect, outside the named windows.** Over any interleaving of two devices of
   two tabs each tapping and dismissing, posts lost and repeated, the executor dying at any point
   and starting again, and a restore to an earlier store: with a sink whose input shows each
   effect within `F`, each output is performed at most once per tap, and a tap that an outcome
   answers is never performed again.
2. **Every held tap gets one outcome.** Once the executor holds a tap and runs long enough, exactly
   one outcome answers it, whatever the interleaving; the fold reads that outcome.
3. **A retry is the same request.** Posting a tap k times leaves one object and k receipts that
   all read it taken.
4. **A refusal is shown until the person acts**, in every tab of the device and across reloads,
   as the lines' own refusals are (`releasable`).
5. **The card is a fold that never claims an outcome it does not hold.** For every replica, the
   state drawn for a card is a function of its taps and outcomes alone; as the replica grows it
   only moves forward, except to a refusal; and it reads done only where an outcome says so.
6. **Only the owner's device sends.** A tap on a sending card is taken only under a device key the
   history trusts for an actor of `web.act_as`; the root key and an untrusted key are refused at
   the store's door.
7. **A sealed secret dies with its card key.** Once the executor deletes the card's private key,
   the tap's value opens for no one.
