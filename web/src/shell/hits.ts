import type { ConversationRow } from "../wire/generated/wire";
import type { MailRow } from "../wire/generated/wire";
import type { Route } from "../wire/generated/pages";

export type HitKind = "destination" | "command" | "todo" | "message" | "conversation";

/** `search` is what `match.ts` ranks against; `title`/`subtitle` are what a row draws. */
export interface Hit {
  readonly kind: HitKind;
  readonly search: string;
  readonly title: string;
  readonly subtitle?: string;
  readonly route: Route;
}

/** The sender tells same-subject messages apart. */
export function hitOfMail(row: MailRow): Hit {
  return {
    kind: "message",
    search: `${row.subject} ${row.sender}`,
    title: row.subject,
    subtitle: row.sender,
    route: { type: "message", id: row.id },
  };
}

/** A row whose words have not landed has no title to match, so it is no hit until they do. */
export function hitOfConversation(row: ConversationRow): Hit[] {
  if (row.words.held !== "read") return [];
  return [
    {
      kind: "conversation",
      search: row.words.title,
      title: row.words.title,
      subtitle: row.turns === 1 ? "1 turn" : `${row.turns} turns`,
      route: { type: "conversation", id: row.id, refs: [], focus: false, at: null },
    },
  ];
}

/** One letter matches almost everything, so a query under two characters asks no server. */
export function needsAsync(query: string): boolean {
  return query.trim().length >= 2;
}
