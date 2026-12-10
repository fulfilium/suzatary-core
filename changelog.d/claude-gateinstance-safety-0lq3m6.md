### Changed
- The gate refuses an instance file whose data root is no data tree (no git repository, or none of its declared stores) before any live step runs, and names what is missing.
- `scripts/train.sh nightly|live --instance <file>` gates the live half against a changed instance file. The two live steps that read beside the instance file (the public tree check and the web unit tests) now read the data root the file declares.
