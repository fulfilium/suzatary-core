# Two invented calendars, recorded by hand: every name, place and address here is made up.
# Replayed at `at`, so the plugin's window of 7 days back and 60 ahead always holds them.
at = "2026-11-30T09:00:00Z"
origins = ["https://calendar.example.test"]

[credentials]
PLUGIN_ICS_HOME = "https://calendar.example.test/family/basic.ics"
PLUGIN_ICS_WORK = "https://calendar.example.test/office/basic.ics"

[[answers]]
url = "https://calendar.example.test/family/basic.ics"
status = 200
body = '''
BEGIN:VCALENDAR
VERSION:2.0
PRODID:-//Example//Calendar//EN
BEGIN:VEVENT
UID:choir@example.test
DTSTAMP:20261101T000000Z
DTSTART:20261104T180000Z
DURATION:PT2H
RRULE:FREQ=WEEKLY;BYDAY=WE;COUNT=12
EXDATE:20261209T180000Z
SUMMARY:Choir practice
LOCATION:Village hall
END:VEVENT
BEGIN:VEVENT
UID:birthday@example.test
DTSTAMP:20261101T000000Z
DTSTART;VALUE=DATE:20261212
DTEND;VALUE=DATE:20261213
SUMMARY:Ada's birthday
END:VEVENT
BEGIN:VEVENT
UID:dentist@example.test
DTSTAMP:20261101T000000Z
DTSTART;TZID=Europe/London:20261203T100000
DTEND;TZID=Europe/London:20261203T103000
SUMMARY:Dentist
STATUS:CANCELLED
END:VEVENT
END:VCALENDAR
'''

[[answers]]
url = "https://calendar.example.test/office/basic.ics"
status = 200
body = '''
BEGIN:VCALENDAR
VERSION:2.0
PRODID:-//Example//Calendar//EN
BEGIN:VEVENT
UID:planning@example.test
DTSTAMP:20261101T000000Z
DTSTART:20261201T140000Z
DTEND:20261201T150000Z
SUMMARY:Planning
LOCATION:Room 4
ATTENDEE;CN=Ada:mailto:ada@example.test
ATTENDEE;CN=bo@example.test:mailto:bo@example.test
END:VEVENT
END:VCALENDAR
'''
