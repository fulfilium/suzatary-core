### Changed
- **A page's asks stay in the views module.** The module keeps each ask a page
  writes and gives the host a number. The host hands the number back with the
  answer. Handing back a number the page no longer holds, such as an answer
  that arrives after its source stopped, steps nothing. The module no longer
  prints or reads a page's asks, so the views module is smaller and loads
  faster.
