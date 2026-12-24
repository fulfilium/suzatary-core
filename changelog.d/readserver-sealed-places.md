### Fixed

- The leak guard takes a sealed slot as ciphertext only in the four fixture directories that hold
  sealed text. It used to take one in any file, so any bytes padded to the right length passed both
  checks wherever they stood. A public todo that quotes a slot is refused too.
