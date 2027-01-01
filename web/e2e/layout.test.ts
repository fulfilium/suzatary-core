/**
 * The layout laws (`layoutlaws.ts`) at phone width over every page of the test world that draws a list of rows: a page
 * is a line of data naming its rows and their titles, and each law is written once.
 */

import assert from "node:assert/strict";

import { BASE, converse, longDigestCard, longRow, LONG_ROW, PHONE, PROPOSED_BASE, required, suite, tapped, SHORT_ROW, topicRounds, WIDE, WRITE_BASE, ROWS } from "./harness";
import type { Page } from "./cdp";
import layoutlaws from "./layoutlaws";

interface ListPage {
  readonly name: string;
  readonly base: string;
  readonly hash: string;
  readonly rows: string;
  readonly title: string;
  /** What the test world needs before the page holds rows of this kind. */
  readonly world: (page: Page) => Promise<void>;
}

const asIs = async (): Promise<void> => {};

const CONVERSATIONS: ListPage = { name: "Conversations", base: WRITE_BASE, hash: "#/conversations", rows: ".chatsections .prosopon-pile > li", title: ".prosopon-item-title", world: (page) => longRow(page) };

const PAGES: readonly ListPage[] = [
  { name: "Todos", base: BASE, hash: "#/", rows: ROWS, title: ".rowtitle", world: asIs },
  { name: "Todos of a store that prices", base: required("E2E_BASE_PLANNED"), hash: "#/", rows: ROWS, title: ".rowtitle", world: asIs },
  { name: "Inbox", base: PROPOSED_BASE, hash: "#/inbox", rows: ".proposal", title: ".proposalact", world: asIs },
  { name: "Inbox of a writer", base: WRITE_BASE, hash: "#/inbox", rows: ".proposal", title: ".proposalact", world: asIs },
  { name: "Secretary", base: PROPOSED_BASE, hash: "#/secretary", rows: ".streamround", title: ".streammeta a, .streamtitle a", world: asIs },
  { name: "Secretary with topics", base: WRITE_BASE, hash: "#/secretary", rows: ".streamround", title: ".streammeta a, .streamtitle a", world: topicRounds },
  CONVERSATIONS,
  {
    name: "Memory",
    base: WRITE_BASE,
    hash: "#/secretary/memory",
    rows: ".memoryfacts li",
    title: ".prosopon-item-title",
    world: async (page) => {
      await converse(page, WRITE_BASE, "remember my accountant and my answers", "Layout memory");
      await page.waitFor(`document.querySelectorAll(".receipt").length === 2`, { timeout: 20000 });
    },
  },
  { name: "Mail", base: BASE, hash: "#/mail?q=*", rows: ".maillist li", title: ".prosopon-item-title", world: asIs },
  { name: "Briefings", base: PROPOSED_BASE, hash: "#/briefings", rows: ".prosopon-pile > li", title: ".prosopon-item-title", world: asIs },
  { name: "Settings", base: WRITE_BASE, hash: "#/settings", rows: ".settingsline", title: "h3", world: asIs },
  { name: "Typst", base: BASE, hash: "#/typst", rows: ".trow", title: ".ttitle", world: asIs },
  {
    name: "Inbox with a long token, its details open",
    base: WRITE_BASE,
    hash: "#/inbox",
    rows: ".proposal",
    title: ".proposalact",
    world: async (page: Page): Promise<void> => {
      const id = await longDigestCard(page);
      await page.navigate(`${WRITE_BASE}/#/inbox`);
      const fold = `.inboxpage .proposal[data-conversation="${id}"] .proposaldetails .prosopon-fold`;
      await page.waitFor(`document.querySelector('${fold}') !== null`, { timeout: 15000 });
      await tapped(page, fold);
      await page.waitFor(`document.querySelector('${fold}').getAttribute("aria-expanded") === "true"`, { timeout: 4000 });
    },
  },
];

/** The rows once two measures of them, 300 ms apart, are the same, or the last measure after 20 s. */
const settled = async (page: Page, p: ListPage): Promise<layoutlaws.Row[]> => {
  const measure = `(${layoutlaws.measure.toString()})(${JSON.stringify(p.rows)}, ${JSON.stringify(p.title)})`;
  const deadline = Date.now() + 20000;
  let last = "";
  for (;;) {
    const rows = await page.evaluate<layoutlaws.Row[]>(measure);
    const now = JSON.stringify(rows);
    if ((rows.length > 0 && now === last) || Date.now() > deadline) return rows;
    last = now;
    await new Promise((done) => setTimeout(done, 300));
  }
};

const app = await suite("layout", PHONE);

app.scene("every list page keeps its titles whole, its text inside its rows and its rows in the model's order", async () => {
  const broken: string[] = [];
  for (const p of PAGES) {
    await p.world(app.page);
    await app.page.navigate(`${p.base}/${p.hash}`);
    await app.page.waitFor(`document.querySelector("#view .pagetitle") !== null && document.querySelector("#view .pagewaiting") === null`, { timeout: 20000 });
    const rows = await settled(app.page, p);
    if (rows.length === 0) broken.push(`${p.name}: no row is drawn as ${p.rows}`);
    broken.push(...layoutlaws.broken(rows).map((b) => `${p.name}, ${b.row}: law ${b.law}: ${b.said}`));
  }
  assert.deepEqual(broken, []);
});

app.scene("a conversation's row stays as tall as any other, whatever its words, and no list is wider than its window", async () => {
  await longRow(app.page);
  const broken: string[] = [];
  for (const size of [PHONE, WIDE]) {
    await app.resize(size);
    await app.page.navigate(`${WRITE_BASE}/#/conversations`);
    const rows = await settled(app.page, CONVERSATIONS);
    broken.push(...layoutlaws.broken(rows).map((b) => `${size[0]} px, ${b.row}: law ${b.law}: ${b.said}`));
    const [long, short, over] = await app.page.evaluate<[number, number, number]>(`(() => {
      const rows = [...document.querySelectorAll(".chatsections .prosopon-pile > li")];
      const tall = (title) => rows.find((r) => r.querySelector(".prosopon-item-title").textContent === title).getBoundingClientRect().height;
      return [tall(${JSON.stringify(LONG_ROW)}), tall(${JSON.stringify(SHORT_ROW)}), document.documentElement.scrollWidth - document.documentElement.clientWidth];
    })()`);
    if (Math.abs(long - short) > 1) broken.push(`${size[0]} px: the long row is ${long} tall and the short one ${short}`);
    if (over > 0) broken.push(`${size[0]} px: the page is ${over} px wider than its window`);
  }
  await app.resize(PHONE);
  assert.deepEqual(broken, []);
});
