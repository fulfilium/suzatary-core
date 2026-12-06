### Removed
- **A todo chain and the inbox are no longer pulled whole.** The box no longer answers
  `GET /api/<chain>/objects` (nor the bare `GET /api/objects`) or `GET /api/stores/inbox/objects`;
  the tab has pulled both as a skeleton and fetched their words by name since stages 4 and 5. The
  answers of the topics' and the asks' `GET /api/stores/<store>/objects` no longer carry
  `untrusted` and `root`, which only a chain's whole answer filled. A page of before stage 5 that is
  still open stops reading these stores until it reloads, and loses no act it sealed.
