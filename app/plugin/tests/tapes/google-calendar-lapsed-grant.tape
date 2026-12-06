# A grant that has lapsed. The token endpoint refuses it, and the host's own refusal ends the first
# sync before the calendar list is read. A later world has the grant signing in and Google
# answering 401 for the calendar list. Every name here is made up.
fails = "could not sign in: invalid_grant"
at = "2026-11-30T09:00:00Z"
origins = ["https://oauth2.googleapis.com"]
headers = ["Accept"]

[[reach]]
origin = "https://www.googleapis.com"
paths = ["/calendar/v3/users/me/", "/calendar/v3/calendars/"]

[[grants]]
name = "PLUGIN_GOOGLE_GOOGLE"
purpose = ["read"]
parts = ["calendar"]
origin = "https://www.googleapis.com"
paths = ["/calendar/v3/users/me/", "/calendar/v3/calendars/"]

[grants.flow]
kind = "auth-code"
authorize = "https://accounts.google.com/o/oauth2/v2/auth"
token = "https://oauth2.googleapis.com/token"
client-id = "PLUGIN_GOOGLE_CLIENT_ID"
client-secret = "PLUGIN_GOOGLE_CLIENT_SECRET"

[grants.flow.extra]
access_type = "offline"
include_granted_scopes = "true"
prompt = "consent"

[[grants.flow.parts]]
name = "calendar"
sentence = "its calendars (view and edit)"
# Every calendar read; events written only into a calendar the account owns.
scopes = [
  "https://www.googleapis.com/auth/calendar.readonly",
  "https://www.googleapis.com/auth/calendar.events.owned",
]

[credentials]
PLUGIN_GOOGLE_CLIENT_ID = "example-client-id"
PLUGIN_GOOGLE_CLIENT_SECRET = "example-client-secret"
PLUGIN_GOOGLE_GOOGLE = "calendar example-refresh-token"

[[answers]]
url = "https://oauth2.googleapis.com/token"
status = 400
body = '{"error":"invalid_grant","error_description":"Token has been expired or revoked."}'

# The grant signs in again, and Google's own 401 for the calendar list ends the sync.
[[steps]]
fails = "Google answered 401"

[[steps.answers]]
url = "https://oauth2.googleapis.com/token"
status = 200
body = '{"access_token":"example-access-token","token_type":"Bearer","expires_in":3600}'

[[steps.answers]]
url = "https://www.googleapis.com/calendar/v3/users/me/calendarList?minAccessRole=reader&maxResults=250"
status = 401
body = '{"error":{"code":401}}'

