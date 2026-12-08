### Changed

- A todo added or changed in the app is now written on the device, from the ids and the record the device holds, by the same function the box ran, and the box no longer prints it: `POST /api/<chain>/author` is gone. The device checks a record's markup with typst's parser alone, and the box compiles it in the closed world when it takes the record, so a record that passes the parser and fails the compile is refused there, in the words the route used. A page older than this release is told to reload.
