### Fixed
- A model's block that typst's parser rejects (for example a stray `<label`) is drawn as its escaped words instead of being refused.
- A block the box refuses with a 4xx is shown as its source with the line "This block could not be drawn." and the page asks for it once. A block the box did not decide on (no answer, or a 5xx) is asked for again after at most 30 seconds.
