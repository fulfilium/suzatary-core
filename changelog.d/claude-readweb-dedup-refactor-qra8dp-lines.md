### Changed
- The mark of a change that is not sent yet names the todo by its title.
- "Did it" on a recurring todo can be undone for five seconds, from the notice on every page and from its
  row in "Settled today". The box gets it after that.
- A message, a rename or a stop in a conversation waits on the device as every other change does: it survives a reload,
  and is sent once.

### Fixed
- After the tap that starts a sign-in, the card that takes its code stands in Settings as soon as the sign-in says it
  has started. It could come seconds later when the box was slow to read its secrets.
- A change the box refuses puts its row back in the list with the box's reason. The page could take the change for sent
  when it read the list while the change was being kept, and then the refusal showed only as an update to open.
