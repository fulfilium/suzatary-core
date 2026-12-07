### Changed
- **No lock is held while a tap's effect runs.** The executor is the one performer of a tap and
  records the outcome afterwards, so the inbox's lock covers only the read and the append of a
  response. A send whose answer the mail server lost is no longer recorded as "may have gone"
  for the owner to check: the executor reads the account's Sent before it sends that card
  again. A card that was already marked may have gone still reads so, but its check button and
  the label of it are gone, and the write contract is 21, so an older page is told to reload.
