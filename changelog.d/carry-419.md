### Security
- **A revoked device's node is refused at the door.** The box records which tailnet node each
  trusted device key asks from. `suzatary device revoke` now refuses that node: a read naming
  any key revoked there is answered with the wipe, every other API request is refused, and only
  the static shell still loads. When another key still trusted last asked from the same node,
  revoke leaves the node admitted and names that key, unless `--whole-node` is given.
  `suzatary device nodes` lists the refused nodes and `suzatary device admit <node>` admits one
  again.
- **Revoking a key drops the push tokens its device registered.** Each push token is now kept
  beside the device key that registered it. Run `suzatary device migrate-push` once after the
  deploy: it drops the registrations that name no key and says how many; each phone registers
  again when its app next opens.
- **The Android portal forgets natively on a wipe** (with the next APK release): the widget's
  rows, the push token, the kept box and the WebView's storage. The tailnet identity stays, so a
  refused node stays refused.
