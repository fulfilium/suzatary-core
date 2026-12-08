### Changed

- A device that is not trusted yet asks the box through one route, `POST /api/devices/ask`, with its key (a card for a trusted device to tap) or with the pairing code. `/api/act/key` and `/api/act/pair` are gone, and a page older than this release is asked to reload.
- Typing a pairing code a second time from the device it trusted now answers that the device is trusted, so a lost answer is safe to ask again. Any other device, or other letters, still gets "already used". A pairing file written by an earlier release does not read: remove `pairing/<instance>.json` in the box's state directory before the next `suzatary device pair`.
