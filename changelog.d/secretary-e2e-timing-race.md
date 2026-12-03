### Fixed
- **The held-question browser scene reads its box at rest.** The scene that
  checks a reader who scrolled up is not moved by a new answer measured the
  question's place while the sync bar was drawn or an answer's blocks were still
  arriving. It now waits for the page to show no sync bar and every block drawn
  before each reading. The page is unchanged.
