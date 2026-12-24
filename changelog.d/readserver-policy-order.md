### Fixed

- A device now reads a chain under the policy of the last answer it heard. When the
  box believed an actor again, or named another root key, and nothing else in
  the chain had changed, the device kept the earlier policy until the chain's
  next object.
