### Changed
- `scripts/release.sh` commits and tags the release as the one public identity the publication uses, whatever `~/.gitconfig` holds, and reads the release commit and the tag with `scripts/public-scan.sh` before the push; a hit or a scan that did not run whole stops it with nothing pushed. `scripts/public-scan.sh --tag <name>` reads an annotated tag's text.
