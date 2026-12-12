### Changed

- The conversation lines' constructors are built by the library's `headed_constructors!` from one list of shape fields, the head and the trailing `words` written once each, and the JSON parts of a line go through the library's `json_field`. No stored byte moves.
