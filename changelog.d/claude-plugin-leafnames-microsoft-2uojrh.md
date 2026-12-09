### Changed
- A plugin account now reads its inbox when the server lists it as `INBOX`, and a kept folder may name its server folder (`{ leaf = "Sent", folder = "Sent Items" }`). `suzatary plugin compare` repeats the routine ask until the plugin answers no message, so an inbox of more than 50 messages can compare equal.
