# One invented mailbox listed newest first a page at a time. The first run stops on a next page,
# so a run from its cursor learns more, and `fixpoint = "last"` asks that law after the last step,
# when the listing is caught up, over what every run learned. Every name and address here is made
# up.
fixpoint = "last"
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
body = '{"emailAddress":"ada@example.test","historyId":"100"}'

[[answers]]
url = "https://gmail.googleapis.com/gmail/v1/users/me/messages?maxResults=50&q=after%3A2026%2F11%2F24"
status = 200
body = '{"messages":[{"id":"a1","threadId":"t1"},{"id":"a2","threadId":"t2"},{"id":"a3","threadId":"t3"}],"nextPageToken":"page2"}'

[[answers]]
url = "https://gmail.googleapis.com/gmail/v1/users/me/messages/a1?format=raw"
status = 200
body = '{"id":"a1","labelIds":["INBOX","UNREAD"],"raw":"U3ViamVjdDogUm90YQoKRWFybHk_Cg"}'

[[answers]]
url = "https://gmail.googleapis.com/gmail/v1/users/me/messages/a2?format=raw"
status = 200
body = '{"id":"a2","labelIds":["SENT"],"raw":"U3ViamVjdDogUmU6IFJvdGEKCkxhdGUuCg"}'

[[answers]]
url = "https://gmail.googleapis.com/gmail/v1/users/me/messages/a3?format=raw"
status = 404
body = '{"error":{"code":404}}'

# The same pull again: a message that is gone before it is read is left out, and two are taken.
[[steps]]
items = 2

# The next pull reads the next page, and the world answers the history request that follows once
# the listing is caught up.
[[steps]]
items = 1

[[steps.answers]]
url = "https://gmail.googleapis.com/gmail/v1/users/me/messages?maxResults=50&q=after%3A2026%2F11%2F24&pageToken=page2"
status = 200
body = '{"messages":[{"id":"a4","threadId":"t4"}]}'

[[steps.answers]]
url = "https://gmail.googleapis.com/gmail/v1/users/me/messages/a4?format=raw"
status = 200
body = '{"id":"a4","labelIds":["CATEGORY_UPDATES"],"raw":"U3ViamVjdDogT3JkZXIKClNlbnQuCg"}'

[[steps.answers]]
url = "https://gmail.googleapis.com/gmail/v1/users/me/history?startHistoryId=100&historyTypes=messageAdded&maxResults=50"
status = 200
body = '{"historyId":"100"}'

