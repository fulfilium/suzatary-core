### Added
- Settings shows a QR code of `suzatary://box/<host>` in its device section, for a box reached by a DNS name. The generic APK opens that link from a phone's camera and puts the name in its pairing field; the person still taps Connect, and a box link does nothing in an APK that already has a box.
- The flake exports `lib.<system>.apk { profile; }`, the unsigned APK of a profile a user repository holds, and an APK profile may name `package`, `icon` and `label`. A profile that names none of them builds the same APK as before.
