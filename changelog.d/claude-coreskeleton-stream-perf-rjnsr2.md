### Changed
- **A conversation's lines are held with their parents once.** The lines' index no longer keeps a second copy of each line's parent names beside the line's node, so a warm load of the lines builds the index with fewer allocations (its hold step, a median 182 ms before and 116 ms after in a browser at 0.67 cores).
