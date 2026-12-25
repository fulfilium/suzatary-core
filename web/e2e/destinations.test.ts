// The bar's slots and the More sheet (`app/pages/src/destination.rs`) reaching the pages they name.

import assert from "node:assert/strict";

import { BASE, DESKTOP, PHONE, shownTodos, suite, switchChain, ADD_SHEET, ROWS } from "./harness";

const app = await suite("destinations");

const barLabels = async (): Promise<string[]> =>
  app.page.evaluate<string[]>(
    `[...document.querySelectorAll(".tabbar > .tab")].map((tab) => tab.querySelector(".tablabel")?.textContent ?? "")`,
  );

app.scene("every slot in the bar opens a page the router knows", async () => {
  await app.open(BASE);
  for (const [label, hash] of [
    ["Todos", "#/"],
    ["Inbox", "#/inbox"],
    ["Secretary", "#/secretary/default"],
    ["Briefing", "#/briefings/today"],
  ] as const) {
    await app.page.navigate(`${BASE}/${hash}`);
    await app.page.waitFor(`document.querySelector("#view .pagetitle, #view h1") !== null`);
    const title = await app.page.evaluate<string>(
      `document.querySelector("#view .pagetitle, #view h1").textContent`,
    );
    assert.notEqual(title, "No such page", `${label} at ${hash} is not routed`);
    const lit = await app.page.evaluate<string>(
      `document.querySelector('.tabbar .tab.active .tablabel')?.textContent ?? ""`,
    );
    assert.equal(lit, label, `${hash} should light ${label}`);
  }
});

app.scene("the chain picker opens the OTHER chain's list, not the same list under a new name", async () => {
  await app.open(BASE);
  const life = await shownTodos(app.page);
  assert.ok(life.length > 0, "the first chain has todos");

  await switchChain(app.page, "suzatary");
  assert.equal(await app.page.evaluate<string>(`window.location.hash`), "#/", "a pick moves the chain, not the page");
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
  assert.equal(await app.page.evaluate<string>(`document.querySelector("#view .unknownpage .legend").textContent`), "Nothing is routed at #/nowhere/at-all.");
  await app.page.click("#view .unknownpage a[href]");
  await app.page.waitFor(`document.querySelector("#view .pagetitle")?.textContent === "Todos"`);
});

const openMore = async (): Promise<void> => {
  await app.page.waitFor(`[...document.querySelectorAll(".tabbar .tab")].some((tab) => tab.textContent?.includes("More"))`);
  await app.page.evaluate(
    `[...document.querySelectorAll(".tabbar .tab")].find((tab) => tab.textContent?.includes("More"))?.click()`,
  );
  await app.page.waitFor(`document.querySelector("#moresheet") !== null`);
};

const places = ["Todos", "Inbox", "Secretary", "Briefing", "Mail", "Calendar", "Settings", "About"];

// The bar is the root's crumb row: it shows as many destinations as the room holds, and More holds the rest.
app.scene("at 62rem all eight words sit across the top, and on a phone More holds the last four", async () => {
  await app.resize(DESKTOP);
  await app.open(BASE);
  assert.deepEqual(await barLabels(), [...places, "More"]);
  const bar = await app.page.evaluate<{ top: number; position: string }>(
    `(() => { const bar = document.querySelector("header .tabbar"); return { top: bar.getBoundingClientRect().top, position: getComputedStyle(bar).position }; })()`,
  );
  assert.ok(bar.top < 80, `the bar is at the top of a wide screen, not its foot (top ${bar.top})`);
  assert.notEqual(bar.position, "fixed");
  await openMore();
  assert.equal(await app.page.evaluate<number>(`document.querySelectorAll("#moresheet .morelink").length`), 0, "nothing is left for the sheet's places");
  await app.page.evaluate(`document.querySelector("#moresheet > .prosopon-scrim").click()`);
  await app.page.waitFor(`document.querySelector("#moresheet") === null`);
  await app.resize(PHONE);
  assert.deepEqual(await barLabels(), [...places.slice(0, 4), "More"]);
  await openMore();
  const rest = await app.page.evaluate<string[]>(
    `[...document.querySelectorAll("#moresheet .morelink .tablabel")].map((n) => n.textContent)`,
  );
  assert.deepEqual(rest, places.slice(4));
  await app.page.evaluate(`document.querySelector("#moresheet > .prosopon-scrim").click()`);
  await app.page.waitFor(`document.querySelector("#moresheet") === null`);
});

// The URL `MainActivity.targetOf` hands the WebView for a share. Its hash goes back to the list's, so sharing the same
// link again is a hash change.
app.scene("a shared link opens the list with the sheet prefilled, once", async () => {
  // The share hashes are hash changes, not navigations: consuming one rewrites the URL `navigate` waits for.
  await app.open(BASE);
  await app.page.navigate(`${BASE}/#/add`);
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
    await app.page.evaluate<string>(`document.querySelector(".tabbar .tab.active .tablabel")?.textContent ?? ""`),
    "Todos",
    "a share lights the list it lands on, not nothing",
  );
  assert.equal(
    await app.page.evaluate<string>(`window.location.hash`),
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
  await openMore();
  await app.page.clickText("#moresheet .themerow [role=radio]", label);
  await app.page.waitFor(`document.querySelector("#moresheet .themerow [aria-checked=true]")?.textContent === ${JSON.stringify(label)}`);
  await app.page.evaluate(`document.querySelector("#moresheet > .prosopon-scrim").click()`);
  await app.page.waitFor(`document.querySelector("#moresheet") === null`);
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

app.scene("on a 360 px phone at 200 percent text the bar words do not overlap, More is on the screen and no place is lost", async () => {
  await app.page.textSize(32);
  await app.resize([360, 740]);
  await app.open(BASE);
  const boxes = await app.page.evaluate<{ label: string; left: number; right: number }[]>(
    `[...document.querySelectorAll(".tabbar > .tab")].map((tab) => { const r = tab.getBoundingClientRect(); return { label: tab.querySelector(".tablabel").textContent, left: r.left, right: r.right }; })`,
  );
  const words = boxes.map((b) => b.label);
  assert.equal(words.at(-1), "More");
  for (const b of boxes) assert.ok(b.left >= 0 && b.right <= 360, `${b.label} is inside the 360 px screen (${b.left} to ${b.right})`);
  boxes.reduce<{ label: string; right: number } | null>((before, b) => {
    if (before !== null) assert.ok(before.right <= b.left, `${before.label} ends before ${b.label} begins`);
    return b;
  }, null);
  await openMore();
  const held = await app.page.evaluate<string[]>(
    `[...document.querySelectorAll("#moresheet .morelink .tablabel")].map((n) => n.textContent)`,
  );
  assert.deepEqual([...words.slice(0, -1), ...held].sort(), [...places].sort(), "the bar and the sheet together name every place");
  await app.page.textSize(16);
  await app.resize(PHONE);
});
