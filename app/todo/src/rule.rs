//! A group's rule as the page reads it: the library's line first, then a line for each member
//! whose weight or offset is not the default, the member named as `name` does.

use prodrome_todo::group::Group;

/// The first line is `Group::rule`, which lists every member by id and which a page leaves
/// under the heading; each later line tells what the rows do not.
#[must_use]
pub fn lines(group: &Group, name: &dyn Fn(&str) -> String) -> Vec<String> {
    let notes = group.edges().iter().filter_map(|edge| {
        let weight = edge
            .weight
            .total_cmp(&1.0)
            .is_ne()
            .then(|| format!("weight {}", edge.weight));
        let offset = edge.offset.total_cmp(&0.0).is_ne().then(|| {
            format!(
                "matters little: cannot pull the group below {}",
                edge.offset
            )
        });
        let said: Vec<String> = weight.into_iter().chain(offset).collect();
        (!said.is_empty())
            .then(|| format!("{}: {}", name(&edge.member.to_string()), said.join("; ")))
    });
    std::iter::once(group.rule()).chain(notes).collect()
}
