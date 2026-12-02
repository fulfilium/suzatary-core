### Fixed
- **A secretary reply with words around its JSON is read.** The box now reads the envelope out of a
  reply that holds one anywhere: after a sentence, before one, in a fence with or without a `json`
  tag, or as the last of several. The words outside the envelope are dropped, and every call in it
  runs. Before, such a reply ended the round and showed the owner its raw JSON.
- **A reply whose envelope does not read is asked again once.** The model is told why the reply
  does not read. When the second reply does not read either, the round ends with "the secretary's
  reply could not be read", and the server logs the error at `warn`.
