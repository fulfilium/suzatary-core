### Fixed
- A zone's offset change is now found to the exact minute. Before, an instant in the seconds after a change could read at the old offset, so the stale banner could name the wrong hour.
