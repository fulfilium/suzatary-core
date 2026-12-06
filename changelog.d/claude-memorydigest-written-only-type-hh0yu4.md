### Changed
- **The memory digest's last open item is closed without code.** A model's turn is already
  written only with what it carried: `LineEvent::answered` takes an `Answer`, whose fields are
  private and whose two constructors require a carry, and `LineEvent::write` takes `Plain`
  lines, which hold no model turn. The note in `docs/APP.md` says so.
