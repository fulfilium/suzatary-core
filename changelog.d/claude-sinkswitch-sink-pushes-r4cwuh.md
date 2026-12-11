### Changed
- A push to a phone or an ntfy topic is performed through the `fcm` and `ntfy` sink plugins. The host claims each object before it sends it, and does not send a claimed object again. The instance needs a `[[plugins]]` table for each sink it uses, and the Firebase key moves from `FCM_SERVICE_ACCOUNT_B64` to the credential the `fcm` table's grant names.
### Removed
- The host's own ntfy and Firebase code.
