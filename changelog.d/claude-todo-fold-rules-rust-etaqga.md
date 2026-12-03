### Changed

- The rules for which fold of the open chain the screen shows, and when it is read again, are now Rust in the views module (`app/pages/src/onscreen.rs`). The tab hands in each reading and draws what the module answers. The behaviour is the same: the tab's own reading beats the box's, a kept copy only fills an empty tab, and of one reader's two readings the causally later one stays. The device's kept fold keeps its bytes.
