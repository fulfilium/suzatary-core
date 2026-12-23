// The gallery's scenes: shots.test.ts registers one a row, and shots.count.ts counts those a run holds.

const THEMES = ["light", "dark"] as const;

export interface GalleryScene {
  readonly name: string;
  readonly width: "phone" | "middle" | "wide";
  readonly theme: (typeof THEMES)[number];
  /** The cards' states and the small fixes' pictures each take a scene of their own; `rest` is every other shot. */
  readonly takes: "rest" | "cards" | "split";
}

export const GALLERY: readonly GalleryScene[] = [
  // The widths the audit reads a page at: a phone, a small laptop and a wide window.
  ...(["phone", "middle", "wide"] as const).flatMap((width) => THEMES.map((theme) => ({ name: `${width}, ${theme}`, width, theme, takes: "rest" as const }))),
  // The card states file a card each and wait on the box.
  ...THEMES.map((theme) => ({ name: `phone cards, ${theme}`, width: "phone" as const, theme, takes: "cards" as const })),
  // The phone scene alone runs close to the test's time limit.
  { name: "phone, light, small fixes", width: "phone", theme: "light", takes: "split" },
];
