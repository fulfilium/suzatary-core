### Fixed

- An erasure now forgets every answer block the box rendered from the erased words, whatever version of the redaction rules or the renderer made it. The box records, beside its render cache, which slot's words each kept block copies, and the sweep forgets a slot's blocks by that record. Before, the sweep split the words again under the current rules, so a block rendered under older rules stayed on disk after its key was destroyed. A block whose compile overlaps the erasure of its words is shown but not kept.

### Changed

- A block that the box renders while a model's answer is still streaming is no longer kept on disk, because no slot holds its words yet. The box renders it again, and keeps it, once the answer is written.
- The upgrade empties the box's and each device's cache of answer blocks once, because a block kept before this release has no record of whose words it copies.
