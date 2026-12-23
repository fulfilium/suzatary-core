// The gallery's scenes: shots.test.ts registers one a row, shots.count.ts counts those a run holds, and the lanes'
// guard (app/cli/tests/guards/gate_lanes.rs) reads each row's name, so a name is written out.

export interface GalleryScene {
  readonly name: string;
  readonly width: "phone" | "middle" | "wide";
  readonly theme: "light" | "dark";
  /** The cards' states and the small fixes' pictures each take a scene of their own; `rest` is every other shot. */
  readonly takes: "rest" | "cards" | "split";
}

export const GALLERY: readonly GalleryScene[] = [
  // The widths the audit reads a page at: a phone, a small laptop and a wide window.
  { name: "phone, light", width: "phone", theme: "light", takes: "rest" },
  { name: "phone, dark", width: "phone", theme: "dark", takes: "rest" },
  { name: "middle, light", width: "middle", theme: "light", takes: "rest" },
  { name: "middle, dark", width: "middle", theme: "dark", takes: "rest" },
  { name: "wide, light", width: "wide", theme: "light", takes: "rest" },
  { name: "wide, dark", width: "wide", theme: "dark", takes: "rest" },
  // The card states file a card each and wait on the box.
  { name: "phone cards, light", width: "phone", theme: "light", takes: "cards" },
  { name: "phone cards, dark", width: "phone", theme: "dark", takes: "cards" },
  // The phone scene alone runs close to the test's time limit.
  { name: "phone, light, small fixes", width: "phone", theme: "light", takes: "split" },
  { name: "phone, dark, small fixes", width: "phone", theme: "dark", takes: "split" },
];
