# One invented mailbox pulled over six runs: the backlog, mail that arrives, a folder the server
# renumbers under a new UIDVALIDITY, the junk sweep and a search of older mail. A search answers
# only what matches its keys, so the older search finds the one message that holds the word. Every
# name and address here is made up.
at = "2026-11-30T09:00:00Z"
servers = ["imap.example.test:993"]
credentials = { PLUGIN_IMAPMAILBOX_PASSWORD = "not-a-password" }

[[grants]]
name = "PLUGIN_IMAPMAILBOX_PASSWORD"
flow = "password"
purpose = ["read"]
server = "imap.example.test:993"

[mailbox]
user = "ada@example.test"
ask = { routine = "2026-11-24" }

[[mailbox.folders]]
name = "INBOX"
role = "inbox"
uidvalidity = 7
messages = [
  { uid = 1, date = "2026-11-24", raw = "From: bo@example.test\nTo: ada@example.test\nSubject: Rota\n\nAre you on the early shift?\n" },
  { uid = 2, date = "2026-11-25", raw = "From: bo@example.test\nTo: ada@example.test\nSubject: Re: Rota\n\nThen I will take the late one.\n" },
  { uid = 4, date = "2026-11-27", raw = "From: shop@example.test\nTo: ada@example.test\nSubject: Your order\n\nIt has shipped.\n" },
  { uid = 5, date = "2026-11-28", raw = "From: shop@example.test\nTo: ada@example.test\nSubject: Your invoice\n\nThe invoice is attached.\n" },
  { uid = 6, date = "2026-11-29", raw = "From: bo@example.test\nTo: ada@example.test\nSubject: Lunch\n\nNoon on Friday?\n" },
]

[[mailbox.folders]]
name = "Archive"
role = "kept"
uidvalidity = 3
messages = [
  { uid = 1, date = "2026-11-20", raw = "From: bo@example.test\nTo: ada@example.test\nSubject: Last month\n\nA note from before.\n" },
  { uid = 2, date = "2026-11-26", raw = "From: shop@example.test\nTo: ada@example.test\nSubject: Receipt\n\nThank you for your order.\n" },
]

[[mailbox.folders]]
name = "Junk"
role = "kept"
attributes = "\\Junk"
uidvalidity = 5
messages = [
  { uid = 1, date = "2026-11-26", raw = "From: win@example.test\nTo: ada@example.test\nSubject: You have won\n\nClaim your prize.\n" },
  { uid = 2, date = "2026-11-27", raw = "From: win@example.test\nTo: ada@example.test\nSubject: Last chance\n\nClaim your prize now.\n" },
  { uid = 3, date = "2026-11-28", raw = "From: win@example.test\nTo: ada@example.test\nSubject: Final notice\n\nClaim your prize today.\n" },
]

# The first pull takes every message from the day asked: the Archive's older one is left out.
[[steps]]
items = 6

# Mail arrives while the backlog is drained, and the next pull takes only it.
[[steps]]
items = 1

[[steps.arrivals]]
folder = "INBOX"
uid = 7
date = "2026-11-30"
raw = "From: bo@example.test\nTo: ada@example.test\nSubject: Friday\n\nFriday suits me.\n"

# The server renumbers the Archive under a new UIDVALIDITY: only it starts again.
[[steps]]
items = 1

[[steps.folders]]
name = "Archive"
uidvalidity = 4
messages = [{ uid = 1, date = "2026-11-26", raw = "From: shop@example.test\nTo: ada@example.test\nSubject: Receipt\n\nThank you for your order.\n" }]

# The junk sweep takes the junk folder, within the window, and leaves the cursor as it was.
[[steps]]
ask = "junk"
window = 50

# A search of older mail takes only what its key matches.
[[steps]]
ask = { older = [{ body = "invoice" }] }
items = 1
