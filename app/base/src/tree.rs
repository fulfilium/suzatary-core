//! Todos, subtodos and groups as one tree of terms.
//!
//! A [`Classifier`] sends a todo to [`Paths`], the paths build a [`Trie`], and [`term`] builds
//! a term per node. Nothing here computes a number.
//!
//! A subtodo is a `Ref` in its parent's spec, so ancestry is derived, never stored.
//! A key classifies a subtree by its root, so a subtodo sits wherever its parent does.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::TodoId;
use prodrome_term::fpl::PRIORITY_POWER;
use prodrome_term::term::{KernelF, Term, TermF};

/// An associative combine with a unit.
pub trait Monoid {
    fn empty() -> Self;
    #[must_use]
    fn combine(self, other: Self) -> Self;
}

/// A rose tree: `map` is its functor, `cata` its fold.
#[derive(Debug, Clone, PartialEq)]
pub struct Tree<A> {
    pub node: A,
    pub children: Vec<Tree<A>>,
}

impl<A> Tree<A> {
    pub fn map<B, F: FnMut(A) -> B>(self, f: &mut F) -> Tree<B> {
        Tree {
            node: f(self.node),
            children: self.children.into_iter().map(|c| c.map(f)).collect(),
        }
    }

    pub fn cata<B, F: FnMut(A, Vec<B>) -> B>(self, alg: &mut F) -> B {
        let children = self.children.into_iter().map(|c| c.cata(alg)).collect();
        alg(self.node, children)
    }

    /// The cata that keeps each node beside what `alg` folds its subtree to.
    pub fn scan<B, F: FnMut(&A, &[&B]) -> B>(self, alg: &mut F) -> Tree<(A, B)> {
        self.cata(&mut |node, children: Vec<Tree<(A, B)>>| {
            let below: Vec<&B> = children.iter().map(|c| &c.node.1).collect();
            let folded = alg(&node, &below);
            Tree {
                node: (node, folded),
                children,
            }
        })
    }

    /// Every node, parents before children.
    pub fn nodes(&self) -> Vec<&A> {
        let mut out = vec![&self.node];
        for child in &self.children {
            out.extend(child.nodes());
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Band {
    /// Below 0.5, or a todo that does not link or is on a loop, which is a problem to fix.
    Problem,
    /// 0.5 to below 0.7.
    Watch,
    /// 0.7 and up.
    Fine,
    /// `∅`, a todo with no function: neither problem nor fine, and after every priced band.
    Unpriced,
}

impl Band {
    #[must_use]
    pub fn of(value: Option<f64>) -> Band {
        match value {
            None => Band::Unpriced,
            Some(value) if value >= 0.7 => Band::Fine,
            Some(value) if value >= 0.5 => Band::Watch,
            Some(_) => Band::Problem,
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Band::Problem => "Problem",
            Band::Watch => "Watch",
            Band::Fine => "Fine",
            Band::Unpriced => "Unpriced",
        }
    }
}

/// One step of a path: a group a key names, or the todo its subtodos sit under.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Segment {
    Band(Band),
    /// A todo, whose subtodos are its children.
    Todo(TodoId),
    /// A situation, whose children are the todos that move it.
    Situation(TodoId),
    /// Where a todo that no section reaches and that moves no situation sits; it orders after every
    /// section. A situation no section holds stands at the top beside the sections.
    Unattached,
}

/// A word over segments with no segment twice in a row: the free monoid on
/// segments quotiented by `s·s = s`, so grouping by one key twice is grouping
/// by it once.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Path(Vec<Segment>);

impl Path {
    #[must_use]
    pub fn one(segment: Segment) -> Path {
        Path(vec![segment])
    }

    /// Its segments, root first.
    #[must_use]
    pub fn segments(&self) -> &[Segment] {
        &self.0
    }
}

impl Monoid for Path {
    fn empty() -> Path {
        Path::default()
    }

    /// Both sides are reduced, so only the seam can repeat.
    fn combine(mut self, other: Path) -> Path {
        let mut rest = other.0.into_iter().peekable();
        if rest.peek().is_some() && rest.peek() == self.0.last() {
            rest.next();
        }
        self.0.extend(rest);
        self
    }
}

/// Every place one todo sits, under the pointwise product: `{[]}` is the
/// unit and the combine concatenates every pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths(BTreeSet<Path>);

impl Paths {
    #[must_use]
    pub fn one(path: Path) -> Paths {
        Paths(BTreeSet::from([path]))
    }

    pub fn iter(&self) -> impl Iterator<Item = &Path> {
        self.0.iter()
    }
}

impl Monoid for Paths {
    fn empty() -> Paths {
        Paths::one(Path::empty())
    }

    fn combine(self, other: Paths) -> Paths {
        Paths(
            self.0
                .iter()
                .flat_map(|left| {
                    other
                        .0
                        .iter()
                        .map(move |right| left.clone().combine(right.clone()))
                })
                .collect(),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum By {
    /// The root's band.
    Urgency,
    /// The store's sections: a route that starts at a section's top adds nothing, since the ancestry
    /// puts it first, and any other route starts in [`Segment::Unattached`].
    Attachment(Sections),
    /// The todos above it, through the references.
    Ancestry,
}

impl By {
    fn sections(&self) -> Option<&Sections> {
        match self {
            By::Attachment(sections) => Some(sections),
            By::Urgency | By::Ancestry => None,
        }
    }
}

/// What the store's groups make of its list: where its sections stand, as the Prodrome's
/// `groups::Root` reads them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sections {
    /// The one group that no group names. It is no row: the todos it names are the sections, in
    /// the order of its edges, each once.
    One { root: TodoId, order: Vec<TodoId> },
    /// Two or more groups that no group names, in id order. Each is a section.
    Several(Vec<TodoId>),
    /// No group, or every group is named by one. Every todo is not attached.
    Missing,
}

impl Sections {
    /// Whether a route that starts at `top` is already inside a section.
    fn holds(&self, top: &TodoId) -> bool {
        match self {
            Sections::One { root, .. } => root == top,
            Sections::Several(roots) => roots.contains(top),
            Sections::Missing => false,
        }
    }
}

/// A classifier: the free monoid on [`By`], its unit the flat list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Classifier(Vec<By>);

impl Classifier {
    #[must_use]
    pub fn by(by: By) -> Classifier {
        Classifier(vec![by])
    }

    /// Where `todo` sits: one path per route to it. Without `Ancestry` there
    /// is one route, the todo alone, so keys read the todo itself.
    #[must_use]
    pub fn paths(&self, todo: &TodoId, members: &Members) -> Paths {
        let routes = if self.0.contains(&By::Ancestry) {
            routes(members, todo, &mut vec![todo.clone()])
        } else {
            vec![Vec::new()]
        };
        Paths(
            routes
                .into_iter()
                .map(|route| {
                    let top = route.first().unwrap_or(todo);
                    let root = &members[top];
                    self.0
                        .iter()
                        .map(|by| match by {
                            By::Urgency => Path::one(Segment::Band(root.band)),
                            By::Attachment(sections)
                                if sections.holds(top) || root.kind == Kind::Situation =>
                            {
                                Path::empty()
                            }
                            By::Attachment(_) => Path::one(Segment::Unattached),
                            By::Ancestry => Path(
                                route
                                    .iter()
                                    .map(|above| members[above].segment(above))
                                    .collect(),
                            ),
                        })
                        .fold(Path::empty(), Path::combine)
                })
                .collect(),
        )
    }

    /// The tree that places every member by this classifier. Under [`By::Attachment`] the root is not a
    /// row: its members stand at the top in the order of its edges, [`Segment::Unattached`] after
    /// them, and the top is [`Place::Root`].
    #[must_use]
    pub fn grow(&self, members: &Members) -> Tree<Place> {
        let tree = Trie::of(members, self).tree();
        match self.0.iter().find_map(By::sections) {
            Some(Sections::One { root, order }) => tree.sectioned(root, order),
            Some(Sections::Several(_) | Sections::Missing) => Tree {
                node: Place::Sections,
                children: tree.children,
            },
            None => tree,
        }
    }
}

impl Monoid for Classifier {
    fn empty() -> Classifier {
        Classifier::default()
    }

    fn combine(mut self, other: Classifier) -> Classifier {
        self.0.extend(other.0);
        self
    }
}

/// Every route from a root down to `todo`, excluding it, root first. A parent
/// already on the walk is cut, so a cycle is placed rather than unrolled.
fn routes(members: &Members, todo: &TodoId, walk: &mut Vec<TodoId>) -> Vec<Vec<TodoId>> {
    let parents: Vec<&TodoId> = members[todo]
        .parents
        .iter()
        .filter(|parent| !walk.contains(parent))
        .collect();
    if parents.is_empty() {
        return vec![Vec::new()];
    }
    let mut out = Vec::new();
    for parent in parents {
        walk.push(parent.clone());
        for mut route in routes(members, parent, walk) {
            route.push(parent.clone());
            out.push(route);
        }
        walk.pop();
    }
    out
}

/// A todo the tree places: what the classifiers read and what a row shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Member {
    /// The action line, as plain text.
    pub title: String,
    /// The band of its own standing.
    pub band: Band,
    /// What it is, which says what its step in a path is.
    pub kind: Kind,
    /// The members whose spec holds a `Ref` to it, and the situations it moves.
    pub parents: BTreeSet<TodoId>,
}

impl Member {
    /// The step of a path that is this member, named `todo`.
    fn segment(&self, todo: &TodoId) -> Segment {
        match self.kind {
            Kind::Situation => Segment::Situation(todo.clone()),
            Kind::Todo => Segment::Todo(todo.clone()),
        }
    }
}

/// What a member of the tree is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A fact with a level: the todos that move it stand under it.
    Situation,
    /// Any other todo.
    Todo,
}

pub type Members = BTreeMap<TodoId, Member>;

/// `members` with the todos of `dropped` taken out, and out of every member's parents, so a
/// member under a dropped one stands where its other parents put it.
#[must_use]
pub fn without(mut members: Members, dropped: &BTreeSet<TodoId>) -> Members {
    members.retain(|todo, _| !dropped.contains(todo));
    for member in members.values_mut() {
        member.parents.retain(|parent| !dropped.contains(parent));
    }
    members
}

/// What a todo says of its place: the todos its specs name, and the situations it moves.
pub struct Above<'a> {
    pub todo: &'a TodoId,
    /// Every spec it may read, a conflict giving several.
    pub specs: Vec<&'a Term>,
    pub moves: BTreeSet<&'a TodoId>,
}

/// The parents of each listed todo: the listed todos whose spec names it, and the listed
/// situations it moves.
#[must_use]
pub fn parents<'a>(
    listed: impl IntoIterator<Item = Above<'a>>,
) -> BTreeMap<TodoId, BTreeSet<TodoId>> {
    let listed: Vec<_> = listed.into_iter().collect();
    let names: BTreeSet<&TodoId> = listed.iter().map(|above| above.todo).collect();
    let mut out: BTreeMap<TodoId, BTreeSet<TodoId>> = BTreeMap::new();
    for above in &listed {
        for child in above.specs.iter().flat_map(|spec| refs(spec)) {
            if let Some(child) = TodoId::new(child).ok().filter(|c| names.contains(c)) {
                out.entry(child).or_default().insert(above.todo.clone());
            }
        }
        for situation in above.moves.iter().filter(|s| names.contains(**s)) {
            out.entry(above.todo.clone())
                .or_default()
                .insert((*situation).clone());
        }
    }
    out
}

/// The stores a term names with a qualified reference (`RefIn`), by the name or genesis it spells.
#[must_use]
pub fn stores_named(term: &Term) -> BTreeSet<&str> {
    let mut out = BTreeSet::new();
    if let TermF::Ref {
        store: Some(store), ..
    } = term.out()
    {
        out.insert(store.as_str());
    }
    for child in term.out().children() {
        out.extend(stores_named(child));
    }
    out
}

#[must_use]
pub fn refs(term: &Term) -> BTreeSet<&str> {
    let mut out = BTreeSet::new();
    if let TermF::Ref {
        store: None,
        entity,
    } = term.out()
    {
        out.insert(entity.as_str());
    }
    for child in term.out().children() {
        out.extend(refs(child));
    }
    out
}

/// Paths, shared by prefix: the free structure on them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Trie(BTreeMap<Segment, Trie>);

impl Trie {
    /// Every member placed by `classifier`, each at its paths then itself.
    #[must_use]
    pub fn of(members: &Members, classifier: &Classifier) -> Trie {
        let mut trie = Trie::default();
        for todo in members.keys() {
            let own = Paths::one(Path::one(members[todo].segment(todo)));
            for path in classifier.paths(todo, members).combine(own).iter() {
                trie.insert(path.segments());
            }
        }
        trie
    }

    fn insert(&mut self, segments: &[Segment]) {
        if let Some((first, rest)) = segments.split_first() {
            self.0.entry(first.clone()).or_default().insert(rest);
        }
    }

    /// The trie as a tree, its root the whole list.
    #[must_use]
    pub fn tree(self) -> Tree<Place> {
        fn under(trie: Trie) -> Vec<Tree<Place>> {
            trie.0
                .into_iter()
                .map(|(segment, below)| Tree {
                    node: Place::At(segment),
                    children: under(below),
                })
                .collect()
        }
        Tree {
            node: Place::All,
            children: under(self),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    All,
    /// The top of a sectioned list with no one root: each section stands at the top, in order,
    /// and the list has no headline.
    Sections,
    /// The top of a sectioned tree, the root, whose reading is the headline of the list.
    Root(TodoId),
    At(Segment),
}

impl Tree<Place> {
    fn sectioned(self, root: &TodoId, order: &[TodoId]) -> Tree<Place> {
        let (rooted, loose): (Vec<_>, Vec<_>) = self
            .children
            .into_iter()
            .partition(|child| child.node == Place::At(Segment::Todo(root.clone())));
        let mut children: Vec<Tree<Place>> =
            rooted.into_iter().flat_map(|root| root.children).collect();
        children.sort_by_key(|child| {
            match &child.node {
                Place::At(Segment::Todo(todo) | Segment::Situation(todo)) => {
                    order.iter().position(|named| named == todo)
                }
                Place::All
                | Place::Sections
                | Place::Root(_)
                | Place::At(Segment::Band(_) | Segment::Unattached) => None,
            }
            .unwrap_or(order.len())
        });
        children.extend(loose);
        Tree {
            node: Place::Root(root.clone()),
            children,
        }
    }
}

/// The term algebra: a todo is `Ref(todo)` — its subtodos are in its own
/// function — and a group is the `Mean` of its children, each of weight 1, at p = −4, a group of
/// one being that one.
#[must_use]
pub fn term(place: &Place, children: &[&Term]) -> Term {
    match (place, children) {
        (Place::At(Segment::Todo(todo) | Segment::Situation(todo)) | Place::Root(todo), _) => {
            Term::new(TermF::Ref {
                store: None,
                entity: todo.as_str().to_owned(),
            })
        }
        (_, [one]) => (*one).clone(),
        (_, many) => Term::new(TermF::Kernel(KernelF::Mean {
            members: many
                .iter()
                .map(|t| prodrome_term::term::Member {
                    weight: 1.0,
                    term: (*t).clone(),
                })
                .collect(),
            p: PRIORITY_POWER,
        })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn id(name: &str) -> TodoId {
        TodoId::new(name).expect("an id")
    }

    fn segment() -> impl Strategy<Value = Segment> {
        prop_oneof![
            Just(Segment::Unattached),
            "[xy]".prop_map(|s| Segment::Situation(id(&format!("{s}{s}{s}")))),
            prop_oneof![Just(Band::Problem), Just(Band::Fine)].prop_map(Segment::Band),
            "[xy]".prop_map(|s| Segment::Todo(id(&format!("{s}{s}{s}")))),
        ]
    }

    fn path() -> impl Strategy<Value = Path> {
        proptest::collection::vec(segment(), 0..5).prop_map(|s| {
            s.into_iter()
                .map(Path::one)
                .fold(Path::empty(), Path::combine)
        })
    }

    proptest! {
        #[test]
        fn paths_form_a_monoid(a in path(), b in path(), c in path()) {
            prop_assert_eq!(a.clone().combine(Path::empty()), a.clone());
            prop_assert_eq!(Path::empty().combine(a.clone()), a.clone());
            prop_assert_eq!(
                a.clone().combine(b.clone()).combine(c.clone()),
                a.combine(b.combine(c))
            );
        }

        #[test]
        fn a_segment_twice_is_once(a in path(), s in segment()) {
            let once = a.clone().combine(Path::one(s.clone()));
            prop_assert_eq!(once.clone().combine(Path::one(s)), once);
        }

        #[test]
        fn path_sets_form_a_monoid(a in path(), b in path(), c in path(), d in path()) {
            let x = Paths(BTreeSet::from([a, b]));
            let y = Paths::one(c);
            let z = Paths(BTreeSet::from([d, Path::empty()]));
            prop_assert_eq!(x.clone().combine(Paths::empty()), x.clone());
            prop_assert_eq!(Paths::empty().combine(x.clone()), x.clone());
            prop_assert_eq!(
                x.clone().combine(y.clone()).combine(z.clone()),
                x.combine(y.combine(z))
            );
        }
    }

    fn member(worth: f64, parents: &[&str]) -> Member {
        Member {
            title: String::new(),
            band: Band::of(Some(worth)),
            kind: Kind::Todo,
            parents: parents.iter().map(|p| id(p)).collect(),
        }
    }

    /// `parent` (Fine) has `child` (Problem); `loner` stands alone.
    fn family() -> Members {
        BTreeMap::from([
            (id("parent"), member(0.8, &[])),
            (id("child"), member(0.2, &["parent"])),
            (id("loner"), member(0.6, &[])),
        ])
    }

    fn placed(members: &Members, classifier: &Classifier, todo: &str) -> Vec<Vec<Segment>> {
        classifier
            .paths(&id(todo), members)
            .iter()
            .map(|p| p.segments().to_vec())
            .collect()
    }

    #[test]
    fn classifiers_compose_by_concatenation() {
        let members = family();
        let (u, c, a) = (
            Classifier::by(By::Urgency),
            Classifier::by(By::Attachment(Sections::Several(vec![id("parent")]))),
            Classifier::by(By::Ancestry),
        );
        for todo in ["parent", "child", "loner"] {
            assert_eq!(
                placed(
                    &members,
                    &u.clone().combine(c.clone()).combine(a.clone()),
                    todo
                ),
                placed(
                    &members,
                    &u.clone().combine(c.clone().combine(a.clone())),
                    todo
                )
            );
            assert_eq!(
                placed(&members, &Classifier::empty(), todo),
                vec![Vec::<Segment>::new()]
            );
        }
    }

    #[test]
    fn a_cycle_is_placed_not_unrolled() {
        let members = BTreeMap::from([
            (id("aaa"), member(0.5, &["bbb"])),
            (id("bbb"), member(0.5, &["aaa"])),
        ]);
        let tree = Trie::of(&members, &Classifier::by(By::Ancestry)).tree();
        assert_eq!(tree.children.len(), 2);
        assert!(tree.children.iter().all(|c| c.children.len() == 1));
    }
}
