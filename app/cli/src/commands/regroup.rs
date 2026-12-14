//! `suzatary todo regroup`: the one-shot that writes each parent still stored as a `Conj` of its
//! subtodos again as the `Mean` that reads the same. It appends a new spec for each parent and
//! rewrites no history. Delete it once every store has run it.

use std::collections::BTreeMap;

use anyhow::{Context as _, bail};
use prodrome_data::event::TodoId;
use prodrome_reading::groups::Root;
use prodrome_term::fpl::mk_mean;
use prodrome_term::term::{KernelF, Member, Term, TermF};
use suzatary_base::capability::Clock as _;
use suzatary_io_local::clock::SystemClock;
use suzatary_record::group::{HOME, of_one_store, reference};
use suzatary_signatures::believed::Preview;
use suzatary_signatures::signatures::Signers;
use suzatary_store::store::{Prodrome as _, Reads as _};
use suzatary_todo::todos::{OpenTodo, current, open_todos};

use super::todo::{appended_lines, writer};
use crate::instance::ChainDir;

/// What a stored spec is to the verb.
#[derive(Debug, PartialEq)]
enum Spec {
    /// Not a `Conj` that names a subtodo.
    Elsewhere,
    /// A `Conj` of an optional own term and subtodos, and the `Mean` that reads the same, if the
    /// kernel takes one.
    Parent(Option<Term>),
}

fn read(spec: &Term) -> Spec {
    let TermF::Kernel(KernelF::Conj { terms, p }) = spec.out() else {
        return Spec::Elsewhere;
    };
    match terms.iter().position(|term| reference(term).is_some()) {
        None => Spec::Elsewhere,
        Some(first) => Spec::Parent(mean_of(&terms[..first], &terms[first..], *p)),
    }
}

/// `own` of weight 1, then each subtodo at the number of times the `Conj` names it.
fn mean_of(own: &[Term], subtodos: &[Term], p: f64) -> Option<Term> {
    let own = match own {
        [] => None,
        [only] => Some(only),
        _ => return None,
    };
    let mut counted: Vec<(&str, Option<f64>, f64, &Term)> = Vec::new();
    for term in subtodos {
        let (id, offset) = reference(term)?;
        match counted
            .iter_mut()
            .find(|(held, held_offset, ..)| *held == id && *held_offset == offset)
        {
            Some((_, _, weight, _)) => *weight += 1.0,
            None => counted.push((id, offset, 1.0, term)),
        }
    }
    let members = own
        .into_iter()
        .map(|term| Member {
            weight: 1.0,
            term: term.clone(),
        })
        .chain(counted.into_iter().map(|(_, _, weight, term)| Member {
            weight,
            term: term.clone(),
        }))
        .collect();
    mk_mean(members, p).ok()
}

/// The groups that no group names, after `replaced` stand in the place of the specs they replace.
fn roots(open: &[OpenTodo], replaced: &BTreeMap<TodoId, Term>) -> Vec<TodoId> {
    let groups = of_one_store(open.iter().filter_map(|todo| {
        Some((
            todo.id.clone(),
            replaced.get(&todo.id).or(todo.spec.as_ref())?,
        ))
    }));
    match groups.root(&HOME) {
        Root::Missing => Vec::new(),
        Root::One(root) => vec![root.clone()],
        Root::Several(roots) => roots.clone(),
    }
}

/// What the verb does to one store's open todos.
#[derive(Debug, PartialEq)]
struct Plan {
    found: usize,
    rewrites: BTreeMap<TodoId, Term>,
    /// The parents that would stand as roots after the rewrite and do not today.
    new_roots: Vec<TodoId>,
}

fn plan(open: &[OpenTodo]) -> Plan {
    let parents: Vec<(&TodoId, Spec)> = open
        .iter()
        .filter_map(|todo| Some((&todo.id, read(todo.spec.as_ref()?))))
        .filter(|(_, spec)| *spec != Spec::Elsewhere)
        .collect();
    let rewrites: BTreeMap<TodoId, Term> = parents
        .iter()
        .filter_map(|(id, spec)| match spec {
            Spec::Parent(Some(mean)) => Some(((*id).clone(), mean.clone())),
            Spec::Parent(None) | Spec::Elsewhere => None,
        })
        .collect();
    let before = roots(open, &BTreeMap::new());
    let after = roots(open, &rewrites);
    let new_roots = if after.len() > 1 {
        after
            .into_iter()
            .filter(|root| !before.contains(root))
            .collect()
    } else {
        Vec::new()
    };
    Plan {
        found: parents.len(),
        rewrites,
        new_roots,
    }
}

/// Writes each open parent of the chain stored as a `Conj` again as a `Mean`, and prints how many
/// it found, rewrote and left. A store that the rewrite would leave with a second root is left
/// whole and refused. Under `dry_run` it writes nothing and prints the counts it would reach.
pub fn regroup(chain: &ChainDir, keys: &Signers, actor: &str, dry_run: bool) -> anyhow::Result<()> {
    let store = writer(chain, keys, actor)?;
    let now = SystemClock.now();
    let _held = store.locked().context("taking the chain's write lock")?;
    let mut preview =
        Preview::of(store.objects().context("reading the chain")?).context("reading the chain")?;
    let open = open_todos(preview.sides(), now, &chain.policy.untrusted)
        .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))?;
    let Plan {
        found,
        rewrites,
        new_roots,
    } = plan(&open);
    if !new_roots.is_empty() {
        println!("found {found}, rewritten 0, left {found}");
        let names: Vec<&str> = new_roots.iter().map(TodoId::as_str).collect();
        bail!(
            "the rewrite would leave this store with more than one root; no group names {}",
            names.join(", ")
        );
    }
    let rewritten = if dry_run { 0 } else { rewrites.len() };
    println!(
        "found {found}, rewritten {rewritten}, left {}",
        found - rewritten
    );
    if dry_run {
        return Ok(());
    }
    let events = rewrites
        .into_iter()
        .map(|(id, mean)| {
            let parent = current(&preview.sides().0, now, id.as_str())
                .with_context(|| format!("{id} has no content on the chain"))?;
            suzatary_todo::authoring::respecified(&parent, mean, now, actor, "group as a Mean")
                .map_err(|refusal| anyhow::anyhow!("{}", refusal.message()))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    appended_lines(&store, &chain.policy.untrusted, &mut preview, events, now).map(drop)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use prodrome_fpl::fpl::{self, Env, Member as Function, Node, Standing, Stores, link};
    use prodrome_term::fpl::{mk_conj, mk_flat, mk_offset, mk_ref};
    use proptest::prelude::*;
    use suzatary_base::capability::Datetime;
    use suzatary_signatures::believed::Believed;

    use super::*;

    const CHILDREN: [&str; 3] = ["aaa", "bbb", "ccc"];

    /// The value of `spec` as the todo `parent`, over children that are each flat at a level.
    fn read_as_parent(spec: Term, levels: &[f64]) -> Option<f64> {
        let mut specs: BTreeMap<String, Term> = CHILDREN
            .iter()
            .zip(levels)
            .map(|(id, level)| ((*id).to_owned(), mk_flat(*level).expect("a flat")))
            .collect();
        specs.insert("parent".to_owned(), spec);
        let stores = Stores::new().with(
            Believed::HOME,
            Function {
                specs,
                env: Env::new(),
            },
        );
        let now = fpl::instant_of(Datetime::new(2026, 9, 7, 12, 0, 0, 0).expect("an instant"));
        match link(&Node::new(Believed::HOME, "parent"), &stores).fulfillment(now, &Env::new()) {
            Standing::Term(value) => value,
            Standing::OnLoop | Standing::Unknown(_) => panic!("the children link"),
        }
    }

    proptest! {
        /// The migration moves no reading: a `Conj` of an optional own term and subtodos, one
        /// reference repeated for each unit of weight and some of them under an `Offset`, reads
        /// as the `Mean` the verb writes in its place, at every exponent.
        #[test]
        fn a_conj_of_subtodos_reads_as_its_mean(
            own in prop::option::of(0.05f64..1.0),
            named in prop::collection::vec((0..CHILDREN.len(), prop::option::of(0.0f64..1.0)), 1..6),
            levels in prop::collection::vec(0.05f64..1.0, CHILDREN.len()),
            p in prop::sample::select(vec![-32.0, -8.0, -4.0, -1.0, -0.5, 0.0]),
        ) {
            let subtodos = named.iter().map(|(child, offset)| {
                let target = mk_ref(CHILDREN[*child].to_owned()).expect("a ref");
                match offset {
                    None => target,
                    Some(delta) => mk_offset(*delta, target).expect("an offset"),
                }
            });
            let terms: Vec<Term> = own
                .map(|level| mk_flat(level).expect("a flat"))
                .into_iter()
                .chain(subtodos)
                .collect();
            let conj = mk_conj(terms, p).expect("a conj");
            let Spec::Parent(Some(mean)) = read(&conj) else {
                return Err(TestCaseError::fail("a parent the verb writes as a Mean"));
            };
            match (read_as_parent(conj, &levels), read_as_parent(mean, &levels)) {
                (Some(was), Some(now)) => {
                    prop_assert!((was - now).abs() <= 1e-12 * was.max(1e-3), "{was} != {now}");
                }
                (was, now) => prop_assert_eq!(was, now),
            }
        }
    }
}
