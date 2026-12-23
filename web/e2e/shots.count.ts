// How many gallery scenes $SUZATARY_E2E_SCENES holds: web-e2e.sh starts no more shards than that.

import { GALLERY } from "./shots.scenes";

const pattern = new RegExp(process.env["SUZATARY_E2E_SCENES"] ?? "");
console.log(GALLERY.filter((scene) => pattern.test(`shots: ${scene.name}`)).length);
