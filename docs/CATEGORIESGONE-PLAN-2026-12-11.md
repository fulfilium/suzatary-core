# Categories go: the groups are a todo's one classification

**The list has no groupings since this plan** ([`design/todosfirst.md`](design/todosfirst.md)):
`app/base/src/tree.rs`, `view::tree` and `/api/<chain>/tree`, named below, are gone.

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

**Why stage 1 came first.** Since the objective tree went live on the owner's store, every todo
is a member of a group and every group is a member of the root. The page lists the top-level
todos by category and nests members under their parents, so it has one top-level row, the
root. The root has no category, so the live page shows one section, "uncategorised", that holds
the whole list. Stage 1 (below, built by the session `todopagesections`) draws the sections of
this plan for a store with a root. It does that with the reading that core has today, and it
leaves the category everywhere else. The later stages start from it.

## Design

**What a section means.** The grouped view of a store's list is the store's plan tree, drawn
from the top. Precisely:

- The **root** is the one group that no group names, as the Prodrome finds it
  (`groups::Root::One`).
- The root is not a row. Its reading is the page's headline number.
- A **section** is a member of the root, in the order of the root's edges
  (`Group::edges`). Its heading is the group's body with its reading. Below the heading stand
  the todos that its tree reaches, by price. A subgroup is a sub-heading inside its section.
- A todo that no route from the root reaches is in one last section, **not attached**. Its
  worth is the `Conj` of its rows at −4, as a category heading's worth is today.
- **A todo under two top groups shows once in each section.** The tree already places a todo
  once for each route to it (`tree::Paths`, the product of routes), so this adds no rule. The
  reason: a todo that serves two groups is counted in both prices (the objectives plan, "A todo
  can serve two objectives; it is counted in both"). If it showed only under the first, the
  reader of the second section would not see a todo that moves that section's price, and
  "first" would depend on the order of edges, which is data the owner changes.
- **A store with no root.** Stage 1 draws it as before, by category. Stage 4 removes that
  path along with the category. After stage 4, with `Root::Several`, each root is a section, in
  id order (the order `Root::Several` gives). With `Root::Missing` (no group at all), every
  todo is in "not attached". Both cases are total, and neither needs a new rule: they are what
  the Prodrome's `Root` already says.
- **A group whose register holds a conflict** has no single term, so it is no group for the
  sections until the next write settles it. Its members fall under their other routes or under
  "not attached". The conflict still shows on the todo, whole, as today.
- **Colours.** No category has a colour today: `.tcat` is muted ink, and every section heading
  uses the same `.grouphead` and `.grouplabel` classes. So no colour moves and none is added. A
  section heading takes the classes a group heading has now.

**The types.** Stage 1 chooses its own types in the tree, view, grower and page files, which
that session owns. The types below are what stage 4 needs once the category is gone, and stage
4 starts from whatever stage 1 merged. In `suzatary_base::tree`:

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
`Env`, and `root_of` is private. Stage 1 reads the root with `suzatary_plan::objectives`, which
also reads the older `Conj` form; that reading is a second copy of the Prodrome's. So stage 2
moves that half of `Plan` into the Prodrome as a
public value, `groups::Groups` (the groups by id, `above`, `root()`, `group()`, `groups_of()`),
built from `(TodoId, term in force)` pairs. `Plan` holds one. Both growers then call one
function. The piece is generic over the todo schema and names no Suzatary concept, so it
belongs in the Prodrome (`reading/src/groups.rs`), beside `Plan`.

**What is deleted** (stage 6 deletes the last of it): the `[categories]` table and its parser,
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
`Mean` before stage 4 (see "The data step"). `todo update <group> --mean <p>` does that, because
`members::recompose` writes every group as the Prodrome's `Group` writes it.
`app/plan/tests/objectives.rs` ("The Prodrome's `groups::Plan` prices a store of `Mean` groups
as `objectives::prices` does") shows that the price does not move.

## Every reader and writer of the category, and what replaces it

Stage 1 changes the first five rows only for a store with a root, and it keeps the category on
the no-root path. The table states where each row ends: the stage that removes the category
from it.

| Where | What it does with the category | After |
|---|---|---|
| `app/base/src/tree.rs` (`Segment::Category`, `By::Category`, `Member.category`) | Groups the list by the category of a route's top todo. | `By::Attachment` and `Segment::Unattached` (above). Stage 4. |
| `app/todo/src/view.rs` (`members`, `tree`, `tree_node`) | Reads the category, or the kind's, into `Member`; prints `GroupBy::Category` nodes. | Reads no category. Prints the root's members as todo nodes and `GroupBy::Unattached`. Stage 4. |
| `app/api/src/routes.rs` (`tree`), `query.rs` (`TreeBy`), `wire.rs` (`TreeBy::Category`) | `/api/<chain>/tree?by=category`, the default. | `by=groups`, the default. The e2e compares the page with this route. Stage 4. |
| `app/wasm/src/grow.rs` (`Placed.category`, `"category"`, `Spot::Category`) | The tab's tree, by category. | `"groups"`, `Spot::Unattached`, the root read by `groups::Groups`. Stage 4. |
| `app/pages/src/todos.rs` | `Grouping::Category` (the default), `Place::Category`, the label "uncategorised", the category facet and chips, `Narrow::Category`, the add sheet's required category, `Kept::Category`, the category that "add under" copies from the parent. | `Grouping::Groups` (the default), `Place::Unattached` labelled "not attached", the chips pick a section and the list draws that section alone, and the sheet's chips pick a group, which sets the sheet's `parent` (it exists: "add under" sets it). No group is a valid answer, so the sheet no longer refuses a todo for want of one. `Kept::Group` remembers the last group. Stage 4. |
| `app/pages/src/todo.rs` (`Edit.category`, the chips "Pick a category") and `todoparts.rs` (the `cat` chip) | Shows the category under the title, and edits it. | The chips show the todo's groups (`groups_of`), and the edit sheet attaches and detaches the todo, with one new tab act over `members::recompose` (stage 4a). The category chip goes in stage 4b. |
| `app/pages/src/typstlist.rs`, `app/todo/src/shown.rs` (`OpenRow.category`), `app/todo/src/rendering/todos.typ` | The static open list prints `id · category · kind by author`. | It prints the todo's groups in the place of the category. Stage 4. |
| `app/todo/src/wire/todo.rs` (`Authored.category`, `TreeNode::Todo.category`, `GroupBy::Category`) | What a page receives. | The fields go and `GroupBy::Unattached` replaces `Category`. The generated TypeScript moves with `scripts/wire.sh`. Stage 4. |
| `app/plan/src/listed.rs` (`Package`, `Units`), `app/cli/src/commands/todos.rs` (`Packages`) and `app/cli/src/commands/migrate_objectives.rs` (builds its `Store` with `Units::Unknown`) | `todos open` prints the category as a "package" column; for the store that holds the release plan, it checks the name against `context.toml`'s units. `migrate-objectives` calls `listed` and passes no units. | The column goes, and `migrate-objectives` builds its `Store` with no `units`. Every row prints its groups, which `Urgency::Priced` and `Urgency::Missed` print already for priced rows. See "The roadmap's package" below. Stage 4. |
| The briefing | It reads `todos open --chain life`, so it reads the package column. | It reads the groups, from the same change. Stage 4. |
| `app/cli/src/commands/todo.rs` (`add --category`, `--kind`) | The operator's writer. | `--category` goes in stage 4; `--parent` attaches. `scripts/deployed-shape.sh` drops its `--category project`. `--kind` loses the second kind in stage 6, with `KINDS`. |
| `app/secretary/src/agent/surface.rs`, `secretary/surface.rs`, `verbs/propose_changes.rs`, `agent/reads.rs`, the snapshots `app/secretary/tests/mcp-surface.json` and `secretary-surface.json`, `calls.txt` | `todo_add` and `propose_changes` take `category`; `kind` offers the second kind; `context` lists the category vocabulary; `list_open_todos` prints each todo's category; "without `category` it takes the parent's". | `category` goes from every schema and `kind` from `todo_add`. `context` lists the store's groups (id and title, root first, then in the root's order) in the place of the vocabulary, inside the same `CATEGORIES_BUDGET`, renamed. `list_open_todos` prints `groups`. A model attaches a new todo with `parent`, which exists. Stage 5. |
| `app/inbox/src/secretary/changes.rs`, `request.rs`, `act_vocabulary.rs` (`Add`, `AddFrom` and `Update` hold `category`) | A card's acts carry the category to the tap. | The stored acts keep the field, because old cards hold it (the vocabulary is pinned, `acts.golden`). New cards write `""`, and performing a card does not read it. `Update`'s category was the secretary's way to move a todo, so one act is added, `Members(group, add, remove)`, performed by `members::recompose`, the function that `todo update --members`, the tab's act and `release items` call. Stage 5. |
| `scripts/hourly-triage.sh`, `OPERATOR.md`, `SECRETARY.md` | The prompts say "`category` drives which section it lands in". | They say that `parent` attaches a todo to a group, and that a todo with no group is "not attached". Stage 5. |
| `app/secretary/src/secretary/token_expiry.rs` ("the least important category"), `mail_health.rs`, `secretary/gate.rs`, `verbs/triage_cards.rs`, `app/server/src/secretary/routes.rs` | The box's own todos pick a category; the gate is handed the vocabulary. | The box's own todos name no category. The vocabulary argument goes. Stage 6. |
| `app/todo/src/authoring.rs` (`Door.categories`, `category`, `category_named`, the parent's category copied to a subtodo, `NewDecision.category`), `app/api/src/authored.rs`, `app/wasm/src/spelled.rs` (`Setting.categories`), `web/src/app/app.ts`, `web/src/stores/sync.ts`, `web/src/stores/core.ts` | The builder checks a category against the vocabulary. | Every writer writes `""`, so the check goes. `build_decision` has no caller outside its own tests: its category goes here, and the function itself is left to its own task. Stage 6. |
| `app/record/src/decoration/mod.rs` (`KINDS`, `CATEGORY_KINDS`, `takes_category`, `kind_category`), `block.rs` (`category:`), `record.rs` (`NoteSite::Category`) | The kind that implies a category; the block prints `category: category.<name>`. | Below. Stage 6. |
| `app/cli/src/instance.rs`, `instance/file.rs`, `instance/connections.rs`, `commands/init.rs`, `init/onboarding.rs`, `instance.sample.toml`, `app/connect/src/deployment.rs`, `app/api/src/wire.rs` (`MePayload.categories`), `app/pages/src/runtime.rs` (`Context.categories`), `AGENT.md` | The vocabulary: its table, parser, `init`, and the page's copy of it. | All go. Stage 6. |
| `app/connect/src/cast.rs` (`Todo.category`), `app/testkit/src/world/deployment.rs`, the fixture in `app/cli/tests/support/fixture.rs` | The made-up world's categories. | The cast gains a root and two groups, so every scene that drew categories draws sections. Stage 4 (the field itself goes in stage 6). |
| `app/held/src/categories.rs`, Android's `Intent.CATEGORY_*` | Unicode general categories and Android intent categories. | Not this category. Nothing. |

**Android.** The APK sends no category and reads none (a search of `android/` finds only
`Intent.CATEGORY_OPENABLE` and the manifest's intent categories). `/api/act/*` does not change.
`/api/me` loses `categories` in stage 6, which the APK does not read.

### The stored field

- **Old events keep it.** A todo record (`Authored`) stores `category` as a keyword field of a
  shipped kind, so its stored form cannot drop it, and the store is not rewritten. The inbox's
  `Add`, `AddFrom` and `Update` acts hold the field too, for the same reason.
- **No reader uses it** after stage 6: no fold, no wire type, no page, no prompt.
- **New events do not write it.** From stage 4 the page writes `""`; from stage 5 the agents
  write `""`; in stage 6 the `mk_*` constructors stop taking a category and write `""` for every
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
a category, it means the same as `todo`. So stage 6 removes it from `KINDS` (no new block may
call it) and deletes `CATEGORY_KINDS`, `takes_category` and `kind_category`. Its old records
still read and draw, as `KINDS` already allows for any stored block of another name
(`wire::todo::Block::Todo { name }`). The data step attaches its open todos to the group for its
context, so the classification it carried is not lost.

A card stored before stage 6 still holds the second kind in its `Add` or `AddFrom` act. Its stored bytes stay as they are, and the act is performed as `todo`.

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

**Stage 1 (done by the `todopagesections` pull request; that session owns the tree, view,
grower and page files).** It fixes the live page. On the Todos page of a store that has a root:

- the sections are the root's member groups, in the order of its edges;
- each section is headed by the group's body with its reading, and holds the todos its tree
  reaches, by price;
- a subgroup is a sub-heading;
- a todo that several groups name shows under each;
- the root is not a row, and its reading is the page's headline number;
- an open todo that no group reaches shows in a last section, "Not attached".

A store with no root is drawn as before, by category. Stage 1 reads the root with core's present
reading, `suzatary_plan::objectives`, which also reads `Conj` groups. So it needs no pin move
and no data step, and it keeps the category everywhere else. It merges after `grouprowsflat`
(#261): `todopagesections` merges master once #261 is in, and builds its section headings on
#261's group heading. Proof, from that session's brief: a page
rehearsal scene on a fixture store with a root, two groups, a subgroup, a shared todo and an
unattached todo, and the live page probe after the deploy.

**Stage 2 (Prodrome, public).** Add `groups::Groups` (above) and let `Plan::read` build one.
Files: `reading/src/groups.rs`, `core/tests/all/plan_groups.rs`, `CHANGELOG.md`. Proof: the
existing `plan_groups` laws, and one more law: `Groups::of` over the terms in force of a fold
gives the same `root()`, `group()` and `groups_of()` as `Plan::read` of that fold.

**Stage 3 (this repository).** Move the Prodrome pin to stage 2's revision: every `rev` in
`app/Cargo.toml`, `app/Cargo.lock` and `flake.nix`'s `inputs.prodrome.url`. The move also
takes `57efbbd` (`groups_of`) and `932100d` (a derived stored form of an event body). Proof:
`suzatary verify --pins` on every pinned chain, the conformance vectors unchanged, and the
gate's tree half. No reader changes.

**The data step**, after stage 3 and before stage 4b (below).

**Stage 4 (every reader the owner sees, and the owner's writers)** is two pull requests, in
this order.

**Stage 4a (the tab's membership act).** It goes first, and it removes nothing. The todo page's
edit sheet gains group chips that attach the todo to a group and detach it. The chips call
`members::recompose` through the tab's worker and seal one change on the group's register, as
`todo update --members` does. The box's `POST /api/objects` rule already takes any change whose
actor is the poster's. If the act's body is new to the box, `signatures::CLIENT_MIN` moves.
The category chip stays until 4b, so for that interval the edit sheet shows both, and the list
still reads only one classification (stage 1's sections). Files: `app/wasm/src/spelled.rs` (the
act, beside `authored::add` and `update`), `app/todo/src/members.rs` (unchanged, called),
`app/pages/src/todo.rs` and `todoparts.rs` (the chips), the worker's TypeScript that sends the
act, and `app/api/src/wire.rs` if the act needs a wire type. Proof: a scene in
`web/e2e/writes.test.ts` that attaches a todo to a group and finds it in that section after a
reload, and the proptest in `app/wasm/src/spelled.rs`, which checks that the tab and the box
write the same events, extended to the act.

**Stage 4b (the readers).** It starts from stage 1's page and 4a's act. It makes three changes.
It replaces stage 1's root reading (`suzatary_plan::objectives`) with `groups::Groups`, in the
box's tree and in the tab's grower. It removes the category from every reader. It removes the
no-root path of the grouping, so a store with no root follows `Root::Several` or
`Root::Missing` (above). Files: the rows of the table above that end in stage 4 (tree, view,
routes, grower, list page, todo page, static list, wire, `listed.rs` with `todos.rs` and
`migrate_objectives.rs`, the briefing's `todos open`, `todo.rs`'s `--category`), the cast and
the fixture, `web/e2e/harness.ts`. Commits, in order:

1. `tree`: `Segment::Unattached`, `By::Attachment`, no `Member.category`, the root read by
   `Groups`. Proof: the proptests in `app/base/src/tree.rs` (the monoid laws; the segment
   strategy draws `Unattached` in the place of `Category`), and `app/todo/tests/tree.rs`. Its
   household gains a root and two groups. The tests
   `a_subtodo_sits_under_its_parent_and_a_group_holds_the_root`,
   `grouping_twice_by_a_key_is_grouping_once` and `children_ascend_in_value_at_every_level`
   (below the top level) carry over, with stage 1's tests. One test pins that a store with no
   root and two groups has two sections and that its other todos are in "not attached".
2. `view::tree` and `/api/<chain>/tree` with `TreeBy::Groups`. Proof: `app/server/tests/web_vectors.rs`
   with `app/api/tests/web/*.json` moved to the new wire.
3. The tab's grower (`wasm::grow`, `"groups"`). Proof: `web/e2e/list.test.ts`, which compares
   the page's tree with `/api/<chain>/tree` for each `by`, at the page's instant.
4. The list page: `Grouping::Groups`, the section chips, the sheet's group chips setting
   `parent`, `Kept::Group`. A phone that kept `"category"` as its grouping reads it as no
   stored value and takes the default, `Groups`. Proof: the laws in
   `app/pages/tests/laws/todos.rs` with no `Category` nodes, `app/pages/tests/rehearsal/todos.json`,
   and the e2e helper `pickCategory` in `web/e2e/harness.ts` replaced by one that picks a group.
5. The todo page's category chip and its edit (4a's group chips stay), `todoparts.rs`, and the
   static open list (`todos.typ`, `OpenRow`). Proof: `app/pages/tests/laws/todo.rs`,
   `web/e2e/typstview.test.ts`.
6. `todos open`: the package column and `Packages`/`Units` go; every row prints its groups.
   `migrate-objectives` stops passing `Units::Unknown`. `todo add --category` goes. Proof: the
   pins `app/cli/tests/pins/{site,review,streamed,window}.pin`, `app/cli/tests/todos.rs`,
   `app/cli/tests/review.rs`, and `app/plan/tests/objectives.rs` for the migration.
7. The wire's TypeScript (`scripts/wire.sh`), and the screenshots (`web/e2e/shots.test.ts`).

**Stage 5 (the agents).** The MCP and secretary schemas, `context`, `list_open_todos`, the
inbox's `Members` act, the prompts. Proof: the snapshots `mcp-surface.json` and
`secretary-surface.json` (a schema change fails them until they are moved on purpose),
`app/secretary/tests/calls.rs` with `calls.txt`, `app/inbox/tests/act_literal.rs` with
`acts.golden` (the new act; the old acts still read), `app/secretary/tests/triage_cards.rs`,
and a test that a stored `Add` with a category performs as one with `""`.

**Stage 6 (the vocabulary goes).** Nothing writes a category now, so the rest is deletion: the
instance table and its parser, `init`, `onboarding`, `Deployment.categories`, `MePayload.categories`,
the tab's setting, the builder's check, the second kind, the block's `category:`, the
constructors' argument, the box's own todos' choice, the docs (`OPERATOR.md`, `SECRETARY.md`,
`AGENT.md`, `instance.sample.toml`). Proof: `app/cli/tests/instance.rs` with
`instance.golden`, `app/record/src/decoration/tests.rs` (the block's round trip, with no
`NoteSite::Category`), `app/todo/src/authoring.rs`'s tests, `app/wasm/src/spelled.rs`'s
proptest, and `suzatary verify --pins` (the old records still read and reprint).

`File` denies unknown fields and requires `categories`, so the deployment's `instance.toml`
loses its `[categories]` table in the same deploy as stage 6's code. The operator deploys with
`scripts/deploy.sh <rev> --instance <file>`, where `<file>` is the instance with the table
removed. The deploy commits that file over the served one with the code, so the config and the
code land together and revert together. The decisions `instancefile` and
`twochains` name "the categories" as a part of the deployment; stage 6's pull request proposes
the restated words with a `Lesson:` line.

**Stages 7 to 9** carry context on the groups. They are not launched until this plan is
reviewed (see "A group as the carrier of context").

## What the owner sees on the phone

- **Stage 1.** The live page works again. The owner's store has a root, so the one
  "uncategorised" section goes. The sections are the root's groups, in the root's order. Each is
  headed by the group's words and its reading, with its subgroups as sub-headings below. A todo
  in two groups is under both. Open todos that no group reaches are in the last section, "Not
  attached". The headline number is the root's reading. The grouping pill still says
  "Category". A store with no root (the phone can switch chains) still shows its categories.
  The add sheet, the todo page and the chips still use the category.
- **Stages 2 and 3.** Nothing.
- **The data step.** Nothing on the phone, unless a new group goes under the root. That group
  becomes a section, and it changes prices (see below). The owner reads both first on the
  scratch copy.
- **Stage 4a.** A todo's page shows its groups under the title, and its edit sheet attaches and
  detaches it; the todo moves between sections on the list. The category chip is still there
  until 4b.
- **Stage 4b.** The pill says "Groups" in the place of "Category". A store with no root shows its
  groups too, and the rest of it in "Not attached". The chips over the list pick a section. The
  add sheet picks a group, or none, in the place of a required category. The todo page's
  category chip goes. "Urgency" and "Flat" are as before.
- **Stage 5.** New cards from the secretary and the triage agent name a parent group in the
  place of a category, and a card can move a todo between groups. A todo the agent files with no
  group lands in "Not attached".
- **Stage 6.** Nothing visible. The edit sheet loses nothing more, because stage 4 already
  removed the category from it.

Between stage 4 and stage 5, the agents still write a category that no page shows, and their
new todos land in "Not attached" unless they name a `parent`. Stage 5 should land soon after
stage 4.

## The data step

Stage 1 needs no data step. Stage 4b needs one for two reasons.

- **It reads only `Mean` groups.** Stage 1 reads `Conj` groups too, so a store whose root or
  groups are still stored as a `Conj` shows its sections in stage 1, and it would show none
  after stage 4.
- **It removes the category from the no-root path and from "Not attached".** A todo whose
  category carries a meaning (in the owner's list, the two kinds of paid work and the
  university) and that no group reaches needs a group for that context first. The catch-all
  needs no group: its todos are "Not attached", which is what they are.

The operator does it on a scratch copy of the data tree first, then on the store. It must run
after stage 3 and before stage 4b, while `todos open --json` still prints each row's category
(the stored one, or the one the second kind implies).

1. List each open todo with its category: `todos open --chain life --json`. Keep the rows that
   stage 1 shows in "Not attached" and whose category carries a meaning.
2. For each such category, add a group: `todo add <group> --body … --rationale …`.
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

`grouprowsflat` (#261) makes the flat list hold todos only and shows a group as a heading in
the grouped view. The order is #261 first. Then `todopagesections` (stage 1) merges master and
builds its section headings on #261's group heading, so the sub-headings inside a section are
#261's heading, as stage 1 uses it. This plan adds only stage 4b's change to the top level: no
category and no no-root path. The flat view changes in stage 4b only by losing the category
chips.

## A group as the carrier of context

The owner: "We should also think about our context tooling, as context relevant to each subgroup
would be way easier to work with."

**What a model that works on a todo is given.** The context of a todo is the notes, decisions
and rules recorded on the groups above it, nearest first. Precisely: walk the routes from the
todo up to the root (the groups that name it, `groups_of`, then the groups that name those, and
so on). Each group on a route is read once, at its least distance from the todo, and ties go in
id order. Each group gives the entries recorded on it that are still in force. The todo's own
entries come first, then its direct groups', and the root's come last. A todo under two groups
gets both lines of ancestors. A group gives what applies to everything below it, so a rule
recorded once on "work for one kind of work" reaches every todo under that group, at any depth,
and no todo outside it. The context is a pure function of the store at an instant, the same on
the box and in the tab. It is cut to a budget from the far end: the root's entries go first.

**Where it is stored.** As events on the group's own todo in the store, with no side file. An
entry has a kind (`note`, `decision` or `rule`), its words as `MarkupSource` (checked, as a
todo's body is), and its author and `at`, as every event has. Later events revise or retire an
entry (an entry's register holds its frontier, like any other). The entries replicate, carry
signatures and fold as the rest of the store does, and a conflict shows whole. The decision `recordeddecisions` keeps
designs and plans as items of a store of their own. This follows the same principle, at the
level of a group. Shipped kinds' fields are frozen, so this is a new event kind of the todo
schema, not a new field on `Authored`. A record's `detail` is the todo's own long form and stays
so.

**What it replaces or narrows.**

- **The decision brief by path** (`suzatary decision brief --about <path or word>`). Today a
  session gets every decision that names its paths or words, whole, and the rest as one line
  each. A task is a todo of the roadmap store, so its groups (the objectives and any
  sub-objective) already say what it is about. The brief narrows to: the context of the task's
  todo, then the decisions it names. `--about` stays for a task that has no todo. The `memory/`
  store keeps the project-wide decisions. A rule that applies to one objective alone moves onto
  that objective's group.
- **The topic tags** (`suzatary_topics`, memberships of the secretary's rounds and notes in
  topics). A topic that names a context of the owner's life ("work for one kind of work") is
  then the group of that context. The secretary's note on a todo's context is an entry on the
  group, and a round about a todo reads the todo's context. Tags stay for rounds and notes that
  are about no todo. They are no longer how a model finds a todo's context.
- **The secretary's memory** (`Kind::Standing`, `Kind::Preference`) stays for what is about the
  owner and no group. A standing instruction about one context belongs on that group.

**The stages, priced against the rest** (none launched until this plan is reviewed):

- **Stage 7 (Prodrome and the todo schema).** The entry event kind, its fold, and `context(todo,
  at)` over `Groups`. Size: about stage 2 plus a new kind. A new kind is a stored format, so it
  needs laws over runs of acts at 20,000 cases (`lawsat20000`). Proof: a law that an entry on a
  group reaches exactly the todos below it, nearest first, and that a retired entry reaches
  none.
- **Stage 8 (the writers and the readers).** `todo note <group> --rule|--decision|--note`, a
  card act for the secretary, a `context` read for the MCP verbs that take a todo, and the
  entries drawn under a section heading. It is about the size of stage 5, and it needs stage 4.
- **Stage 9 (the narrowing).** `decision brief` reads the task's todo context first, and the
  secretary's topic of a context becomes its group. A data step moves the rules that now name
  one objective onto it. It is about the size of stage 6, and it needs stage 8 and a review of
  which decisions move.

The stages 1 to 6 do not wait on these.

## Next stages this plan names but does not do

- After stage 4, `suzatary_plan::objectives` still finds its root for the prices with its own
  `root_of` over `suzatary_record::group::Group`, which also reads the `Conj` form. That is
  then a second copy of `groups::Groups`. Once every store's groups are `Mean`s, `objectives`
  can read `Groups`, and the `Conj` reading in `record::group` can go.
- `authoring::build_decision` has no caller outside its own tests.
