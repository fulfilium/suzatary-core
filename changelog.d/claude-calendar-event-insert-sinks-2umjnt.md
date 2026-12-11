### Added
- `app/wit/schemas/event.schema` and `NewEvent::object`: the bytes the core prints for one calendar event insert, which the Google and Graph calendar sinks will read. Its key `event` is the tap's effect name, which the provider keeps as the event's id. Nothing sends it yet.
- `calendar::Sent::read_back`: what one read of the account's calendar store says of a sent insert (found, waiting, outside the read's span, or missing). A missing insert is a value the switch reports, because the sink's claim stops a second send.
