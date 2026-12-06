# One invented mailbox followed through its history: caught up at id 150, then a page that adds
# four messages in three records, then caught up again at 200. A plugin's window is its own
# constant, and the contract carries none, so `window` here bounds what a run answers; a bundle
# built with a small window says it, and the world shows the page being taken in parts. Every name
# and address here is made up.
at = "2026-11-30T09:00:00Z"
origins = ["https://oauth2.googleapis.com"]
headers = ["Accept"]

[[reach]]
origin = "https://gmail.googleapis.com"
paths = ["/gmail/v1/users/me/"]

[[grants]]
name = "PLUGIN_GMAIL_GOOGLE"
purpose = ["read"]
parts = ["mail"]
origin = "https://gmail.googleapis.com"
paths = ["/gmail/v1/users/me/"]

[grants.flow]
kind = "auth-code"
authorize = "https://accounts.google.com/o/oauth2/v2/auth"
token = "https://oauth2.googleapis.com/token"
client-id = "PLUGIN_GMAIL_CLIENT_ID"
client-secret = "PLUGIN_GMAIL_CLIENT_SECRET"

[grants.flow.extra]
access_type = "offline"
include_granted_scopes = "true"
prompt = "consent"

[[grants.flow.parts]]
name = "mail"
sentence = "its mail (read and send)"
# lieer's own three; gmail.modify also sends.
scopes = [
  "https://www.googleapis.com/auth/gmail.readonly",
  "https://www.googleapis.com/auth/gmail.labels",
  "https://www.googleapis.com/auth/gmail.modify",
]

[mailbox]
user = "ada@example.test"
ask = { routine = "2026-11-24" }

[[mailbox.folders]]
name = "INBOX"
role = "inbox"

[[mailbox.folders]]
name = "Sent"
role = "kept"

[[mailbox.folders]]
name = "Junk"
role = "kept"
attributes = "\\Junk"

[[mailbox.folders]]
name = "All Mail"
role = "kept"

[credentials]
PLUGIN_GMAIL_CLIENT_ID = "example-client-id"
PLUGIN_GMAIL_CLIENT_SECRET = "example-client-secret"
PLUGIN_GMAIL_GOOGLE = "mail example-refresh-token"

[[answers]]
url = "https://oauth2.googleapis.com/token"
status = 200
body = '{"access_token":"example-access-token","token_type":"Bearer","expires_in":3600}'

[[answers]]
url = "https://gmail.googleapis.com/gmail/v1/users/me/profile"
status = 200
body = '{"emailAddress":"ada@example.test","historyId":"150"}'

[[answers]]
url = "https://gmail.googleapis.com/gmail/v1/users/me/messages?maxResults=50&q=after%3A2026%2F11%2F24"
status = 200
body = '{"messages":[]}'

# The first pull finds nothing and is caught up at 150.
[[steps]]
items = 0

# A page that adds four messages in three records, taken within a window of fifty.
[[steps]]
window = 50

[[steps.answers]]
url = "https://gmail.googleapis.com/gmail/v1/users/me/history?startHistoryId=150&historyTypes=messageAdded&maxResults=50"
status = 200
body = '{"history":[{"id":"160","messagesAdded":[{"message":{"id":"c1","labelIds":["INBOX"]}},{"message":{"id":"c2","labelIds":["INBOX"]}}]},{"id":"170","messagesAdded":[{"message":{"id":"c3","labelIds":["INBOX"]}}]},{"id":"180","messagesAdded":[{"message":{"id":"c4","labelIds":["INBOX"]}}]}],"historyId":"200"}'

[[steps.answers]]
url = "https://gmail.googleapis.com/gmail/v1/users/me/messages/c1?format=raw"
status = 200
body = '{"id":"c1","labelIds":["INBOX"],"raw":"U3ViamVjdDogT25lCgpBCg"}'

[[steps.answers]]
url = "https://gmail.googleapis.com/gmail/v1/users/me/messages/c2?format=raw"
status = 200
body = '{"id":"c2","labelIds":["INBOX"],"raw":"U3ViamVjdDogVHdvCgpCCg"}'

[[steps.answers]]
url = "https://gmail.googleapis.com/gmail/v1/users/me/messages/c3?format=raw"
status = 200
body = '{"id":"c3","labelIds":["INBOX"],"raw":"U3ViamVjdDogVGhyZWUKCkMK"}'

[[steps.answers]]
url = "https://gmail.googleapis.com/gmail/v1/users/me/messages/c4?format=raw"
status = 200
body = '{"id":"c4","labelIds":["INBOX"],"raw":"U3ViamVjdDogRm91cgoKRAo"}'

# The next pull follows the history from the id the last one returned and learns nothing.
[[steps]]
items = 0

[[steps.answers]]
url = "https://gmail.googleapis.com/gmail/v1/users/me/history?startHistoryId=200&historyTypes=messageAdded&maxResults=50"
status = 200
body = '{"historyId":"200"}'

