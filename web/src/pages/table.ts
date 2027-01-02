// Every route's page by its tag; the router never switches on it.

import type { Draw } from "../view/page"
import type { Route } from "../wire/generated/pages"
import program from "./program"
import time from "../app/time"
import app from "../app/app"

export namespace pages {
  type Routes = { readonly [K in Route["type"]]: Extract<Route, { readonly type: K }> }
  type Table = { readonly [K in keyof Routes]: (s: Routes[K], at: program.Around) => Draw | Promise<Draw> }

  const table: Table = {
    // A share opens the list with its sheet up; the list reads the route itself (`Local::Route`).
    todos: (_, at) => list(at),
    add: (_, at) => list(at),
    inbox: (s, at) => program.mount("InboxPage", { open: s.open ?? "" }, at),
    todo: (s, at) => program.mount("TodoPage", { chain: app.now().chain, id: s.id }, at),
    typst: (_, at) => program.mount("TypstPage", { chain: app.now().chain }, at),
    mail: (s, at) => program.mount("MailPage", { query: s.query, account: s.account }, at),
    message: (s, at) => program.mount("MessagePage", { id: s.id, chain: app.now().chain }, at),
    thread: (s, at) => program.mount("ThreadPage", { id: s.id }, at),
    about: (_, at) => program.read("AboutPage", {}, at),
    settings: (s, at) => program.mount("SettingsPage", { at: s.at }, at),
    memory: (_, at) => program.mount("MemoryPage", {}, at),
    briefings: (_, at) => program.mount("BriefingsPage", {}, at),
    briefing: (s, at) => program.mount("BriefingPage", { date: s.date }, at),
    // "" is today, on the owner's clock.
    calendar: (s, at) => program.mount("CalendarPage", { from: s.date === "" ? time.date(app.now().zone) : s.date }, at),
    secretary: (s, at) => program.mount("SecretaryPage", { topics: [...s.topics] }, at),
    conversation: (s, at) =>
      program.mount("ConversationPage", { at: { type: "Page", id: s.id, focus: s.focus, at: s.at } }, at),
    conversations: (_, at) => program.mount("ConversationsPage", {}, at),
    talk: (s, at) => program.mount("ConversationPage", { at: { type: "Talk", about: s.about } }, at),
    unknown: (s, at) => program.mount("UnknownPage", { hash: s.hash }, at),
  }

  const list = (at: program.Around): Promise<Draw> => {
    const a = app.now()
    return program.mount("TodosPage", { chain: a.chain, served: [...a.served] }, at)
  }

  // The routes the list draws, its title among it (read from `served` when the page is made).
  export const lists = (r: Route): boolean => r.type === "todos" || r.type === "add"

  // The routes whose page hears the route itself move (`Local::Route`), so it is never made again for a new one.
  export const hears = (r: Route): boolean => lists(r) || r.type === "typst"

  export const load = <K extends Route["type"]>(s: Routes[K] & { readonly type: K }, at: program.Around): Draw | Promise<Draw> =>
    table[s.type](s, at)
}
export default pages
