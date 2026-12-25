# My secretary

This repository is a Suzatary
deployment's own: the data it keeps and the exact app it runs. Keep it
private. One commit of it names the whole state, so restoring is a checkout
and a build, and going back is a checkout of an earlier commit.

| | |
|---|---|
| `flake.nix`, `flake.lock` | the app, pinned: the lock names the commit every unit runs |
| `suzatary` | the app the lock names, its tools (`./suzatary tool …`, `./suzatary shell`) and its secrets (`./suzatary secret NAME`), reached without copying this repository into the Nix store |
| `instance.toml` | the deployment, written by `suzatary init`: who it serves, who may open it, the mail accounts, the model |
| `events/`, `events-suzatary/` | your todos and the system's own work, each a content-addressed history |
| `inbox/`, `secretary-lines/`, `memory/`, `decisions/`, `state.json` | the inbox, the conversations, the memory's history, the recorded decisions, the mail queue's bookkeeping |
| `local/` | never committed (its own `.gitignore` ignores everything in it, written by `suzatary init`), carried by the vault: `persona.toml` (your email voice, news filter and anchors), `personal-terms.txt` and `context-terms.txt` (what the leak guard looks for), `mail.json` (what the box keeps of each message beside the decision), `triage-notes.md` (your rules for the triage agent, appended to its prompt: which senders never make a todo, which chain a kind of mail belongs to, what a deadline costs; never facts about people) |

Mail, the memory's words, the rendered pages and the plugins' caches stay on
the box (`.gitignore`); they are rebuilt or deliberately unrecoverable.

## Beginning

```console
$ nix flake init -t git+<app>#user && chmod +x suzatary
$ sed -i "s|https://example.invalid/suzatary-core|<app>|" flake.nix
$ git init -b master && git add -A && nix flake lock        # pins the app
$ ./suzatary init                                 # asks who you are
$ git add -A && git commit -m "Begin"
```

`<app>` is the https URL of the repository you fetch the app from.
`init` asks your name, your timezone, your box's MagicDNS name, your
Tailscale logins and your first mail account, writes `instance.toml`, begins the stores, and prints what only
you can do next: the model's token typed at `secretspec`'s prompt, the
account's sign-in, and `./suzatary doctor` to read it all back. No secret is
ever an argument or a line in this repository.

## Running it

The units run the app this repository's lock names, commit what the box writes
here every five minutes, and push it to this repository's remote. How to install
them, on NixOS and on another Linux, is section 4.8 of the app's `AGENT.md`
(`git+<app>`).

**The tailnet is the only door.** The app listens on your box's Tailscale
address; it opens for the logins `instance.toml` names, and nothing makes it
reachable from the internet. Do not put a public endpoint in front of it:
the box holds your mail.

## Your Android app

You need none of your own: the public app, on the releases of the app's repository, asks for its
box at first launch. To build your own, with your box and your icon, commit a profile:

```toml
# profile/apk.toml
box = "ada-box.tailnet.ts.net"      # the box the app opens
sender = "000000000000"             # its Firebase project number; leave out for no push
package = "com.example.ada"         # the application id; an app installs under one id for good
label = "Ada"                       # the name under the icon
icon = "icon.png"                   # a PNG in profile/, beside apk.toml
```

Every field is optional, and a field the app does not know is refused. Without
`profile/apk.toml` the flake has no APK output, and nothing builds a generic one here.

Make a keystore once, as `scripts/sign-apk.sh` in the app describes, and keep it safe: Android
refuses an update signed with another key. Add two Actions secrets to this repository:

- `ANDROID_KEYSTORE_B64`: the keystore, base64 on one line
- `ANDROID_KEYSTORE_PASSWORD`: its password

Then push a tag, `git tag v1 && git push origin v1`. `.github/workflows/apk.yml` builds the
APK, signs it with those secrets and attaches `app.apk` to that tag's release; point Obtainium
at this repository. The version code is the release number of the app your lock pins, so
a phone takes an APK as an update only after a deploy has moved the lock to a newer release.

## Updating

A deploy is a commit here that moves the lock: from a checkout of the app,
`scripts/deploy.sh <rev>` downloads that commit's builds, checks them against your data, pins
the commit, restarts the units and pushes. A rollback is a deploy of an earlier revision.

A commit of this repository does not hold mail, which is rebuilt from the server, or secrets,
which are in the vault. A full restore is a commit and the vault copy of its day.

The full guide is the app's own `nix build .#docs`.
