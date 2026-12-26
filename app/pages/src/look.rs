//! The application's look. `tests/boundary.rs` writes `web/static/look.css` from it.

use components::look::{
    Between, Case, Face, Family, Group, Look, Naming, Sizes, Titles, Unit, Voice,
};

use crate::samples;

const DISPLAY: Family = Family::Served(Face {
    name: "Crimson Pro",
    file: "fonts/CrimsonPro-200-900.woff2",
    weights: (200, 900),
    without: "Georgia, serif",
});
const SERIF: Family = Family::Served(Face {
    name: "Source Serif 4",
    file: "fonts/source-serif-4-latin-opsz-normal.woff2",
    weights: (200, 900),
    without: "Georgia, serif",
});
const SANS: Family = Family::Served(Face {
    name: "Source Sans 3",
    file: "fonts/source-sans-3-latin-wght-normal.woff2",
    weights: (200, 900),
    without: "system-ui, sans-serif",
});

/// The three colours are samples of the design system; the library derives every other colour from them.
pub const LOOK: Look = Look {
    colour: samples::PRIMARY,
    titles: Titles::Coloured,
    day: samples::DAY,
    night: samples::NIGHT,
    title: Naming {
        voice: Voice::new(DISPLAY, 600),
        tracking: 0.0,
        case: Case::AsWritten,
    },
    heading: Naming {
        voice: Voice::new(SANS, 600),
        tracking: 0.14,
        case: Case::Capitals,
    },
    item: Voice::new(SERIF, 600),
    read: Voice::new(SERIF, 400),
    control: Voice::new(SANS, 400),
    sizes: Sizes::new(16.0, 1.2, 4.0),
    unit: Unit::px(4.0),
    corner: 8,
    between: Between::DashesAndDiamonds,
    group: Group::Open,
};
