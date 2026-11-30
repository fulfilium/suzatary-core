// The names an older build wrote: its caches, its registers' keys and its address event. They come from the one name in the
// application's manifest, so a device that holds them is read by every later build.

import { test } from "node:test";
import assert from "node:assert/strict";

import site from "../src/app/site";
import ui from "../src/app/ui";
import kv from "../src/app/kv";
import registers from "../src/app/registers";
import address from "../src/shell/address";
import register from "../src/algebra/register";
import { memoryStore } from "./gen";

test("every cache an older build named is read as the cache it was", () => {
  assert.equal(site.cacheOf("b1"), "suzatary-shell-b1");
  assert.equal(site.CONTENT, "suzatary-content");
  assert.equal(site.HEARD, "suzatary-current");
  assert.deepEqual(
    ["suzatary-shell-b1", "suzatary-content", "suzatary-current", "suzatary-other"].map(site.cache),
    [{ type: "Build", id: "b1" }, { type: "Content" }, { type: "Heard" }, { type: "Foreign" }],
  );
});

test("a register an older build kept is read under the prefix this build derives, and written back under it", () => {
  const m = memoryStore();
  m.setItem("suzatary.ui.theme/", JSON.stringify(register.write(register.EMPTY, "old", "dark")));
  const tab = ui.over(`${site.manifest.name}.ui.`, kv.over(() => m), "tab");
  assert.equal(tab.cell(registers.theme).get(), "dark");
  tab.cell(registers.theme).set("light");
  assert.deepEqual(m.keys(), ["suzatary.ui.theme/"]);
});

test("an open an older build's card asked for is heard, and the event is named for the application", () => {
  address.named(site.manifest.name);
  const on = new EventTarget();
  const heard: string[] = [];
  address.hearOpens(on, href => heard.push(href));
  on.dispatchEvent(new CustomEvent<string>("suzatary:open", { cancelable: true, detail: "#/todos" }));
  assert.deepEqual(heard, ["#/todos"]);
});
