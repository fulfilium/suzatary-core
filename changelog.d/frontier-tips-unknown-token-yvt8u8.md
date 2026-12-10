### Changed
- A replica whose frontier token the box has let go is sent no object for it. The replica asks again once, naming its tips (`since=tips:<name>,<name>`, at most 64), and the box sends only the objects those tips do not rest on. Every store's pull takes this form through the one `since` parser.
