### Fixed
- **Opening a conversation reads its window once.** The page asked for the
  newest turns, then at once asked again from the first turn it was given,
  so that a new turn would grow the window instead of sliding it. That
  second ask read the whole window again (690 KB at the live size) and drew
  nothing new. The tab now holds a newest window from its first turn itself,
  from the next time the store moves, and the page asks once.
