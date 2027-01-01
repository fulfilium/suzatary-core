// The layout laws of a page that draws a list of rows, over the boxes the page measured: no title cut beside something
// wider, no text cut by its row, and the rows read in the order the page's model drew them.

export namespace layoutlaws {
  export type Box = { readonly left: number; readonly top: number; readonly right: number; readonly bottom: number };

  // How a title is drawn: whole, or cut by an ellipsis or by its own overflow.
  export type Cut = { readonly type: "Whole" } | { readonly type: "Cut"; readonly by: "Ellipsis" | "Overflow" };

  // What clips a line of text on one axis, between it and its row: nothing, an edge, or an ellipsis that says so.
  export type Clip = { readonly type: "Open" } | { readonly type: "Clipped"; readonly from: number; readonly to: number; readonly by: "Edge" | "Ellipsis" };

  export type Line = { readonly text: string; readonly box: Box; readonly x: Clip; readonly y: Clip };

  export type Title =
    | { readonly type: "None" }
    | { readonly type: "Title"; readonly text: string; readonly box: Box; readonly cut: Cut; readonly beside: readonly { readonly name: string; readonly box: Box }[] };

  // A row as drawn, in the order of the drawn tree, which is the order of the page's model.
  export type Row = { readonly name: string; readonly box: Box; readonly title: Title; readonly lines: readonly Line[] };

  // What a person would see broken, said with the boxes that show it.
  export type Broken = { readonly law: "title" | "clipped" | "order"; readonly row: string; readonly said: string };

  // A pixel of rounding either way is no defect.
  const SLACK = 1;

  const width = (b: Box): number => b.right - b.left;
  const print = (b: Box): string => `[${Math.round(b.left)},${Math.round(b.top)} ${Math.round(width(b))}×${Math.round(b.bottom - b.top)}]`;
  const span = (c: Clip): string => (c.type === "Open" ? "open" : `${Math.round(c.from)}..${Math.round(c.to)} by its ${c.by === "Edge" ? "edge" : "ellipsis"}`);
  const overlapsY = (a: Box, b: Box): boolean => a.top < b.bottom - SLACK && b.top < a.bottom - SLACK;
  const within = (from: number, to: number, inFrom: number, inTo: number): boolean => from >= inFrom - SLACK && to <= inTo + SLACK;

  // Law 1: a cut title has nothing on its line wider than itself.
  export const title = (r: Row): readonly Broken[] => {
    const t = r.title;
    if (t.type === "None") return [{ law: "title", row: r.name, said: `the row ${print(r.box)} has no title` }];
    if (t.cut.type === "Whole") return [];
    const by = t.cut.by;
    const wider = t.beside
      .filter((b) => overlapsY(b.box, t.box) && width(b.box) > width(t.box) + SLACK)
      .reduce<{ readonly name: string; readonly box: Box } | null>((w, b) => (w === null || width(b.box) > width(w.box) ? b : w), null);
    return wider === null
      ? []
      : [{ law: "title", row: r.name, said: `the title "${t.text}" ${print(t.box)} is cut by ${by === "Ellipsis" ? "an ellipsis" : "its overflow"} beside ${wider.name} ${print(wider.box)}, which is wider` }];
  };

  // Where a line shows on one axis, or null when its clip hides it: [from, to] and whether the clip cut it short.
  const shown = (from: number, to: number, c: Clip): { readonly from: number; readonly to: number; readonly cut: "No" | "Edge" | "Ellipsis" } | null => {
    if (c.type === "Open") return { from, to, cut: "No" };
    const f = Math.max(from, c.from);
    const t = Math.min(to, c.to);
    if (t - f <= SLACK) return null;
    return { from: f, to: t, cut: within(from, to, c.from, c.to) ? "No" : c.by };
  };

  // Law 2: a line of text shows whole and inside its row, or not at all; an ellipsis may shorten it on its own line.
  export const clipped = (r: Row): readonly Broken[] =>
    r.lines.flatMap((l): readonly Broken[] => {
      const x = shown(l.box.left, l.box.right, l.x);
      const y = shown(l.box.top, l.box.bottom, l.y);
      if (x === null || y === null) return [];
      const at = `"${l.text}" ${print(l.box)} in the row ${print(r.box)}`;
      if (y.cut !== "No" || x.cut === "Edge") return [{ law: "clipped", row: r.name, said: `${at} shows only in part, clipped across to ${span(l.x)} and down to ${span(l.y)}` }];
      if (!within(x.from, x.to, r.box.left, r.box.right) || !within(y.from, y.to, r.box.top, r.box.bottom))
        return [{ law: "clipped", row: r.name, said: `${at} stands outside its row` }];
      return [];
    });

  // Law 3: each row is printed after the one before it: below it, or beside it to its right, or inside it.
  export const order = (rows: readonly Row[]): readonly Broken[] =>
    rows.flatMap((b, i): readonly Broken[] => {
      const a = rows[i - 1];
      if (a === undefined) return [];
      const below = b.box.top >= a.box.bottom - SLACK;
      const right = overlapsY(a.box, b.box) && b.box.left >= a.box.right - SLACK;
      const inside = within(b.box.left, b.box.right, a.box.left, a.box.right) && within(b.box.top, b.box.bottom, a.box.top, a.box.bottom);
      return below || right || inside
        ? []
        : [{ law: "order", row: b.name, said: `drawn after ${a.name} ${print(a.box)}, it is printed at ${print(b.box)}, before it` }];
    });

  export const broken = (rows: readonly Row[]): readonly Broken[] => [...rows.flatMap(title), ...rows.flatMap(clipped), ...order(rows)];

  // Run in the page: the rows `rows` selects that have a box, each with its title as `title` selects it inside the
  // row. Self-contained, as the page receives its source.
  export const measure = (rows: string, title: string): Row[] => {
    const boxOf = (r: DOMRect): Box => ({ left: r.left, top: r.top, right: r.right, bottom: r.bottom });
    const shownAt = (e: Element): boolean => e.getClientRects().length > 0 && getComputedStyle(e).visibility === "visible";
    const nameOf = (e: Element): string => {
      const cls = typeof e.className === "string" && e.className !== "" ? `.${e.className.trim().split(/\s+/).join(".")}` : "";
      return `<${e.tagName.toLowerCase()}${cls}> "${(e.textContent ?? "").trim().slice(0, 40)}"`;
    };
    // The padding box of `e`, where its overflow clips.
    const inner = (e: Element): Box => {
      const r = e.getBoundingClientRect();
      const cs = getComputedStyle(e);
      const px = (v: string): number => parseFloat(v) || 0;
      return {
        left: r.left + px(cs.borderLeftWidth),
        top: r.top + px(cs.borderTopWidth),
        right: r.right - px(cs.borderRightWidth),
        bottom: r.bottom - px(cs.borderBottomWidth),
      };
    };
    // What `clip-path: inset(…)` leaves of `e`, a side given in pixels or as a share of the box.
    const inset = (e: Element, path: string): Box => {
      const r = e.getBoundingClientRect();
      const given = /^inset\(((?:-?[\d.]+(?:px|%) ?){1,4})\)$/.exec(path)?.[1]?.trim().split(" ");
      const top = given?.[0];
      if (given === undefined || top === undefined) throw new Error(`the layout laws cannot read the clip-path ${path} of ${nameOf(e)}`);
      const right = given[1] ?? top;
      const by = (side: string, whole: number): number => (side.endsWith("%") ? (parseFloat(side) / 100) * whole : parseFloat(side));
      return {
        left: r.left + by(given[3] ?? right, r.width),
        top: r.top + by(top, r.height),
        right: r.right - by(right, r.width),
        bottom: r.bottom - by(given[2] ?? top, r.height),
      };
    };
    // The clip that ends a line first says how it is cut; where two end together, an ellipsis is drawn there.
    const narrow = (c: Clip, from: number, to: number, by: "Edge" | "Ellipsis"): Clip => {
      if (c.type === "Open") return { type: "Clipped", from, to, by };
      const ends = Math.abs(to - c.to) <= 1 ? (by === "Ellipsis" ? by : c.by) : to < c.to ? by : c.by;
      return { type: "Clipped", from: Math.max(c.from, from), to: Math.min(c.to, to), by: ends };
    };
    // The clips between a text and its row, the row's own included.
    const clips = (from: Element, row: Element): { readonly x: Clip; readonly y: Clip } => {
      let x: Clip = { type: "Open" };
      let y: Clip = { type: "Open" };
      for (let e: Element | null = from; e !== null; e = e === row ? null : e.parentElement) {
        const cs = getComputedStyle(e);
        const b = inner(e);
        if (cs.clipPath !== "none") {
          const c = inset(e, cs.clipPath);
          x = narrow(x, c.left, c.right, "Edge");
          y = narrow(y, c.top, c.bottom, "Edge");
        }
        if (cs.overflowX !== "visible") x = narrow(x, b.left, b.right, cs.textOverflow === "ellipsis" ? "Ellipsis" : "Edge");
        if (cs.overflowY !== "visible") y = narrow(y, b.top, b.bottom, "Edge");
      }
      return { x, y };
    };
    const linesOf = (row: Element): Line[] => {
      const out: Line[] = [];
      const walk = document.createTreeWalker(row, NodeFilter.SHOW_TEXT);
      for (let n = walk.nextNode(); n !== null; n = walk.nextNode()) {
        const parent = n.parentElement;
        const text = (n.textContent ?? "").trim();
        if (parent === null || text === "" || !shownAt(parent)) continue;
        const range = document.createRange();
        range.selectNodeContents(n);
        const { x, y } = clips(parent, row);
        for (const r of range.getClientRects()) if (r.width > 0 && r.height > 0) out.push({ text: text.slice(0, 40), box: boxOf(r), x, y });
      }
      return out;
    };
    const cutOf = (t: Element): Cut => {
      const cs = getComputedStyle(t);
      const over = (cs.overflowX !== "visible" && t.scrollWidth > t.clientWidth + 1) || (cs.overflowY !== "visible" && t.scrollHeight > t.clientHeight + 1);
      return !over ? { type: "Whole" } : { type: "Cut", by: cs.textOverflow === "ellipsis" || cs.webkitLineClamp !== "none" ? "Ellipsis" : "Overflow" };
    };
    const titleOf = (row: Element): Title => {
      const t = row.querySelector(title);
      if (t === null) return { type: "None" };
      const beside = [...row.querySelectorAll("*")]
        .filter((e) => !e.contains(t) && !t.contains(e) && shownAt(e))
        .map((e) => ({ name: nameOf(e), box: boxOf(e.getBoundingClientRect()) }))
        .filter((b) => b.box.right > b.box.left);
      return { type: "Title", text: (t.textContent ?? "").trim().slice(0, 40), box: boxOf(t.getBoundingClientRect()), cut: cutOf(t), beside };
    };
    return [...document.querySelectorAll(rows)].filter(shownAt).map((row, i) => ({
      name: `row ${i + 1} ${row.getAttribute("data-todo") ?? row.getAttribute("data-key") ?? nameOf(row)}`,
      box: boxOf(row.getBoundingClientRect()),
      title: titleOf(row),
      lines: linesOf(row),
    }));
  };
}
export default layoutlaws;
