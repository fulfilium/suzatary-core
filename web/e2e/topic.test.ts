/**
 * A rename at phone width is drawn at once and closes on the box's answer though the device is still taking its lines.
 * Its own file, so the conversations the box holds are only the ones its scenes made.
 */

import assert from "node:assert/strict";

import { atTheTerminal, PHONE, suite, WRITE_BASE, opened } from "./harness";

const app = await suite("topic");

app.scene("a rename is drawn at once while the lines are held back, and the box holds it once they go", async () => {
  await app.resize(PHONE);
  await app.page.attachWorkers();
  await app.page.navigate(`${WRITE_BASE}/#/secretary/default`);
  await app.page.waitFor(`document.querySelector(".pagetitle") !== null`, { timeout: 15000 });
  const id = await app.page.evaluate<string>(
    opened("The filing"),
  );
  await app.page.navigate(`${WRITE_BASE}/#/secretary/${id}`);
  await app.page.waitFor(`document.querySelector(".pagetitle")?.textContent === "The filing"`, { timeout: 15000 });

  const release = await app.page.holdRequests(["/api/stores/lines/"]);
  try {
    await app.page.click(".act-rename");
    await app.page.waitFor(`document.activeElement?.classList.contains("renamefield") === true`, { timeout: 8000 });
    await app.page.evaluate(`document.querySelector(".renamefield").value = "The zephyr filing"`);
    await app.page.press("Enter");
    await app.page.waitFor(`document.querySelector(".renamefield") === null && document.querySelector(".pagetitle")?.textContent === "The zephyr filing"`, { timeout: 8000 });
  } finally {
    await release();
  }
  // The line is handed over behind the drawing; the box holds it once the held requests go.
  const named = new RegExp(`^${id} {2}The zephyr filing `, "m");
  for (let tries = 0; !named.test(atTheTerminal(["secretary", "list"])); tries += 1) {
    assert.ok(tries < 50, "the box holds the new name");
    await new Promise((done) => setTimeout(done, 200));
  }
  await app.page.waitFor(`document.querySelector(".pagetitle")?.textContent === "The zephyr filing"`, { timeout: 15000 });
});
