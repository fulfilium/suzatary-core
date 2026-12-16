### Changed
- A plugin tape can say the network lost one answer, with `lost = true` in place of a `status` and a `body`. The plugin then sees the `lost` refusal, as it does for an answer past the host's size cap.
