### Changed
- `suzatary mail move-grants` also moves a Google account: its refresh grant and the box's Google client go to the names of its plugin table's authorization-code grant, so the account stays signed in. Nothing is overwritten and the old values stay.
