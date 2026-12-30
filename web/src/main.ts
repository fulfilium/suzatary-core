import { me, waitingCount } from "./wire/api";
import storesync from "./stores/storesync";
import app from "./app/app";
import time from "./app/time";
import chrome from "./shell/chrome";
import beacon from "./app/beacon";
import pushtoken from "./app/pushtoken";
import portal from "./app/portal";
import remote from "./stores/remote";
import inboxpage from "./stores/inboxpage";
import wipe from "./app/wipe";
import lease from "./app/lease";
import kv from "./app/kv";
import rendered from "./app/rendered";
import asked from "./app/asked";
import d from "./wire/decoder";
import stream from "./prosopon/stream";
import bfcache from "./app/bfcache";
import payload from "./wire/generated/payload";
import { remember } from "./app/chain";
import once from "./algebra/once";
import program from "./pages/program";
import { installPresence } from "./app/presence";
import { byId, el } from "./view/dom";
import focus from "./prosopon/focus";
import soon from "./prosopon/soon";
import { aside, toast } from "./view/toast";
import { installKeyboard } from "./shell/keyboard";
import sheet from "./shell/sheet";
import hosts from "./shell/hosts";
import nav from "./shell/nav";
import talk from "./chat/talk";
import tiles from "./prosopon/tiles";
import spec from "./shell/spec";
import pages from "./pages/table";
import width from "./shell/width";
import floor from "./prosopon/floor";
import names from "./prosopon/names";
import address from "./shell/address";
import tab from "./app/tab";
import site from "./app/site";
import registers from "./app/registers";
import device from "./app/device";
import newbuild from "./app/newbuild";
import stale from "./shell/stale";
import facts from "./shell/facts";
import readings from "./stores/readings";
import heads from "./prodrome/heads";
import { hearTheme, restoreTheme, theme } from "./app/theme";
import onscreen, { banner, store, wake } from "./app/store";
import type { DeskLeaf, DeskSay, Login, NavView, OutboxStepped, StreamLink, StripFacts, StripLeft, StripPress, StripThing, Talk, UnsentOutbox } from "./wire/generated/pages";
import type { MePayload, StoreName } from "./wire/generated/wire";
import type { BarLine } from "./wire/generated/core";
import { percent } from "./view/format";
import desk from "./shell/desk";
import { elsewhere, drawMissing, ensureFold, followFold, foldHeld, foldWhere, forgetChainReplica, refetchFold, resetChain, restoreChain, restoreFold, shellAsksAfter, heldWrites, readHeld, readUnsent, saidLate, watchHeld, signingHere, owed, sync, unsent, watchOthers, watchReplica, watchUnsent } from "./stores/sync";
import signer from "./stores/signer";
import copies from "./stores/copies";
import http from "./wire/http";
import * as box from "./wire/box";
import clock from "./algebra/clock";
import ownerme from "./app/ownerme";
import page from "./shell/page";

// How this application speaks to its box, before anything asks it.
http.speak(box.dialect);

// The views module holds the desk, which reads the address: its load starts first, beside the stylesheets, and a load
// that fails is drawn by the first go.
const views = program.module();
views.catch(() => {});
// The address names its event for this application before the tiles listen for it.
address.named(site.manifest.name);
// Drawn before anything reads a host by its id.
await page.draw(import.meta.url);
floor.watch();

const presses = tab.cell(registers.presses);
// The talk about the page in view, as heard since the page was arrived at: none until the device read it.
let heard: { readonly about: string; readonly talk: Talk | null; readonly unhear: () => void } | null = null;
// The reference the page in view names itself by (`data-about` beside `data-for`): a message names its row's hash, whatever id its address used.
let named: { readonly at: string; readonly about: string } | null = null;
// What the rule for the secretary beside a page reads beside the address (`app/pages/src/dock.rs`).
const say = (): DeskSay => ({
  chrome: width.now(),
  chain: app.now().chain,
  presses: presses.get(),
  talk: heard === null || heard.talk === null ? null : { about: heard.about, talk: heard.talk },
  named,
});
// Whether the address the desk reads next was entered by a new entry of the history, rather than Back or Forward to it.
let entering = true;
let arrivedAt: string | null = null;
// The desk the host last arrived at an address with.
let current: desk.T | null = null;
const host = tiles.install(byId("view"), byId("layers"), spec.of(byId("view"), () => views, {
  behind: () => {
    const log = app.now().log;
    return log.entries[log.at - 1] ?? null;
  },
  say,
  moved: () => repaint(app.now()),
  arrived: (d) => {
    current = d;
    arrive(d.shown().here, d);
  },
  release: (key) => void hide(key),
}));
// What the host drew and the desk that drew it, once it has read an address.
const committed = () => {
  const pinned = host.pinned();
  return current === null || pinned === null ? null : { here: current.shown().here, pinned, desk: current };
};
// The secretary's say on the page in view, told to the desk between moves of the address.
const dock = () => host.settle(() => current?.said({ type: "Dock", dock: current.dock(current.shown().here.route, say()).dock }));

const sheets = sheet.sheets(host.request);

// The talk the say on the page in view reads, asked anew at each arrival and heard as it moves; only an answer that
// moves it tells the desk.
const listen = (arrived: boolean): void => {
  const asks = current === null ? null : current.dock(current.shown().here.route, say()).asks;
  if (!arrived && (heard?.about ?? null) === asks) return;
  heard?.unhear();
  heard = null;
  if (asks === null) return;
  const unhear = talk.listen(asks, (t) => {
    if (heard === null || heard.about !== asks || heard.talk === t) return;
    heard = { ...heard, talk: t };
    void dock();
  });
  heard = { about: asks, talk: null, unhear };
};
// The tabs stand at the foot only on a phone, so only there are they a thing of the foot.
const footed = (): void => {
  if (width.now() === "Phone") byId("tabbar").dataset.foot = "bar";
  else delete byId("tabbar").dataset.foot;
};
footed();
width.hear(() => {
  footed();
  listen(false);
  void dock();
});
// A page that names itself once its reading lands: the say and its talk are asked again about that name.
new MutationObserver(() => {
  const href = current?.shown().here.href ?? "";
  const e = byId("view").querySelector<HTMLElement>(`[data-about][data-for="${CSS.escape(href)}"]`);
  const now = e === null ? null : { at: href, about: e.dataset.about ?? "" };
  if (now?.about === named?.about && now?.at === named?.at) return;
  named = now;
  listen(false);
  void dock();
}).observe(byId("view"), { subtree: true, childList: true, attributes: true, attributeFilter: ["data-about", "data-for"] });

// In a window short enough for a keyboard to fill it (the media query of `style.css` that hides the bar), a press on Send
// leaves the focus in the composer, as a chat composer does, so the bar does not return between the press and its click.
const shortWindow = window.matchMedia("(max-width: 61.99rem) and (max-height: 36rem)");
document.addEventListener("mousedown", (e) => {
  if (shortWindow.matches && e.target instanceof Element && e.target.closest(".composesend") !== null) e.preventDefault();
});

// The keyboard goes to the secretary's region after a show and to the strip's after a hide, but only if no other
// press or move (a link followed meanwhile) began before that press's own move ended; it is called once the press has
// begun its move, and spent when that move ends.
let pressed = 0;
const focusAfter = async (to: "Secretary" | "Door"): Promise<void> => {
  const mine = ++pressed;
  const own = host.goes();
  await host.idle();
  // The strip hears the move in a task of its own, so its door is drawn by the task after.
  if (to === "Door") await new Promise<void>(soon.run);
  const c = committed();
  if (mine !== pressed || host.goes() !== own || c === null) return;
  const drawn = c.pinned.type === "Drawn";
  const target = to === "Secretary" ? (drawn ? document.querySelector<HTMLElement>("#view .panelbody") : null) : !drawn && c.desk.dock(c.here.route, say()).door.type === "Strip" ? byId("strip").querySelector<HTMLElement>(`.${names.of("topline-act")} button`) : null;
  target?.focus({ preventScroll: to === "Door" });
};

// Where the room holds the secretary only behind the page, a show is a new history entry; beside the page, none: the
// address names the secretary only where it has the focus.
const show = async (): Promise<void> => {
  await host.idle();
  const c = committed();
  const door = c === null ? null : c.desk.dock(c.here.route, say()).door;
  if (door === null || door.type === "None") return;
  presses.set(door.shows);
  listen(false);
  const p = await dock();
  if (p.type === "Behind") address.navigate({ type: "Push", url: p.to });
  await focusAfter("Secretary");
};

// Where the secretary has the focus, a hide goes to the page before it as a close goes (Back where that page is the
// entry before, else in its place), so Back never shows it again; unfocused beside the page, no entry.
const hide = async (key: number): Promise<void> => {
  await host.idle();
  const c = committed();
  if (c === null || c.pinned.type !== "Drawn" || c.pinned.key !== key) return;
  const leaf = c.pinned.leaf.route;
  if (leaf.type !== "aside") return;
  presses.set(c.desk.hidden(leaf.about, c.pinned.under.route, say()));
  listen(false);
  if (c.here.route.type !== "aside") await dock();
  else await address.close(c.pinned.without);
  await focusAfter("Door");
};

// The way back to the page a talk covers is a hide of the talk, so that page does not show it again. A press made while
// another page was on its way is for the page left, so it does nothing on the page that came.
const back = async (to: string): Promise<void> => {
  await host.idle();
  const c = committed();
  if (current?.shown().back?.to !== to) return;
  if (c !== null && c.pinned.type === "Drawn" && c.here.route.type === "aside" && c.pinned.without === to) return hide(c.pinned.key);
  address.back(to);
};

// The copies being read again from nothing, by the key a reading's row names it by (`stores/copies.ts`).
const resetting = new Set<string>();
const reset = async (copy: string): Promise<void> => {
  const named = storesync.named(copy);
  if (named === null || resetting.has(copy)) return;
  resetting.add(copy);
  repaint(app.now());
  try {
    if (named.type === "Chain") await resetChain(named.name, named.name === app.now().chain ? new Set(unsent().losses) : new Set());
    else await storesync.reset(named.name, toast);
  } catch {
    toast("The reset did not finish. Try again.");
  } finally {
    resetting.delete(copy);
    repaint(app.now());
  }
};

const pressedOn = (p: StripPress): void => {
  switch (p.type) {
    case "Back":
      return void back(p.to);
    case "Secretary":
      return void show();
    case "LetGo":
      return void storesync.letGoRow(p.held).catch(() => toast("This was not let go of. Try again."));
    case "LetGoWith":
    case "Reset":
      return void reset(p.copy);
    case "Reload":
      return builds.acts.reload();
    case "Dismiss":
      return builds.acts.dismiss();
  }
};
facts.presses(pressedOn);

const paint = chrome.painter({
  nav: (now, was) => nav.paint(byId("tabbar"), now, was, app.dispatch, sheets),
  stale: stale.install(byId("stale"), refetchFold),
});

// Only the newest navigation draws; a page loaded after a later one is dropped.
let latest = 0;

async function mount(a: app.App, fresh: boolean, heard: boolean, again: boolean, turn: number): Promise<void> {
  const view = byId("view");
  const made = await host.go(app.address(a), fresh, again);
  // No page drawn anew: the pages on screen took the move on themselves.
  if (turn !== latest || made.length === 0) return;
  // In its own task, since focusing the heading lays the page out; a page that took the focus keeps it, and so does the
  // strip's door a hide gave it.
  if (heard) setTimeout(() => (view.contains(document.activeElement) || byId("strip").contains(document.activeElement) ? undefined : focus.heading(made[made.length - 1] ?? view)), 0);
}

// A page whose code would not load is never drawn as the error (`newbuild.lost`); its Reload is a reload, as a browser
// may keep a module's failed load for the document's life.
function go(a: app.App, fresh: boolean, heard: boolean, again = false): void {
  const turn = ++latest;
  void mount(a, fresh, heard, again, turn).catch((error: unknown) => {
    if (turn !== latest) return;
    console.warn("the page did not load", error);
    void builds.lost().then((l) => {
      if (turn !== latest) return;
      host.failed(
        l.type === "Moved"
          ? el("p", { class: "problem" }, "Suzatary was updated: opening this page in the new version.")
          : el(
              "p",
              { class: "problem" },
              "This page could not be loaded. ",
              el("button", { type: "button", class: "retry", onclick: builds.acts.reload }, "Reload"),
            ),
      );
    });
  });
}

let events: stream.T | null = null;

const tipFrame = d.json(payload.TipFrame);

// One stream per chain: another chain's tip would refetch a fold nobody is looking at.
function connect(): void {
  events?.close();
  events = stream.open(stream.of(`${app.apiBase(app.now())}/events`), {
    // A reopened connection may have missed a deploy, or a login the box could not name.
    opened: () => {
      app.dispatch({ type: "Opened" });
      asked.reached();
      void sync().then(drawMissing).catch(() => {});
      void builds.check().catch(() => {});
      askWhoAndWhere();
    },
    frame: heardTip,
    // The live dot says the fold may be moving unheard.
    gaveUp: () => app.dispatch({ type: "GaveUp" }),
  });
}

function heardTip(data: string): void {
  const frame = tipFrame(data);
  const { chain, stream } = app.now();
  const was = stream.heads;
  if (frame.type !== "Val" || heads.same(heads.of(frame.v.heads), was)) return;
  const now = heads.of(frame.v.heads);
  app.dispatch({ type: "Heard", heads: now });
  const pulled = sync();
  if (was.length === 0) return;
  // A decision is a todo, so a move of the chain may move the badge.
  void refreshWaiting();
  // The box's answers are read of the chain that moved, whoever wrote: each is what says it holds a write of this tab.
  asked.moved();
  const reread = (): void => void pulled.then(followFold).catch(() => {});
  // This tab's own writes were answered in their own words; a move it cannot judge is read unsaid.
  void elsewhere(chain, was, now).then((news) => {
    // The box holds the writes now, so it can draw the texts this tab wrote.
    if (news.length === 0) return void pulled.then(drawMissing).catch(() => {});
    aside("updated with changes made elsewhere");
    reread();
  }, reread);
}

// The box's answer, or where it gave none the last answer this device heard: the box checks each write's signature when it
// takes it, so what this believes of the login decides only what the page offers, never what the box accepts.
function met(answer: MePayload): void {
  void views.then(viewsGlue => {
    const who = desk.ask<Login>(viewsGlue, { type: "Login", login: answer.login, actor: answer.actor });
    app.dispatch({ type: "Met", me: who, served: answer.chains, zone: { name: answer.zone } });
    remote.met({ root: answer.root, actor: app.actor(app.now()) });
    keyed();
  });
}

// Asked again on each reconnect and return, since a login believed from memory is no answer. An answer that refuses is `Unmet`; no answer at all is the last one heard, or `Unreached` where none was.
function askWhoAndWhere(): void {
  me().then(
    answer => {
      ownerme.remember(answer);
      met(answer);
    },
    (e: unknown) => {
      const heard = ownerme.recall();
      if (!http.unanswered(e)) app.dispatch({ type: "Unmet" });
      else if (heard === null) app.dispatch({ type: "Unreached" });
      else met(heard);
    },
  );
}

// Read after `/api/me` and every replica change, so a key that cannot sign is said before the first write.
function keyed(): void {
  if (app.now().who.type !== "Writes") return;
  const chain = app.now().chain;
  void signingHere("Shell")
    .then((s) => (app.now().chain === chain ? app.dispatch({ type: "Keyed", key: keyOf(s) }) : undefined))
    .catch(() => {});
}

const keyOf = (s: device.Signing): app.Key => {
  switch (s.type) {
    case "Unheard":
    case "Reads":
      return { type: "Unchecked" };
    case "Unsupported":
    case "Unreadable":
      return { type: "Unsupported", e: s.e };
    case "Keyed":
      return s.standing === "trusted" ? { type: "Trusted" } : s.standing === "revoked" ? { type: "Revoked" } : { type: "Untrusted" };
  }
};

// Counted on the box, so the tab holds no conversation for a badge. No badge beats a wrong one.
const refreshWaiting = once.shared(() =>
  waitingCount()
    .then((w) => app.dispatch({ type: "Waiting", waiting: w }))
    .catch(() => {}),
);

// A switch of chain drops and re-asks everything chain-shaped, in startup order.
function switched(): void {
  forgetChainReplica();
  restoreFold();
  connect();
  void restoreChain().then(() => sync());
  void refetchFold().catch(() => {});
  askWhoAndWhere();
}

// The chrome's rules are the views module's: nothing is painted before it has loaded, and its load repaints.
let glue: desk.Asks | null = null;
void views.then((viewsGlue) => {
  glue = viewsGlue;
  repaint(app.now());
  tell();
});
const streamOf = (l: app.Link): StreamLink => (l.type === "Named" ? { type: "Named", heads: [...l.heads] } : l);
const chromeOf = (g: desk.Asks, a: app.App): chrome.Chrome => ({
  nav: desk.ask<NavView>(g, {
    type: "Nav",
    bar: current?.shown().bar ?? { shown: [], more: [] },
    standing: {
      waiting: a.waiting?.count ?? 0,
      picks: a.served.length < 2 ? [] : a.served.map((name) => ({ name, here: name === a.chain })),
      open: a.more,
      theme: theme(),
    },
  }),
  stale: banner(streamOf(a.stream.link), a.zone),
});
// What the outbox last worded of the writes this device holds: none until it has been asked.
let unsentThings: readonly StripThing[] | null = null;
// The stores' copies on their way, as the worker last said them.
let lines: readonly BarLine[] = [];
const leftThings = (chain: string): StripLeft[] =>
  readings.left().notices.map((n): StripLeft => {
    if (n.type === "Told") return n;
    const drops = n.copy === copies.kept(copies.chain(chain)) ? unsent().losses.length : null;
    if (n.type === "Reset") return { type: "Unread", copy: n.copy, words: n.words, drops, reset: resetting.has(n.copy) ? "running" : "offered" };
    return { ...n, words: unsent().refused.find((r) => r.name === n.name)?.words ?? null, drops };
  });
const factsOf = (a: app.App, held: readonly StripThing[]): StripFacts => {
  const c = committed();
  const door = (): StripFacts["door"] => {
    if (c === null) return { type: "Empty" };
    if (c.pinned.type === "Drawn" && c.pinned.leaf.route.type === "aside") return { type: "Talk", about: c.pinned.leaf.route.about };
    return { type: c.desk.dock(c.here.route, say()).door.type === "Strip" ? "Secretary" : "Empty" };
  };
  return {
    place: app.address(a),
    back: current?.shown().back ?? null,
    door: door(),
    link: streamOf(a.stream.link),
    held: [...held],
    syncing: lines.map((l) => ({ of: l.of, words: l.type === "Syncing" ? `${l.said} · ${percent(l.done / l.needed)}` : l.said })),
    left: leftThings(a.chain),
    unsigning: app.unsigning(a),
    build: a.build,
  };
};
const repaint = (a: app.App): void => {
  if (glue === null) return;
  paint(chromeOf(glue, a));
  if (unsentThings !== null) facts.told(factsOf(a, unsentThings));
};

// The strip stands over every page and its host is there from the first paint; the bar of words, which the shell paints,
// moves into the strip's own place for it once that is drawn.
void program.mount("StripPage", {}, { box: () => byId("strip"), lane: "Shell", placed: host.over }).then((draw) => {
  draw(byId("strip"));
  byId("strip").querySelector(".tabslot")?.append(byId("tabbar"));
});

let drawn: app.App | null = null;

// The first reading of the owner's zone loads its rules, a long task on a phone, so it waits for an idle thread.
const idle = (f: () => void): void => void ("requestIdleCallback" in window ? requestIdleCallback(f, { timeout: 2000 }) : setTimeout(f, 1000));
// The shell's own reads wait until a page has drawn and the thread is idle.
shellAsksAfter(program.firstDrawn.then(() => new Promise<void>((done) => idle(done))));
// Before the desk has read the address no page waits on the fold, so it is the shell's to ask.
foldWhere(() => (current?.shown().here.fold === "Shown" ? "Page" : "Shell"));

// The desk read an address: a page arrived at hears its talk anew, and the secretary arrived at by a new entry of the
// history is asked for beside the page it is about; Back and Forward to it ask nothing. The box's fold, which carries
// what it rendered, is asked for beside a page's module, not after it (once per tab).
function arrive(here: DeskLeaf, desk: desk.T): void {
  address.read.dispatch(here.route);
  beacon.at(here.route);
  if (here.fold === "Shown") void ensureFold().catch(() => {});
  const arrived = arrivedAt !== here.href;
  arrivedAt = here.href;
  if (arrived && entering && here.route.type === "aside") presses.set(desk.went(here.route.about, presses.get()));
  entering = false;
  listen(arrived);
}

function draw(a: app.App): void {
  const was = drawn;
  drawn = a;
  entering = was === null || was.log.entries[a.log.at] !== a.log.entries[a.log.at];
  const moved = was !== null && was.chain !== a.chain;
  if (was === null || moved) remember(a.chain);
  if (moved) {
    switched();
    keyed();
  }
  repaint(a);
  if (was === null) {
    go(a, true, false);
    idle(() => void time.date(a.zone, time.now()));
  } else if (moved || app.address(was) !== app.address(a))
    go(a, moved, true, !moved && a.again);
  // The served chains land after the first paint, and the list is titled by them, wherever the list is drawn.
  else if (was.served.join(" ") !== a.served.join(" ")) {
    if (host.drawn().some((l) => pages.lists(l.route))) go(a, true, false, true);
    else host.forget((l) => pages.lists(l.route));
  }
}

// Before the rest of startup, so a failure in any of it reaches the box.
beacon.install();
rendered.hear((k) => beacon.tell("finding", `the box rendered ${k} twice, differently`));
const wiping = wipe.page({ ...wipe.browser, stuck: () => app.dispatch({ type: "Undeleted" }) });
// A request signed by this device's revoked key is answered with the wipe.
http.whenGone(wiping.gone);
// A wipe a reload cut short is finished before this load opens anything.
wiping.resume();
// A device that has not heard the box for `lease.DAYS` wipes the way a revoked one does, unless it holds a write the box
// has not taken: it is asked only once the lease has lapsed, and again whenever the page is shown.
const lapse = async (): Promise<void> => {
  const heard = lease.read(kv.local.get(lease.KEY));
  if (lease.lapsed(heard, Date.now()) && lease.wipes(heard, Date.now(), await owed())) wiping.gone();
};
void lapse();
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible") void lapse();
});
// This tab holds the same replica in memory and must not write it back.
window.addEventListener("storage", (e) => {
  if (e.key === wipe.MARK) wiping.heard();
});
// From the bfcache: a wipe marked, or one that ended while the page was cached.
window.addEventListener("pageshow", (e) => {
  if (e.persisted) void wiping.shown();
});
http.signWith(async () => {
  const held = await signer.held();
  return held.type === "Held" ? { key: held.key.public, sign: (name: string) => signer.sign(held.key, name) } : null;
});
// Kept once the replica holds the ask, which the box performs and answers whenever it is reached.
pushtoken.install(
  token => storesync.decide({ type: "Ask", ask: { type: "Register", platform: "android", token } }, time.moment(), 0),
  heard => app.hear(app.actor, heard),
);
// The device's report says what the phone app told, so the box can say why a phone gets no notifications.
const tellPhone = async (): Promise<void> => {
  const told = pushtoken.told.state();
  const app = await pushtoken.app(told, portal.shell());
  if (told === pushtoken.told.state()) await remote.ask({ type: "PhoneApp", app }, "Page");
};
pushtoken.told.subscribe(() => void tellPhone().catch(() => {}));
void tellPhone().catch(() => {});
installKeyboard(address.here, views, sheets);
hosts.layersOn();
tab.install();
// The grouping and the filter the Todos page once kept on this device: nothing reads them, so their keys go.
for (const gone of ["todos.by", "todos.filter"]) tab.cell(registers.kept, gone).set(null);
// The first route may pin another chain than the remembered one the replica was loaded with.
const loaded = app.now();
app.dispatch({ type: "Replace", to: address.install(host.request) });
address.settle();
if (app.now().chain !== loaded.chain) forgetChainReplica();
// Before the first route, so the first paint is the last fold seen, in the right colours.
restoreTheme();
restoreFold();
void restoreChain().then(() => sync());
askWhoAndWhere();
const heardStore = (name: StoreName): void => void ((name === "inbox" || name === "lines") && refreshWaiting());
let closeStores = storesync.listen(heardStore);
storesync.watchProgress((l) => {
  lines = l;
  repaint(app.now());
});
bfcache.across(window, {
  close: () => {
    closeStores();
    events?.close();
    events = null;
    host.destroy();
  },
  open: () => {
    closeStores = storesync.listen(heardStore);
    connect();
    go(app.now(), true, false, true);
  },
});
const builds = newbuild.install((line) => app.dispatch({ type: "Build", line }));
// A refused write or an answer this build cannot read: perhaps a newer build is served.
http.whenStale(() => void builds.check().catch(() => {}));
storesync.hearWorker({
  gone: () => wiping.gone(),
  stale: () => void builds.check().catch(() => {}),
  unloaded: (why) => beacon.tell("core", new Error(why)),
});
void device.persist().catch(() => {});
app.tab.subscribe(draw);
// These move without App, so each redraws the chrome.
store.subscribe(() => repaint(app.now()));
let told: UnsentOutbox = { since: {} };
let telling = 0;
// Every write the device holds that the box has not taken or has refused waits in one outbox, which words the strip's rows of them.
const tell = (): void => {
  if (glue === null) return;
  const held = heldWrites();
  const f = store.state();
  const named = new Set(held.flatMap((h) => (h.store.type === "Chain" ? [h.store.todo] : [])));
  const rows = onscreen.loaded(f) ? f.entries.filter((e) => named.has(e.todo)) : [];
  const { outbox, things, next, late } = desk.ask<OutboxStepped>(glue, { type: "Outbox", outbox: told, held: [...held], chain: app.now().chain, rows, now: Date.now() });
  told = outbox;
  saidLate(late);
  unsentThings = things;
  repaint(app.now());
  window.clearTimeout(telling);
  if (next.type === "At") telling = window.setTimeout(tell, Math.max(0, next.ms - Date.now()));
};
watchReplica(() => {
  repaint(app.now());
  keyed();
});
watchUnsent(() => repaint(app.now()));
watchHeld(tell);
store.subscribe(tell);
const kept = (): void => void Promise.all([readHeld(), readUnsent()]).catch(() => {});
storesync.watch(kept);
watchOthers(kept);
readings.watch(() => repaint(app.now()));
hearTheme(() => repaint(app.now()));
// The fold is read again when what it shows next moves (`wake`); a read that moved nothing waits longer each time.
const rearm = clock.pacer();
const arm = (n: clock.Next): void =>
  rearm(n, () => {
    const was = store.state();
    void foldHeld()
      .then((folded) => (folded ? undefined : refetchFold()))
      .catch(() => {})
      .finally(() => {
        if (store.state() === was) arm(clock.at(Date.now(), false));
      });
  });
store.subscribe(() => arm(wake(Date.now(), app.now().zone)));
// A timer counts only awake time, so it is armed again on waking; a store that did not open before sleep may open now,
// and a deploy may have been missed.
const woke = (): void => {
  if (document.visibilityState !== "visible") return;
  arm(wake(Date.now(), app.now().zone));
  keyed();
  void builds.check().catch(() => {});
  askWhoAndWhere();
};
document.addEventListener("visibilitychange", woke);
// The page's first show is its load, already asked.
window.addEventListener("pageshow", (e) => void (e.persisted ? woke() : undefined));
draw(app.now());
connect();
installPresence();
// A box out of reach or a store that will not open is said by the page that asks for its part.
inboxpage.open().catch(() => {});
// What is open here signs with the key it opened with.
signer.watch(builds.acts.reload);
// The loader brings the app in after the document's own load.
document.documentElement.dataset["started"] = "app";
