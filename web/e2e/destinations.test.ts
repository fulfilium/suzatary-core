// Home's applications (`app/pages/src/destination.rs`) reaching the pages they name, and the two picks of this tab in Settings.

import assert from "node:assert/strict";

import { HERE, BASE, DESKTOP, FIND, HOME, PHONE, fromHome, shownTodos, suite, switchChain, ADD_SHEET, ROWS } from "./harness";

const app = await suite("destinations");

// The applications Home marks as having a page on the screen or behind it.
const open = `[...document.querySelectorAll("#bar .prosopon-home-head[data-open] .prosopon-home-words")].map((n) => n.textContent)`;
const places = ["Todos", "Inbox", "Secretary", "Briefing", "Mail", "Calendar", "Settings", "About"];

app.scene("Home names every application, each opens its page, and on a phone it stands over the page until then", async () => {
  for (const size of [PHONE, DESKTOP]) {
    await app.resize(size);
    await app.open(BASE);
    await app.page.waitFor(`document.querySelector("#bar .prosopon-home-head") !== null`);
    const heads = await app.page.evaluate<[string, string][]>(`[...document.querySelectorAll("#bar .prosopon-home-head")].map((a) => [a.querySelector(".prosopon-home-words").textContent, a.getAttribute("href")])`);
    assert.deepEqual(heads.map(([name]) => name), places);
    for (const [name, href] of heads) {
      await fromHome(app.page, href);
      await app.page.waitFor(`document.querySelector("#bar [data-over]") === null && ${open}.includes(${JSON.stringify(name)}) && document.querySelector("#view .pagetitle, #view h1") !== null`, { timeout: 20000 });
      assert.notEqual(await app.page.evaluate<string>(`document.querySelector("#view .pagetitle, #view h1").textContent`), "No such page", `${name} at ${href} is not routed`);
    }
  }
  await app.resize(PHONE);
});

app.scene("the chain picker opens the OTHER chain's list, not the same list under a new name", async () => {
  await app.open(BASE);
  const life = await shownTodos(app.page);
  assert.ok(life.length > 0, "the first chain has todos");

  await switchChain(app.page, "suzatary");
  assert.equal(await app.page.evaluate<string>(HERE), "#/", "a pick moves the chain, not the page");
  // The note, not a count of zero cards: a list that has not drawn yet also has none.
  await app.page.waitFor(`document.querySelector(".todospane .empty:not([hidden])") !== null`);
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll("${ROWS}").length`), 0);

  // The fixture's second chain holds one resolved todo, so nothing in it is open.
  const said = await app.page.evaluate<string>(`document.querySelector(".todospane .empty:not([hidden])").textContent`);
  assert.match(said, /Nothing to do now/, `the empty note should name the reason this list is empty: ${said}`);
  assert.equal(said.includes("filter"), false, "nobody narrowed a filter; do not tell them to widen one");

  const title = `document.querySelector("#view .pagetitle")?.textContent`;
  await app.page.waitFor(`${title} === "suzatary"`);
  await app.page.reload();
  await app.page.waitFor(`${title} === "suzatary"`);
  await switchChain(app.page, "life");
  await app.page.waitFor(`${title} === "Todos"`);
});

app.scene("a page whose code arrives after the next tap is never drawn over it", async () => {
  // A fresh document, so the Rust pages' module is fetched again, and held.
  const release = await app.page.holdRequests(["views_bg.wasm"]);
  const fresh = `${BASE}/?fresh=${Date.now()}`;
  await app.page.navigate(`${fresh}#/briefings`);
  await app.page.untilHeld();
  await app.page.navigate(`${fresh}#/`);
  // The list is a Rust page too, so both wait on the module: every title drawn from the tap on is recorded.
  await app.page.evaluate(`(() => {
    const titles = (window.__titles = []);
    const view = document.getElementById("view");
    // From each record's added nodes, since one callback can hear two draws.
    new MutationObserver((records) => {
      for (const r of records)
        for (const n of r.addedNodes)
          if (n instanceof Element) for (const t of [n, ...n.querySelectorAll(".pagetitle")]) if (t.matches(".pagetitle")) titles.push(t.textContent ?? "");
    }).observe(view, { subtree: true, childList: true });
  })()`);
  await release();
  await app.page.waitFor(`performance.getEntriesByName("views:load").length > 0`);
  await app.page.waitFor(`document.querySelector("#view .pagetitle")?.textContent === "Todos"`);
  // The page waiting on the module draws, or is dropped, in the microtasks after it loads: a task later, either is done.
  await app.page.evaluate(`new Promise((done) => setTimeout(done, 0))`);
  assert.equal(await app.page.evaluate<string>(`document.querySelector("#view .pagetitle")?.textContent ?? ""`), "Todos");
  const drawn = await app.page.evaluate<string[]>(`window.__titles`);
  assert.ok(!drawn.includes("Briefings"), `the page tapped away from was never drawn: ${JSON.stringify(drawn)}`);
});

app.scene("an address nothing is routed at says so, names the address, and leads back to the list", async () => {
  await app.open(BASE);
  await app.page.navigate(`${BASE}/#/nowhere/at-all`);
  await app.page.waitFor(`document.querySelector("#view .unknownpage .pagetitle")?.textContent === "No such page"`);
  assert.equal(await app.page.evaluate<string>(`document.querySelector("#view .unknownpage .told").textContent`), "Nothing is routed at #/nowhere/at-all.");
  await app.page.click("#view .unknownpage a[href]");
  await app.page.waitFor(`document.querySelector("#view .pagetitle")?.textContent === "Todos"`);
});

// The URL `MainActivity.targetOf` hands the WebView for a share. Its hash goes back to the list's, so sharing the same
// link again is a hash change.
app.scene("a shared link opens the list with the sheet prefilled, once", async () => {
  // The share hashes are hash changes, not navigations: consuming one rewrites the URL `navigate` waits for.
  await app.open(BASE);
  await app.page.evaluate(`window.location.hash = "#/add"`);
  await app.page.waitFor(`${HERE} === "#/" && document.querySelector("#view .pagetitle") !== null`);
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector("#view .pagetitle").textContent`),
    "Todos",
    "#/add is routed — an unrouted hash lands on No such page quietly",
  );
  assert.equal(await app.page.evaluate<boolean>(`document.querySelector("${ADD_SHEET}") !== null`), false);

  const shared = "#/add?text=https%3A%2F%2Fexample.test%2Ffpl%3Fv%3D2&title=The%20FPL%20paper";
  const share = async (): Promise<void> => {
    await app.page.evaluate(`window.location.hash = ${JSON.stringify(shared)}`);
    await app.page.waitFor(`document.querySelector("${ADD_SHEET}") !== null`, { timeout: 8000 });
  };

  await share();
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector(".prosopon-sourcefield-text").value`),
    "The FPL paper\nhttps://example.test/fpl?v=2",
    "the two shared fields, composed by draft.sharedBody and nothing else",
  );
  assert.equal(
    await app.page.evaluate<string>(HERE),
    "#/",
    "the share is consumed: the hash goes back to the list's",
  );

  await app.page.evaluate(`document.querySelector(".prosopon-scrim").click()`);
  await app.page.waitFor(`document.querySelector("${ADD_SHEET}") === null`);
  await share();
  assert.equal(
    await app.page.evaluate<string>(`document.querySelector(".prosopon-sourcefield-text").value`),
    "The FPL paper\nhttps://example.test/fpl?v=2",
  );

  await app.page.evaluate(`document.querySelector(".prosopon-scrim").click()`);
});

const pickTheme = async (label: string): Promise<void> => {
  await fromHome(app.page, "#/settings");
  const theme = `[aria-label="Theme"] [role=option]`;
  await app.page.waitFor(`document.querySelector('${theme}') !== null`);
  await app.page.clickText(theme, label);
  await app.page.waitFor(`document.querySelector('${theme}[aria-selected=true]')?.textContent === ${JSON.stringify(label)}`);
};

app.scene("the theme override wins over the machine, in both directions", async () => {
  await app.page.colorScheme("dark");
  await app.open(BASE);
  const ground = async (): Promise<string> =>
    app.page.evaluate<string>(`getComputedStyle(document.documentElement).backgroundColor`);
  const onDarkMachine = await ground();

  await pickTheme("Light");
  await app.page.waitFor(`document.documentElement.getAttribute("data-theme") === "light"`);
  const forcedLight = await ground();
  assert.notEqual(forcedLight, onDarkMachine, "an override that changes nothing is not an override");

  await app.page.reload();
  await app.page.waitFor(`document.documentElement.getAttribute("data-theme") === "light"`);
  assert.equal(await ground(), forcedLight);

  await pickTheme("System");
  await app.page.waitFor(`document.documentElement.getAttribute("data-theme") === null`);
  assert.equal(await ground(), onDarkMachine);

  await app.page.colorScheme(null);
});

app.scene("on a 360 px phone at 200 percent text the page is no wider than the screen, the line reaches its last verb, and Home names every application", async () => {
  await app.page.textSize(32);
  await app.resize([360, 740]);
  await app.open(BASE);
  await app.page.waitFor(`document.querySelector('${FIND}') !== null && document.querySelector("#bar .prosopon-home-head") !== null`);
  const inside = (selector: string): Promise<number> =>
    app.page.evaluate<number>(`(() => {
      const shown = [...document.querySelectorAll(${JSON.stringify(selector)})].filter((b) => b.getClientRects().length > 0).map((b) => b.getBoundingClientRect());
      return document.documentElement.scrollWidth <= 360 && shown.every((r) => r.left >= 0 && r.right <= 360) ? shown.length : -1;
    })()`);
  await app.page.evaluate(`document.querySelector('${FIND}').scrollIntoView({ inline: "end" })`);
  assert.equal(await inside(FIND), 1, "the line scrolls to its last verb, and the page does not");
  await app.page.click(HOME);
  await app.page.waitFor(`document.querySelector("#bar [data-over]") !== null`);
  assert.ok((await inside("#bar .prosopon-home-head")) >= places.length, "Home names every application");
  await app.page.textSize(16);
  await app.resize(PHONE);
});
