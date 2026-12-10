//! The list as the tree of its groups: each group, then its members in the list's own order
//! beneath it, so a reader sees how the todos compose.

use crate::listed::{Composition, ListRow};

/// A row of the grouped list, and how far down the tree it stands.
#[derive(Debug, Clone, Copy)]
pub struct Placed<'a> {
    pub depth: usize,
    pub row: &'a ListRow,
}

/// `rows` as a tree: a row no group of its store names stands at the top, and each group is
/// followed by the open members it names, in the order of `rows`. A todo two groups name stands
/// under both; a group that names one of its own ancestors does not repeat it.
#[must_use]
pub fn grouped(rows: &[ListRow]) -> Vec<Placed<'_>> {
    let mut out = Vec::new();
    for row in rows.iter().filter(|row| !named(rows, row)) {
        place(rows, row, 0, &mut Vec::new(), &mut out);
    }
    out
}

fn named(rows: &[ListRow], row: &ListRow) -> bool {
    rows.iter().any(|group| {
        group.chain == row.chain
            && matches!(&group.composition, Composition::Group { members, .. }
                if members.contains(&row.row.id))
    })
}

fn place<'a>(
    rows: &'a [ListRow],
    row: &'a ListRow,
    depth: usize,
    path: &mut Vec<&'a str>,
    out: &mut Vec<Placed<'a>>,
) {
    out.push(Placed { depth, row });
    let Composition::Group { members, .. } = &row.composition else {
        return;
    };
    path.push(row.row.id.as_str());
    let below: Vec<&ListRow> = rows
        .iter()
        .filter(|member| {
            member.chain == row.chain
                && members.contains(&member.row.id)
                && !path.contains(&member.row.id.as_str())
        })
        .collect();
    for member in below {
        place(rows, member, depth + 1, path, out);
    }
    path.pop();
}
