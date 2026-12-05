### Changed
- **A deploy re-pins a plugin component that was built again.** When only a
  bundle's component digest differs from its pin, and its schema digest and
  its contract match the pin and the running bundle, `plugin admit` admits it
  and writes the instance with the new digest. `scripts/deploy.sh` carries that
  file like an `--instance` file and prints the old and new digest. Any other
  difference refuses as before.
