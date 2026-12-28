### Changed
- The Inbox no longer waits for the todo stores before it orders its cards: each card comes from the box with its price.
  A card without a price stands last, the oldest first. A changed price does not move a card a person is reading: the
  new order waits behind the line's Show.
- Several requests that arrive at once while another page is open stack with the oldest first: they come without a price.

### Fixed
- A sync that begins or ends under an open page moves nothing on it. Its line stands in the header, where before it stood
  above the page and pushed every card down, with its buttons.
- With the box out of reach, a part of a page that could not load says so until an answer comes. Before, each new try took
  the words away for a moment. Try again still shows that the page asks.
