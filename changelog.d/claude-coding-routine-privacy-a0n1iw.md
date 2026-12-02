### Security
- **A coding session's branch is found by a random link, never by a session link.** Each fire
  draws a link of 12 hex digits and sends it before the task. The routine's prompt tells the
  session to name its branch `claude/<link>-<slug>`, and the poll reports the session by the
  branch whose name carries its link. The session writes no report file that names its URL, so
  nothing it pushes to a public repository points at a private session.

### Changed
- **The routine's prompt describes `fulfilium/suzatary-core`, a public repository.** It asks for no
  name of a person, place or organisation and no session link, trailer or footer, names the
  merge gate's tree half as the gate, and puts the session's report in its pull request's
  description. A reported card shows the branch's commits and diff stat.
- **A coding session fired before this change is no longer followed.** Its stored line reads as
  retired, because it pushed to the repository the routine named before, which the poll no
  longer reads.
