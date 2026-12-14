### Added
- The flake exports `lib.<system>.apk { profile; }`, the unsigned APK of a profile a user repository holds, and an APK profile may name `package`, `icon` and `label`. A profile that names none of them builds the same APK as before.
