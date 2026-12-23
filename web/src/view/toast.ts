// The box in `index.html` the notice is drawn in. The notice itself is the framework's (`prosopon/toast.ts`): it
// stands where its layer puts it, and `components.css` draws it.
import notices from "../prosopon/toast";
import { byId } from "./dom";
import time from "../app/time";

const host = notices.host({ box: () => byId("toast"), now: time.now, changed: () => {} });

/** The answer to what the person just did, in the tile `within` when it came from one. */
export const toast = host.act;

/** What moved without the person. */
export const aside = host.aside;
