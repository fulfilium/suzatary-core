// The core in its own thread: one module, the chains and the stores pulled and read here, and every question about
// them answered here (`questions.serve`), so a page change never waits on the core's reading of a chain or of the lines.

import { compile, instantiate } from "./core"
import linesync from "./linesync"
import questions from "./questions"
import report from "./report"
import signer from "./signer"
import http from "../wire/http"
import * as box from "../wire/box"
import lo from "../algebra/lo"

// The DOM's types name `self` a window; a dedicated worker's scope answers on the same port it listens on.
const scope: questions.Port<questions.Asked, questions.Out> = self
const say = (said: questions.Said): void => scope.postMessage({ said })

// The worker's reads are signed with the key the page minted, read afresh and never minted here; what the box answers a
// revoked key or an outdated build is the page's to act on.
http.speak(box.dialect);
http.signWith(async () => {
  const key = await signer.existing()
  return key === null ? null : { key: key.public, sign: (name: string) => signer.sign(key, name) }
})
http.whenGone(() => say({ type: "Gone" }))
http.whenStale(() => say({ type: "Stale" }))

linesync.ahead()

// A core that did not load fails every question, and is said once, so the page tells the box. The module is handed to the
// page once the verb the page's thread calls on it has run here: V8 compiles a function at its first call, into the module
// every thread shares, so the page's own first call compiles nothing as a page draws.
const module = compile()
const loaded = instantiate(module)
void lo.of(loaded.then(core => (core.local_decisions(core.locals_rehearsal()), module))).then(settled => scope.postMessage({ module: settled }))
// Held from before the core loads, since the page tells it as it boots.
const phone = report.phone()
const ready = loaded.then(core => questions.serve(core, say, decisions => report.start(report.live(decisions, phone)), phone.dispatch))
ready.catch((e: unknown) => say({ type: "Unloaded", why: lo.reason(e) }))
questions.listen(scope, ready)
