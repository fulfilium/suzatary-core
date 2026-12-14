### Added
- The flake exports `lib.<system>.apk { profile; }`, the unsigned APK of a profile a user repository holds, and an APK profile may name `package`, `icon` and `label`. A profile that names none of them builds the same APK as before.
- Settings offers "the Firebase sender the Android app registers with" under Notifications while an `fcm` plugin table is declared. Its tap writes `[notify] fcm_sender` into the instance file, and removing it deletes the key.

### Changed
- `GET /api/portal` reads `[notify] fcm_sender` from the instance file as it stands, so a sender set from Settings reaches a phone that pairs next, with no restart.
