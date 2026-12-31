// WHAT THE APP TAKES FROM THE DESIGN SYSTEM (typst-design), each a sample of
// it: a ramp and a position, by the package's three rules (ink on a 15% grid,
// running text at medium or deeper, quiet tones near white), and on the dark
// ground the same jobs moved by `dark-stop` and `quiet-dark`.
// `scripts/gen-tokens.mjs` prints `look` as app/pages/src/samples.rs, from which
// the app's `Look` takes every colour the library has a name for, and `roles`
// as web/static/tokens.css. The documents and the kit import the package itself.
#import "@local/typst-design:0.1.0": dark-stop, fulfillment, palette, quiet, quiet-dark, ramps, shade, stops

// A neutral of the identity: the maroon ramp at `t`, all but grey.
#let neutral(t, chroma: 6%) = shade(ramps.maroon, t, chroma: chroma)

// The steps between the look's own (`--s-near`, `--s-with`, `--s-apart`, `--s-section`):
// `s-N` is N quarter-rems, `s-Nh` half a step more; in `em` of the root, printed as `rem`.
#let space = (
  s-0h: 0.125em,
  s-1h: 0.375em,
  s-2h: 0.625em,
  s-3: 0.75em,
  s-3h: 0.875em,
  s-6: 1.5em,
)

#let tokens = (
  look: (
    primary: palette.primary,
    light: (ground: quiet(ramps.sienna, 98%), ink: palette.ink, ink-muted: palette.ink-muted),
    dark: (
      ground: neutral(16%, chroma: 4%),
      ink: neutral(dark-stop(stops.ink), chroma: 3%),
      ink-muted: neutral(dark-stop(stops.medium), chroma: 10%),
    ),
  ),
  // The colours the library has no name for.
  roles: (
    light: (
      blue-35: ramps.blue.sample(35%),
      blue-wash: quiet(ramps.blue, stops.fill),
      blue-line: quiet(ramps.blue, stops.rule),
      // Something the box cannot show as it should (a proposal line with no card): the sienna
      // ramp, so a problem never reads as the maroon of what simply waits.
      problem: ramps.sienna.sample(35%),
      problem-wash: quiet(ramps.sienna, stops.rule),
      // A fraction that judges nothing (a sync's progress, a share of a whole):
      // the blue ramp, off the fulfillment scale's crimson-to-teal path, so it
      // never reads as a verdict.
      accent: ramps.blue.sample(35%),
    ),
    dark: (
      blue-35: ramps.blue.sample(dark-stop(35%)),
      blue-wash: quiet-dark(ramps.blue, stops.fill),
      blue-line: quiet-dark(ramps.blue, stops.rule),
      problem: ramps.sienna.sample(dark-stop(35%)),
      problem-wash: quiet-dark(ramps.sienna, stops.rule),
      accent: ramps.blue.sample(dark-stop(35%)),
    ),
  ),
  // A fulfillment's colour, the same in both themes: the package's one scale, bad to good.
  fulfillment: fulfillment,
  // The lengths the layout reads: a thumb's
  // target, the divider, the body's gutter on each side, the window's edge (the bar across the
  // top from it, at the foot below it), the least width a list and a page read as a column each
  // read well at, the secretary beside a page, a tab's width (the bar shows as many
  // destinations as the room holds of them), the height of the row of crumbs over a page, and the
  // reading column's measure. The tiles ask the room they stand in and the chrome asks the window:
  // two questions, no length ties them.
  space: space,
  measure: (
    tap: 2.75em,
    divider: space.s-6,
    gutter: 1em,
    wide: 62em,
    list: 20em,
    column: 30em,
    beside: 22em,
    crumb: 4em,
    crumbs: 3em,
    reading: 50em,
  ),
)
