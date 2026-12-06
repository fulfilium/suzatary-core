### Added
- **A plugin account signs in from the app.** `suzatary auth` and the tapped sign-in card now
  work for an account whose `[[plugins]]` table is named for Microsoft: the code is asked at the
  grant's `device` endpoint, and the refresh token is kept under the grant the table declares for
  the slot (`PLUGIN_MICROSOFT_IMAP` takes `imap`) and under no other name. A calendar write that
  lacks the sign-in now offers that card.
- **A bundle's `[setup]` may ask a choice and a sign-in.** A setup is a link (one secret step) or
  an account (an `address`, one `choice` of a closed list, then one `consent` for each slot's
  grant). Settings does not yet offer an account setup.

### Changed
- **A `device-code` grant declares its `device` endpoint**, the one that issues the code, beside
  its `token` endpoint.
- **An administrator's approval is its own class for a plugin grant.** A refusal that names one
  reads as the administrator's, as the token store's does, and no tap offers a retry for it.
