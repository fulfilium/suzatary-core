### Fixed
- The Android app asks your box at each launch which Firebase project sends its notifications. It asked only when it was paired, so a phone paired before `[notify] fcm_sender` was set got no notifications until it was paired again.
