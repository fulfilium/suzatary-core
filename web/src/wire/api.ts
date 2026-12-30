// Every route the box answers, named once with its method and decoder.

import app from "../app/app";
import asked from "../app/asked";
import type { AboutPayload, BlockRender, DrawnPayload, MePayload, MemoryPayload, SealTo, SubjectsPayload, WaitingPayload } from "./generated/wire";
import http from "./http";
import type heldvalue from "../view/heldvalue";
import payload from "./generated/payload";
import { sha256Hex } from "../prodrome/hash";

// Every ordinary page asks about the chain it is on.
const onChain = (route: string): string => `${app.apiBase(app.now())}/${route}`;

/** `actor: null` is a viewer, who gets no act buttons. */
export const me = (): Promise<MePayload> => http.get(onChain("me"), payload.MePayload);

export const about = (): Promise<AboutPayload> => http.get("/api/about", payload.AboutPayload);

/** The HTML the box draws for the texts of `chain` named `names`, as the fold names them; one it will not draw is absent. */
export const fragments = async (chain: string, names: readonly string[]): Promise<readonly (readonly [string, string])[]> => {
  // The route takes each name's second word, ascending with none twice, and at most 64 of them.
  const hashes = [...new Set(names.map(n => n.slice(n.indexOf(" ") + 1)))].sort();
  const asked = Array.from({ length: Math.ceil(hashes.length / 64) }, (_, i) => hashes.slice(i * 64, i * 64 + 64));
  const answers = await Promise.all(asked.map(some =>
    http.get(`/api/${encodeURIComponent(chain)}/fragments?hashes=${some.join(",")}`, payload.FragmentsPayload)));
  return answers.flatMap(a => a.fragments);
};



export const waitingCount = (): Promise<WaitingPayload> => http.get("/api/waiting", payload.WaitingPayload);

// Not under `app.apiBase`: a conversation reads every chain and the mail, so it is no chain's.

const conversationPath = (id: string, rest = ""): string =>
  `/api/secretary/conversations/${encodeURIComponent(id)}${rest}`;
const proposalPath = (id: string, index: number, verb: string): string =>
  conversationPath(id, `/proposals/${index}/${verb}`);

type Asked = { readonly id: string; readonly indices: readonly number[] };
/** HTTP/2 refuses a request whose headers pass 16 KB, so a longer list goes as several requests. */
const ADDRESS_ROOM = 8000;
const pieces = (named: readonly string[]): readonly string[] =>
  named.reduce<string[]>((out, name) => {
    const last = out.at(-1);
    if (last !== undefined && last.length + name.length < ADDRESS_ROOM) out[out.length - 1] = `${last},${name}`;
    else out.push(name);
    return out;
  }, []);
const drawnOf = asked.together((of: readonly Asked[]) => {
  const named = of.map(a => `${encodeURIComponent(a.id)}:${a.indices.join(".")}`);
  return Promise.all(pieces(named).map(list => http.get(`/api/secretary/drawn?of=${list}`, payload.DrawnList)))
    .then(lists => lists.flatMap(list => list.answers));
});

/** Drawn and priced by the box, since no replica in the tab holds the todo chains whole. The conversations asked in one turn of the
 * event loop go together. One the box refuses inside its answer fails alone; a request that fails fails all asked with it. */
export const drawnProposals = async (id: string, indices: readonly number[]): Promise<DrawnPayload> => {
  const answer = await drawnOf({ id, indices });
  if (answer.type === "Refused") throw new http.ApiError(answer.message, answer.status);
  return answer.cards;
};

/** Named by its sha, never by its text, so the box renders only what the model wrote. */
const block = (id: string, sha: string): Promise<BlockRender> =>
  http.get(conversationPath(id, `/blocks/${encodeURIComponent(sha)}`), payload.BlockRender);

export const blockBySource = async (id: string, source: string): Promise<BlockRender> =>
  block(id, await sha256Hex(source));

/** The one-time key that a card taking a value is answered under, which the box draws on the first ask. */
export const cardKey = (id: string, index: number): Promise<SealTo> =>
  http.get(proposalPath(id, index, "key"), payload.SealTo);

/** The subject of each mail or thread named by its reference text, in order; `null` where the box holds none. */
export const subjectsOf = (names: readonly string[]): Promise<SubjectsPayload> =>
  http.get(`/api/mail/subjects?of=${names.map(encodeURIComponent).join(",")}`, payload.SubjectsPayload);

export const getMemory = (): Promise<MemoryPayload> => http.get("/api/secretary/memory", payload.MemoryPayload);

/** `conversation` is `null` on a mail page; answered once and kept nowhere. */
export const revealHeld = (conversation: string | null): heldvalue.Reveal => (handle) =>
  http.get(`/api/held/reveal?handle=${encodeURIComponent(handle)}${conversation === null ? "" : `&conversation=${encodeURIComponent(conversation)}`}`, payload.RevealPayload, http.WALL, "Never").then((p): heldvalue.Opened => {
    switch (p.type) {
      case "Shown":
      case "File":
        return p;
      case "Gone":
      case "NotKept":
        return { type: "Gone" };
    }
  }).catch((e: unknown): heldvalue.Opened => {
    if (e instanceof http.ApiError && e.status === 403) return { type: "Refused", why: e.message };
    throw e;
  });
