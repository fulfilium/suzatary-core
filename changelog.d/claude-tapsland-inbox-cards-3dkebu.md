### Fixed
- A tap on an Inbox card reaches the box again. Since the deploy of 14 December, a card the box stored with a todo's old flat or deadline price read back as another object, so a device refused every write to its Inbox. Such an act now reads as a retired act, which prints exactly as stored; a tap on a card that still waits with one is refused in the box's words.
- An older coding line ("fired" before links) keeps its session, link address and time when read, so it prints as stored.
- `suzatary verify` reads every object of every store, prints it again and names each that prints as another object; it prints a count per store. The deploy's preflight runs it with the new build.
