# Categories go: the groups are a todo's one classification

Roadmap task `categoriesgone`. Today a todo has two classifications:

- its **category**: one name from the instance file's `[categories]` table, stored in the
  todo's record (`Authored.category`), or implied by the second todo kind
  (`decoration::CATEGORY_KINDS`, a kind named `<category>Todo`);
- its **groups**: the todos whose term is a `Mean` that names it (`todo update <group> --members
  +id`), stored in the Prodrome with history, several for each todo, and composed into one
  objective tree for each store.

Decided by the owner, and not open here: the groups become the one classification, and the
category goes. A context such as "work for one employer" is a group like any other, because a
todo may belong to several. This document is the plan only. It changes no code.

## Design

**What a section means.** The grouped view of a store's list is the store's plan tree, drawn
from the top. Precisely:

- The **root** is the one group that no group names, as the Prodrome finds it
  (`groups::Root::One`).
- A **section** is a member of the root, in the order of the root's edges
  (`Group::edges`). Its heading is that member's own line: its title, its rule, and its
  worth, which is its own function (`Ref(member)`), priced by the core. Below the heading
  stand the todos under that member, nested by ancestry as today.
- A todo that no route from the root reaches is in one last section, **not attached**. Its
  worth is the `Conj` of its rows at −4, as a category heading's worth is today.
- **A todo under two top groups shows once in each section.** The tree already places a todo
  once for each route to it (`tree::Paths`, the product of routes), so this adds no rule. The
  reason: a todo that serves two groups is counted in both prices (the objectives plan, "A todo
  can serve two objectives; it is counted in both"). If it showed only under the first, the
  reader of the second section would not see a todo that moves that section's price, and
  "first" would depend on the order of edges, which is data the owner changes.
- **A store with no root.** With `Root::Several`, each root is a section, in id order (the
  order `Root::Several` gives). With `Root::Missing` (no group at all), every todo is in
  "not attached". Both cases are total, and neither needs a new rule: they are what the
  Prodrome's `Root` already says.
- **A group whose register holds a conflict** has no single term, so it is no group for the
  sections until the next write settles it. Its members fall under their other routes or under
  "not attached". The conflict still shows on the todo, whole, as today.
- **Colours.** No category has a colour today: `.tcat` is muted ink, and every section heading
  uses the same `.grouphead` and `.grouplabel` classes. So no colour moves and none is added. A
  section heading takes the classes a group heading has now.

**The types.** In `suzatary_base::tree`:

- `Segment::Category(String)` becomes `Segment::Unattached`.
- `By::Category` becomes `By::Attachment`. For a route that starts at a member of the root, it
  adds nothing, because `By::Ancestry` already puts that member first. For any other route, it
  adds `Unattached` first. The root itself is not in `Members`: it is the store's plan, not a
  row.
- `Member.category` goes. `Member` keeps the title, the band and the parents.
- The order of the sections is the root's edge order, and that is not the order of `Segment`.
  The grower returns the top level in that order, and the page keeps the order of the top level
  under `Grouping::Groups`. Below the top level, siblings keep the urgency order.

`Classifier` stays the free monoid on `By`, and `Path` keeps its law `s·s = s`. That law is
what lets the section heading and the first segment of the route be one node.

**The one general piece.** A section needs the root and the root's edges, read from terms. Two
growers need them: the box's `/api/<chain>/tree` (`view::tree`, which has the fold's entries)
and the tab's `wasm::grow` (which has each member's candidate specs as JSON, and under the
`Rows` basis no fold at all). The Prodrome's `groups::Plan::read` builds the groups, the map of
groups above each todo, and the root before it evaluates anything, but it takes entries and an
`Env`, and `root_of` is private. So stage 1 moves that half of `Plan` into the Prodrome as a
public value, `groups::Groups` (the groups by id, `above`, `root()`, `group()`, `groups_of()`),
built from `(TodoId, term in force)` pairs. `Plan` holds one. Both growers then call one
function. The piece is generic over the todo schema and names no Suzatary concept, so it
belongs in the Prodrome (`reading/src/groups.rs`), beside `Plan`.

**What is deleted** (stage 5 deletes the last of it): the `[categories]` table and its parser,
`init --category` and `onboarding::CATEGORIES`, `Deployment.categories` and `category_order`,
`MePayload.categories`, the tab's `categories` setting, `Door.categories` and
`category_named`, `takes_category`, `kind_category`, `CATEGORY_KINDS`, the second kind in
`KINDS`, `Grouping::Category`, `GroupBy::Category`, `TreeBy::Category`, the category facet
and chips, `Kept::Category`, and `listed::Package` with `Units`.

## What the pinned Prodrome has

The pin is `b84014d`. At that revision `reading/src/groups.rs` has `Plan`, `Root`, `Shape`,
`Plan::root`, `Plan::group` and `Plan::shape`. It has no `groups_of`. The Prodrome's commit
`e239beb` ("Give list_order_by a tie key and Plan the groups above a todo", merged as
`57efbbd`) adds `Plan::groups_of` (the groups whose own term names a todo, in id order) and a
tie key for `view::list_order_by`. The tie key is not needed here: the sections keep the root's
order and the rows keep the urgency order the trees use now.

`groups::Plan` reads `Mean` groups only (`Group::of_term`). Suzatary's
`suzatary_record::group::Group` also reads the older `Conj` form, and
`suzatary_plan::objectives` finds its root with its own `root_of` over that reading. The
sections use the Prodrome's reading, so a group stored as a `Conj` must be written again as a
`Mean` before stage 3 (see "The data step"). `todo update <group> --mean <p>` does that, because
`members::recompose` writes every group as the Prodrome's `Group` writes it.
`app/plan/tests/objectives.rs` ("The Prodrome's `groups::Plan` prices a store of `Mean` groups
as `objectives::prices` does") shows that the price does not move.

## Every reader and writer of the category, and what replaces it

| Where | What it does with the category | After |
|---|---|---|
| `app/base/src/tree.rs` (`Segment::Category`, `By::Category`, `Member.category`) | Groups the list by the category of a route's top todo. | `By::Attachment` and `Segment::Unattached` (above). Stage 3. |
| `app/todo/src/view.rs` (`members`, `tree`, `tree_node`) | Reads the category, or the kind's, into `Member`; prints `GroupBy::Category` nodes. | Reads no category. Prints the root's members as todo nodes and `GroupBy::Unattached`. Stage 3. |
| `app/api/src/routes.rs` (`tree`), `query.rs` (`TreeBy`), `wire.rs` (`TreeBy::Category`) | `/api/<chain>/tree?by=category`, the default. | `by=groups`, the default. The e2e compares the page with this route. Stage 3. |
| `app/wasm/src/grow.rs` (`Placed.category`, `"category"`, `Spot::Category`) | The tab's tree, by category. | `"groups"`, `Spot::Unattached`, the root read by `groups::Groups`. Stage 3. |
| `app/pages/src/todos.rs` | `Grouping::Category` (the default), `Place::Category`, the label "uncategorised", the category facet and chips, `Narrow::Category`, the add sheet's required category, `Kept::Category`, the category that "add under" copies from the parent. | `Grouping::Groups` (the default), `Place::Unattached` labelled "not attached", the chips pick a section and the list draws that section alone, and the sheet's chips pick a group, which sets the sheet's `parent` (it exists: "add under" sets it). No group is a valid answer, so the sheet no longer refuses a todo for want of one. `Kept::Group` remembers the last group. Stage 3. |
| `app/pages/src/todo.rs` (`Edit.category`, the chips "Pick a category") and `todoparts.rs` (the `cat` chip) | Shows the category under the title, and edits it. | The chips show the todo's groups (`groups_of`), and the edit sheet attaches and detaches the todo, with one new tab act over `members::recompose` (below). Stage 3. |
| `app/pages/src/typstlist.rs`, `app/todo/src/shown.rs` (`OpenRow.category`), `app/todo/src/rendering/todos.typ` | The static open list prints `id · category · kind by author`. | It prints the todo's groups in the place of the category. Stage 3. |
| `app/todo/src/wire/todo.rs` (`Authored.category`, `TreeNode::Todo.category`, `GroupBy::Category`) | What a page receives. | The fields go and `GroupBy::Unattached` replaces `Category`. The generated TypeScript moves with `scripts/wire.sh`. Stage 3. |
| `app/plan/src/listed.rs` (`Package`, `Units`) and `app/cli/src/commands/todos.rs` (`Packages`) | `todos open` prints the category as a "package" column; for the store that holds the release plan, it checks the name against `context.toml`'s units. | The column goes. Every row prints its groups, which `Urgency::Priced` and `Urgency::Missed` print already for priced rows. See "The roadmap's package" below. Stage 3. |
| The briefing | It reads `todos open --chain life`, so it reads the package column. | It reads the groups, from the same change. Stage 3. |
| `app/cli/src/commands/todo.rs` (`add --category`, `--kind`) | The operator's writer. | `--category` goes in stage 3; `--parent` attaches. `scripts/deployed-shape.sh` drops its `--category project`. `--kind` loses the second kind in stage 5, with `KINDS`. |
| `app/secretary/src/agent/surface.rs`, `secretary/surface.rs`, `verbs/propose_changes.rs`, `agent/reads.rs`, the snapshots `app/secretary/tests/mcp-surface.json` and `secretary-surface.json`, `calls.txt` | `todo_add` and `propose_changes` take `category`; `kind` offers the second kind; `context` lists the category vocabulary; `list_open_todos` prints each todo's category; "without `category` it takes the parent's". | `category` goes from every schema and `kind` from `todo_add`. `context` lists the store's groups (id and title, root first, then in the root's order) in the place of the vocabulary, inside the same `CATEGORIES_BUDGET`, renamed. `list_open_todos` prints `groups`. A model attaches a new todo with `parent`, which exists. Stage 4. |
| `app/inbox/src/secretary/changes.rs`, `request.rs`, `act_vocabulary.rs` (`Add`, `AddFrom` and `Update` hold `category`) | A card's acts carry the category to the tap. | The stored acts keep the field, because old cards hold it (the vocabulary is pinned, `acts.golden`). New cards write `""`, and performing a card does not read it. `Update`'s category was the secretary's way to move a todo, so one act is added, `Members(group, add, remove)`, performed by `members::recompose`, the function that `todo update --members`, the tab's act and `release items` call. Stage 4. |
| `scripts/hourly-triage.sh`, `OPERATOR.md`, `SECRETARY.md` | The prompts say "`category` drives which section it lands in". | They say that `parent` attaches a todo to a group, and that a todo with no group is "not attached". Stage 4. |
| `app/secretary/src/secretary/token_expiry.rs` ("the least important category"), `mail_health.rs`, `secretary/gate.rs`, `verbs/triage_cards.rs`, `app/server/src/secretary/routes.rs` | The box's own todos pick a category; the gate is handed the vocabulary. | The box's own todos name no category. The vocabulary argument goes. Stage 5. |
| `app/todo/src/authoring.rs` (`Door.categories`, `category`, `category_named`, the parent's category copied to a subtodo, `NewDecision.category`), `app/api/src/authored.rs`, `app/wasm/src/spelled.rs` (`Setting.categories`), `web/src/app/app.ts`, `web/src/stores/sync.ts`, `web/src/stores/core.ts` | The builder checks a category against the vocabulary. | Every writer writes `""`, so the check goes. `build_decision` has no caller outside its own tests: its category goes here, and the function itself is left to its own task. Stage 5. |
| `app/record/src/decoration/mod.rs` (`KINDS`, `CATEGORY_KINDS`, `takes_category`, `kind_category`), `block.rs` (`category:`), `record.rs` (`NoteSite::Category`) | The kind that implies a category; the block prints `category: category.<name>`. | Below. Stage 5. |
| `app/cli/src/instance.rs`, `instance/file.rs`, `instance/connections.rs`, `commands/init.rs`, `init/onboarding.rs`, `instance.sample.toml`, `app/connect/src/deployment.rs`, `app/api/src/wire.rs` (`MePayload.categories`), `app/pages/src/runtime.rs` (`Context.categories`), `AGENT.md` | The vocabulary: its table, parser, `init`, and the page's copy of it. | All go. Stage 5. |
| `app/connect/src/cast.rs` (`Todo.category`), `app/testkit/src/world/deployment.rs`, the fixture in `app/cli/tests/support/fixture.rs` | The made-up world's categories. | The cast gains a root and two groups, so every scene that drew categories draws sections. Stage 3 (the field itself goes in stage 5). |
| `app/held/src/categories.rs`, Android's `Intent.CATEGORY_*` | Unicode general categories and Android intent categories. | Not this category. Nothing. |

**Android.** The APK sends no category and reads none (a search of `android/` finds only
`Intent.CATEGORY_OPENABLE` and the manifest's intent categories). `/api/act/*` does not change.
`/api/me` loses `categories` in stage 5, which the APK does not read.

### The stored field

- **Old events keep it.** A todo record (`Authored`) stores `category` as a keyword field of a
  shipped kind, so its stored form cannot drop it, and the store is not rewritten. The inbox's
  `Add`, `AddFrom` and `Update` acts hold the field too, for the same reason.
- **No reader uses it** after stage 5: no fold, no wire type, no page, no prompt.
- **New events do not write it.** From stage 3 the page writes `""`; from stage 4 the agents
  write `""`; in stage 5 the `mk_*` constructors stop taking a category and write `""` for every
  new record, so the type, not discipline, keeps it empty. On a shipped kind `""` means absent.
- **The parse stays for old events only.** The codec reads the field, as it must to read and
  reprint an old object byte for byte. `Authored.category` keeps its stored name and no code
  outside the codec names it.
- **The block stops printing it.** `raise_block` prints `category:` only from the field, so a
  new record prints none. An update of an old todo writes `""`, so its next block prints none
  either. The typst round trip checks a write against what was built, and a new write holds no
  category, so nothing the tripwire reads changes.

### The second kind

That kind means one thing: "this todo files under the category in my name". Once no reader uses
a category, it means the same as `todo`. So stage 5 removes it from `KINDS` (no new block may
call it) and deletes `CATEGORY_KINDS`, `takes_category` and `kind_category`. Its old records
still read and draw, as `KINDS` already allows for any stored block of another name
(`wire::todo::Block::Todo { name }`). The data step attaches its open todos to the group for its
context, so the classification it carried is not lost.

### The roadmap's package

The roadmap's tasks use the category for another axis: the code unit a task lives in
(`listed::Package`), checked against `context.toml`'s units. A unit cannot become a group. In a
store with a root, every group is under the root, so a group for each unit would enter the plan
tree and change every price. A unit group outside the root would make a second root, and with
`Root::Several` the store has no prices. The objectives plan said this already: "one field
cannot hold both axes".

This plan removes the package column and the unit check with the category, and names that
capability as removed. Nothing but this column reads it. A task's unit is named in its body, as
the PR that closes it already names its files. If the reviewer wants the check kept, the place
for it is a roadmap convention on the id (for example a unit prefix), which the check can read
without a stored field. That is a separate task, not part of this change.

## The stages

Each stage merges alone and leaves the app working. A stage that removes a reader removes it in
the same pull request that adds its replacement. Each pull request is a series of commits, one
logical change per commit.

**Stage 1 (Prodrome, public).** Add `groups::Groups` (above) and let `Plan::read` build one.
Files: `reading/src/groups.rs`, `core/tests/all/plan_groups.rs`, `CHANGELOG.md`. Proof: the
existing `plan_groups` laws, and one more law: `Groups::of` over the terms in force of a fold
gives the same `root()`, `group()` and `groups_of()` as `Plan::read` of that fold.

**Stage 2 (this repository).** Move the Prodrome pin to stage 1's revision: every `rev` in
`app/Cargo.toml`, `app/Cargo.lock` and `flake.nix`'s `inputs.prodrome.url`. The move also
takes `57efbbd` (`groups_of`) and `932100d` (a derived stored form of an event body). Proof:
`suzatary verify --pins` on every pinned chain, the conformance vectors unchanged, and the
gate's tree half. No reader changes. The owner sees nothing change.

**The data step**, after stage 2 and before stage 3 (below).

**Stage 3 (every reader the owner sees, and the owner's writers).** Commits, in order:

1. `tree`: `Segment::Unattached`, `By::Attachment`, no `Member.category`. Proof: the proptests
   in `app/base/src/tree.rs` (the monoid laws; the segment strategy draws `Unattached` in the
   place of `Category`), and `app/todo/tests/tree.rs`, whose household gains a root and two
   groups: `a_subtodo_sits_under_its_parent_and_a_group_holds_the_root`,
   `grouping_twice_by_a_key_is_grouping_once` and `children_ascend_in_value_at_every_level`
   (below the top level) carry over, and one test pins that a todo under two top groups shows
   in both sections and a todo under none shows in "not attached".
2. `view::tree` and `/api/<chain>/tree` with `TreeBy::Groups`. Proof: `app/server/tests/web_vectors.rs`
   with `app/api/tests/web/*.json` moved to the new wire.
3. The tab's grower (`wasm::grow`, `"groups"`). Proof: `web/e2e/list.test.ts`, which compares
   the page's tree with `/api/<chain>/tree` for each `by`, at the page's instant.
4. The tab's membership act: the edit sheet's group chips call `members::recompose` through the
   tab's worker and seal one change on the group's register, as `todo update --members` does.
   The box's `POST /api/objects` rule already takes any change whose actor is the poster's. If
   the act's body is new to the box, `signatures::CLIENT_MIN` moves. Proof: a scene in
   `web/e2e/writes.test.ts` that attaches a todo to a group and finds it in that section after
   a reload.
5. The list page: `Grouping::Groups`, "not attached", the section chips, the sheet's group chips
   setting `parent`, `Kept::Group`. A phone that kept `"category"` as its grouping reads it as
   no stored value and takes the default, `Groups`. Proof: the laws in
   `app/pages/tests/laws/todos.rs` with `Place::Unattached` and todo nodes in the place of
   `Category` nodes, `app/pages/tests/rehearsal/todos.json`, and the e2e helper `pickCategory`
   in `web/e2e/harness.ts` replaced by one that picks a group.
6. The todo page's chips and edit sheet, `todoparts.rs`, and the static open list
   (`todos.typ`, `OpenRow`). Proof: `app/pages/tests/laws/todo.rs`, `web/e2e/typstview.test.ts`.
7. `todos open`: the package column and `Packages`/`Units` go; every row prints its groups.
   `todo add --category` goes. Proof: the pins `app/cli/tests/pins/{site,review,streamed,window}.pin`,
   `app/cli/tests/todos.rs`, `app/cli/tests/review.rs`.
8. The wire's TypeScript (`scripts/wire.sh`), and the screenshots (`web/e2e/shots.test.ts`).

**Stage 4 (the agents).** The MCP and secretary schemas, `context`, `list_open_todos`, the
inbox's `Members` act, the prompts. Proof: the snapshots `mcp-surface.json` and
`secretary-surface.json` (a schema change fails them until they are moved on purpose),
`app/secretary/tests/calls.rs` with `calls.txt`, `app/inbox/tests/act_literal.rs` with
`acts.golden` (the new act; the old acts still read), `app/secretary/tests/triage_cards.rs`,
and a test that a stored `Add` with a category performs as one with `""`.

**Stage 5 (the vocabulary goes).** Nothing writes a category now, so the rest is deletion: the
instance table and its parser, `init`, `onboarding`, `Deployment.categories`, `MePayload.categories`,
the tab's setting, the builder's check, the second kind, the block's `category:`, the
constructors' argument, the box's own todos' choice, the docs (`OPERATOR.md`, `SECRETARY.md`,
`AGENT.md`, `instance.sample.toml`). Proof: `app/cli/tests/instance.rs` with
`instance.golden`, `app/record/src/decoration/tests.rs` (the block's round trip, with no
`NoteSite::Category`), `app/todo/src/authoring.rs`'s tests, `app/wasm/src/spelled.rs`'s
proptest, and `suzatary verify --pins` (the old records still read and reprint).

`File` denies unknown fields and requires `categories`, so the deployment's `instance.toml`
loses its `[categories]` table in the data repository at the deploy of stage 5, not before and
not after. The server reads the file at startup, so it is not affected until the deploy
restarts it. A timer run that starts between the data commit and the deploy fails once and
names the table; the operator makes the two in one sitting. The decisions `instancefile` and
`twochains` name "the categories" as a part of the deployment; stage 5's pull request proposes
the restated words with a `Lesson:` line.

## What the owner sees on the phone

- **Stages 1 and 2.** Nothing.
- **The data step.** Nothing on the phone. If the store has a root, the groups the step attaches
  to it change prices (see below), and the owner reads them first on the scratch copy.
- **Stage 3.** The list's default grouping is "Groups" in the place of "Category". Each section
  is a top group, in the order of the root, its heading the group's own line with its rule and
  its price. A todo in two top groups is in both. The todos that no group holds are in the last
  section, "not attached". The chips over the list pick a section. The add sheet picks a group,
  or none, in the place of a required category. A todo's page shows its groups under the title,
  and its edit sheet attaches and detaches it. "Urgency" and "Flat" are as before.
- **Stage 4.** New cards from the secretary and the triage agent name a parent group in the
  place of a category, and a card can move a todo between groups. A todo the agent files with no
  group lands in "not attached".
- **Stage 5.** Nothing visible. The edit sheet loses nothing more, because stage 3 already
  removed the category from it.

Between stage 3 and stage 4, the agents still write a category that no page shows, and their
new todos land in "not attached" unless they name a `parent`. Stage 4 should land soon after
stage 3.

## The data step

Stage 3 shows the groups and no category, so every store whose categories carry a meaning
needs its groups first: in the owner's list, the two kinds of paid work and the university.
The catch-all needs no group. Its todos are "not attached", which is what they are.

The operator does it on a scratch copy of the data tree first, then on the store. It must run
after stage 2 and before stage 3, while `todos open --json` still prints each row's category
(the stored one, or the one the second kind implies).

1. List each open todo with its category: `todos open --chain life --json`.
2. For each category with a meaning, add a group: `todo add <group> --body … --rationale …`.
3. Attach its todos: `todo update <group> --members +a,+b,…`, then make it a group:
   `todo update <group> --mean -4` (every group takes the mean of its members at −4).
4. If the store has a root, attach each new group to it: `todo update <root> --members
   +<group>`, with `--offset <d>` where a context should count less. **Every new group must be
   under the root.** A group that no group names is a second root, and a store with two roots
   has no prices.
5. Write any group still stored as a `Conj` again as a `Mean`: `todo update <group> --mean <p>`.
   This includes a root whose weights are repeated references.
6. Read `todos open --chain life` and `todos open --chain life --grouped` on the scratch copy,
   before and after. Attaching a group to the root changes the price of every todo under it,
   so the owner reads the new order before the step runs on the store.

The CLI already gives every verb the step needs: `todo add`, `todo update --members` with
`--offset`, and `todo update --mean`. The step adds no verb. Each other store the page shows
(the upkeep chain, the roadmap) is read the same way. Its categories may need no group, and step
5 applies to it all the same.

## Relation to `grouprowsflat`

A running session (`grouprowsflat`) makes the flat list hold todos only and shows a group as a
heading in the grouped view. When this plan was written it had no open pull request to read.
This plan decides only the top level of the grouped view: which sections exist, their order, and
"not attached". Inside a section, a nested group is drawn as `grouprowsflat` draws it. The flat
view changes here only by losing the category chips. If `grouprowsflat` lands first, stage 3
builds on its heading. If stage 3 lands first, `grouprowsflat` takes a section's heading as the
top of its grouped view.

## Next stages this plan names but does not do

- Once every store's groups are `Mean`s, `suzatary_plan::objectives` finds its root with its
  own `root_of` over `suzatary_record::group::Group`, which also reads the `Conj` form. That is
  then a second copy of `groups::Groups`. `objectives` can read `Groups`, and the `Conj` reading
  in `record::group` can go.
- `authoring::build_decision` has no caller outside its own tests.
