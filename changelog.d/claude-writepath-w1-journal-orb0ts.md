### Changed
- A card answer or a request to the box is now kept on the device before any store is read, and spelled into its store afterwards. A store that does not read no longer loses your tap: the answer waits on the device and goes by itself once the store reads again. The "kept unsigned" notices of taps and requests are gone.
- A card that asks for a value fetches its one-time key when the card is drawn, so the tap needs no network. A phone that never reached the box since the card came says so on the card and keeps nothing.
- The device report counts the answers it holds, and the oldest that could not be made, instead of zeros.
