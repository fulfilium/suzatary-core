### Changed
- A train whose public tree fails the leak guard stops the live half there: the gate projects the tree (`public-project`) and runs the leak guard (`public-check`) before the heavy builds, the steps not yet started do not start, the running ones stop, and the report shows each as `stopped (by public-check)`. The nightly still runs every step.
