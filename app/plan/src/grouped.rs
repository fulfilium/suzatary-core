//! The list by what its todos move: each group, then the situations it names, and under each
//! situation the todos that move it, in the list's own order, so a reader sees what a todo is for.

use crate::listed::{Composition, ListRow};

/// A row of the grouped list, and how far down the tree it stands.
#[derive(Debug, Clone, Copy)]
pub struct Placed<'a> {
    pub depth: usize,
    pub row: &'a ListRow,
}

/// The list in two parts: what a group of the store reaches, then what none does.
#[derive(Debug, Clone)]
pub struct Grouped<'a> {
    /// A group no group names, with what it names beneath it; then any group of a circle, which
    /// no such group reaches.
    pub sections: Vec<Placed<'a>>,
    /// The situations no group names, each with the todos that move it, and the todos that move
    /// no situation.
    pub moves_no_situation: Vec<Placed<'a>>,
}

/// `rows` as a tree. A group no group of its store names stands at the top, and so does the first
/// group of a circle that none of those reaches. Each group is followed by the open members it
/// names, in the order of `rows`. A situation is followed by the todos that move it, so a todo
/// that moves two situations stands under both; a group that names one of its own ancestors does
/// not repeat it.
#[must_use]
pub fn grouped(rows: &[ListRow]) -> Grouped<'_> {
    let unnamed = || rows.iter().filter(|row| !named(rows, row));
    let is_group = |row: &&ListRow| matches!(row.composition, Composition::Group { .. });
    let mut sections = below_each(rows, unnamed().filter(is_group));
    for row in rows.iter().filter(is_group) {
        if !sections.iter().any(|placed| std::ptr::eq(placed.row, row)) {
            place(rows, row, 0, &mut Vec::new(), &mut sections);
        }
    }
    Grouped {
        sections,
        moves_no_situation: below_each(
            rows,
            unnamed().filter(|row| match row.composition {
                Composition::Situation => true,
                Composition::Leaf => row.moves.is_empty(),
                Composition::Group { .. } => false,
            }),
        ),
    }
}

fn below_each<'a>(rows: &'a [ListRow], tops: impl Iterator<Item = &'a ListRow>) -> Vec<Placed<'a>> {
    let mut out = Vec::new();
    for row in tops {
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
    let below: Vec<&ListRow> = match &row.composition {
        Composition::Group { members, .. } => rows
            .iter()
            .filter(|member| member.chain == row.chain && members.contains(&member.row.id))
            .collect(),
        Composition::Situation => rows
            .iter()
            .filter(|mover| mover.chain == row.chain && mover.moves.contains(&row.row.id))
            .collect(),
        Composition::Leaf => return,
    };
    path.push(row.row.id.as_str());
    let below: Vec<&ListRow> = below
        .into_iter()
        .filter(|m| !path.contains(&m.row.id.as_str()))
        .collect();
    for member in below {
        place(rows, member, depth + 1, path, out);
    }
    path.pop();
}
