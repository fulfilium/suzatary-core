# Running on an ordinary Linux: the plan

Roadmap row `nonnixosdeploy`, under the goal "a stranger can install it on an
ordinary Linux". This plan decides how a person with Debian, Fedora or a rented
server runs the application. It changes no code.

## 1. What the NixOS module did before stage 1

The files were [`nix/services.nix`](../nix/services.nix) (what each job runs)
and [`nix/nixos-module.nix`](../nix/nixos-module.nix) (when, and under whom).

`services.nix` needs Nix only. It builds one start script for each job. The
module wrapped each script in a systemd unit with NixOS option syntax. So each
declaration needed NixOS, and what it declared needed Nix or neither.

### 1.1 The units

The user units run under `services.suzatary.user` (`ConditionUser`). Their
`PATH` is `runtimeDeps`: bash, coreutils, grep, awk, sed, tar, gzip, git, nix,
util-linux, the Claude CLI, ssh, secretspec, pass and gnupg. Their environment
names the user repository, its `instance.toml` and the roots directory.

Hardening is the same for all of them: `PrivateTmp`, `UMask=0077`, and one of
two classes. `serving` is a slice with high CPU and IO weight. `background` is a
slice with low weight, `Nice=19` and idle IO. No unit has more than this.

No row needs NixOS for what it runs. Every script comes from Nix. Most also build
or enter the pinned application with `nix` at run time. `suzatary-tls` and
`proton-bridge` do not.

| Unit | When | Runs | Writes | Secrets it uses |
|---|---|---|---|---|
| `suzatary-roots` (service, path) | `flake.lock` changes | `followed.sh`, `app-builds.sh`, `nix-store` | roots directory, the followed mirror in the user repository's `.git` | none named in the script |
| `suzatary-web` | always | `serve-web.sh`: `tailscale`, `nix develop .#triage`, `suzatary serve` | the data tree, roots | what the binary reads for the act asked |
| `suzatary-triage` (+timer) | every 5 minutes | `hourly-triage.sh`: `claude`, notmuch, isync, `suzatary` | the data tree (commits, pushes), mail, `~/.local/state/suzatary` | model token, data push token, mail sign-ins |
| `suzatary-mail-idle` | always | `mail-idle.sh` in `.#triage` | roots | a mail sign-in |
| `suzatary-plugins` (+timer) | every 15 minutes | `plugin-sync.sh`, `nix build` | the plugin cache, the inbox | what each plugin declares |
| `suzatary-follows` (+timer) | hourly | `suzatary follow fetch` | followed stores (not traced by path) | not traced |
| `suzatary-measure` (+timer) | daily 03:29 | `suzatary measure` | the data tree (not traced by path) | not traced |
| `suzatary-vault` (+timer), off by default | daily 04:17 | `vault-backup.sh`: gpg, the Drive tool | a temporary archive, then an upload | the whole pass store and keyring |
| `proton-bridge`, off by default | always | `protonmail-bridge` with pass and gnupg | the Bridge's own state | its own login |
| `suzatary-nightly-gate` (+timer), off by default | daily 01:43 | `train.sh nightly` in a checkout | that checkout, a todo | secretspec |
| `suzatary-app.target` | started by the others | nothing | nothing | none |
| `suzatary-tls` (+timer), **system units, root** | weekly | `tailscale cert`, then restarts the web unit | `/var/lib/suzatary/tls` | the certificate key |

The secrets are declared in `secretspec.toml`. Their store is `pass`, chosen in
the user's own secretspec configuration. That needs neither Nix nor NixOS.

### 1.2 The rest of the module

| What it does | Needs | On another Linux |
|---|---|---|
| The options (`user`, `userRepo`, `rootsDir`, `web.*`, the three switches) | NixOS | a settings file |
| `linger = true` | neither | `loginctl enable-linger` |
| Port 443 for a user process (a sysctl) | neither | a file in `/etc/sysctl.d`, or a port above 1023 |
| `Delegate=io` for `user@.service`, weights on the two user slices | neither | drop-in files |
| Lower weight for `nix-daemon` | neither | a drop-in file |
| Installs secretspec, pass, gnupg, notmuch | neither | the unit `PATH`, or distribution packages |
| Orders `suzatary-tls` after `tailscaled.service` | neither | the same unit name |

`nix/module-check.nix` asserts the unit set and each unit's class. The scripts
start with `/usr/bin/env`. We found one NixOS path in them: `serve-web.sh`
looks for `tailscale` on `PATH` and then in `/run/current-system`. The web
unit's `PATH` holds no `tailscale`, so on another Linux the web app would refuse
to start. Stage 1 fixed this.

## 2. The candidates

The rule: the service definitions exist once. NixOS and the new form are both
derived from them. A second list of units kept by hand is refused.

### (a) Nix on any Linux, units written out

- **Installs first:** Nix with flakes (the daemon install), Tailscale, git,
  jq, pass, gnupg. A model subscription, as today.
- **Types:** one command that names the user repository, then the `sudo` lines
  it prints (linger, the sysctl, the certificate).
- **Update:** the app moves as now, by a deploy commit that `suzatary-roots`
  builds. Unit changes need the install command again.
- **Rollback:** the app by a deploy of an earlier revision. The units by the
  Nix profile's rollback.
- **Size:** the units' own closure is 1.2 GiB and the `.#triage` shell is 4.6
  GiB, both measured on x86_64. They share paths, so do not add them.
- **We maintain:** one renderer, one install command, and a test on other
  distributions.

### (b) A container image built by the flake

- **Installs first:** Docker or Podman, and Tailscale or a Tailscale sidecar.
- **Types:** pull, then run with volumes for the data tree, the secrets, the
  mail and the sign-ins. No published port.
- **Update and rollback:** pull a new or an old tag. This is a second path
  beside the deploy commit.
- **Size:** not built. It holds at least the 1.2 GiB above. The jobs call `nix
  build` and `nix develop`, so the image needs Nix and a writable store, or
  those scripts need a rewrite.
- **We maintain:** an image, a registry, and a scheduler inside it. A scheduler
  list written by hand is the refused second list. It must be rendered from the
  definitions, or the container must run systemd.

### (c) One binary with unit files

- **Installs first:** notmuch, isync, git, gitleaks, gnupg, pass, typst
  packages, the Claude CLI and Tailscale, from the distribution.
- **Update and rollback:** download a new or an old binary.
- **Size:** not measured. The binary is the small part.
- **We maintain:** releases for each architecture, a rewrite of the shell
  scripts into verbs, and support for whatever versions each distribution has.
  The deploy pin and the store marks (a store is written only by the pinned
  binary) need a new design.

## 3. Recommendation: (a)

It is the only candidate that keeps the deploy commit, the pin, the rollback and
one definition of each job without a rewrite. Its cost is that the person must
install Nix. A rented server takes that well.

**How the definitions become data.** A new `nix/units.nix` takes the box's
settings and `services.nix` and returns each unit as a plain set, in systemd's
own section and key names. One function prints a set as a unit file. The NixOS
module gives that text to `systemd.user.units.<name>.text`. The install command
links the same files under `~/.config/systemd/user`. Both forms run the same
text, so there is nothing to compare by hand.

**What goes from the module:** `unitOf`, `servingUnit`, the two class sets, and
every `systemd.user.services`, `.timers`, `.paths` and `.slices` block. So do the
`path`, `startAt` and `script` conveniences: the data names `PATH`, a timer and
`ExecStart` itself. **What stays:** the options, linger, the sysctl, the system
packages, the assertions, and one line per root drop-in that takes its text
from the data.

**A shortcut we tried and do not recommend.** On Ubuntu, with Nix only, we
evaluated the NixOS module in a minimal system and built its unit files.
`systemd-analyze verify` (version 255) accepted them. This needs no change to
the module. But the files carry NixOS's own defaults (a newer systemd on
`PATH`, a locale archive, a time zone directory), the evaluation needs a made-up
disk and user, and linger and the sysctl produce no file. It is a fair fallback
if stage 1 proves larger than it looks.

**Settings.** They are the module's options under the same names, in
`~/.config/suzatary/box.nix`. The install command writes it once and reads it
again on each update. It is not an output of the user repository, because
evaluating one copies the data tree into the Nix store.

**Also tried, and not tried.** On Ubuntu 24.04 (x86_64, no NixOS) the web
unit's start script ran with the unit's `PATH` and refused with no Tailscale
address. A dry run shows 438 derivations to build `.#suzatary` from source there:
the public binary cache holds aarch64 only. Stage 5 ran the units under systemd
on Debian 13 and on Fedora 45 with SELinux enforcing, fetched over HTTPS with
`git` and `nix` in a unit's environment, and found that Tailscale's own package
listens on the socket `app/cli/src/paths.rs` names. We have not built or started
the web app on another Linux, or used a real tailnet there.

We also did not try tools that apply NixOS modules on other distributions, or a
user-level Nix module manager. Each adds a dependency and a second way to say
what a unit is.

## 4. What stays private

The application is reached only over the private network. `serve-web.sh` binds
the Tailscale IPv4 address and refuses to start without one. It also refuses a
port that `tailscale serve` names. The server asks `tailscaled` whose peer each
request is. The mail bridge listens on loopback.

- **(a)** keeps all of this with no firewall change. On a rented server the
  public interface gets no listener from the application. The install command
  opens nothing.
- **(b)** would publish no port and give the container its own Tailscale node.
- **(c)** behaves as (a).

The plan supports Tailscale only. Another private network would need another
answer to "whose peer is this", and that is not planned here.

## 5. The stages

Each is one pull request. The level is where the goal stands after the stage,
starting from 0.18.

### Stage 1: the definitions as data (level 0.40)

Done. [`nix/units.nix`](../nix/units.nix) holds the units and
`lib.<system>.units` in `flake.nix` builds them.

- **Changes:** `nix/units.nix` and its printer. The module uses their text. A
  flake function builds the user units for given settings. `tailscale` joins the
  web unit's `PATH`, and the `/run/current-system` fallback goes.
- **Files:** `nix/units.nix`, `nix/nixos-module.nix`, `nix/module-check.nix`,
  `flake.nix`, `scripts/serve-web.sh`, `AGENT.md`.
- **Proof:** the module check still passes. A flake check runs `systemd-analyze
  verify --user` on the built units. The pull request lists each difference
  between the old and new NixOS unit text.
- **A person can then:** build the units on Debian or Fedora with Nix, link
  them with `systemctl --user link`, and have mail triaged and the app served on
  a high port. The certificate is one `tailscale cert` by hand.
- **Waits for:** nothing.

### Stage 2: one install command (level 0.55)

Done. [`scripts/box.sh`](../scripts/box.sh) is the flake app `box`, and
`.github/workflows/anylinux.yml` runs it on Ubuntu.

- **Changes:** `nix run <app>#box -- install`, `rollback` and `uninstall`. It
  writes `box.nix`, sets the Nix profile, links the units, enables the timers
  and prints the `sudo` lines.
- **Files:** `scripts/box.sh` (or a verb of the binary), `flake.nix`, `AGENT.md`.
- **Proof:** a GitHub Ubuntu runner runs install, lists the timers, installs
  again (no change), rolls back and uninstalls.
- **A person can then:** install and update with one command.
- **Waits for:** stage 1.

### Stage 3: the root parts (level 0.65)

Done. [`nix/units.nix`](../nix/units.nix) states what only root may set, the
NixOS module prints it, and `box -- install --system` puts it under `/etc`, as
links into a profile only root writes. `.github/workflows/anylinux.yml` runs the
certificate unit on Ubuntu with a stub `tailscale`.

- **Changes:** `suzatary-tls` and its timer, the drop-ins and the sysctl come
  from `units.nix`. `install --system` puts them in `/etc` under `sudo`.
  `nix/root-lines.nix` is gone.
- **Files:** `nix/units.nix`, `nix/nixos-module.nix`, `scripts/box.sh`.
- **Proof:** the workflow runs `systemd-analyze verify` on the system units,
  reads the certificate's files and their modes, installs again (no change) and
  uninstalls.
- **A person can then:** serve on 443 with a certificate that renews itself.
- **Waits for:** stage 2.

### Stage 4: the words and the messages (level 0.70)

Done. `AGENT.md` sections 1 and 4.8 give both forms, and the other setup texts point to
them. The deploy's refusal and `doctor` name the command for the system they run on.
`doctor` reads lingering, the first port a unit may bind and Tailscale. The text's steps
for a bare server were run only as far as a container without systemd allows.

- **Changes:** setup text names both forms. The deploy message that asks for
  `nixos-rebuild switch` names the install command on another Linux. `doctor`
  names missing linger, sysctl and Tailscale.
- **Files:** `README.md`, `AGENT.md`, `docs/guide/guide.typ`,
  `app/tooling/src/deploy/found.rs`, the doctor verb.
- **Proof:** the deploy and doctor tests cover each message.
- **A person can then:** follow the guide from a bare server without reading
  Nix code.
- **Waits for:** stage 3.

### Stage 5: two distributions, after a reboot (level 0.80)

Done. [`scripts/box-vm.sh`](../scripts/box-vm.sh) boots a Debian 13 and a Fedora
45 cloud image, installs with a stub `tailscale` and reboots, and
`.github/workflows/anylinux.yml` runs it weekly and when what it reads changes.
The application is not built there: the web unit runs its start script from the
checkout, which refuses without a Tailscale address.

- **Changes:** a scheduled workflow boots a Debian and a Fedora cloud image,
  installs with a stub `tailscale`, reboots, and checks the timers and the web
  unit. The findings are fixed in the same pull request.
- **Files:** `.github/workflows/anylinux.yml`, a test script under `scripts/`.
- **Proof:** the workflow itself is green on both images.
- **A person can then:** rely on either distribution, because a machine has
  run it.
- **Waits for:** stage 3.

## 6. Left out

- **A public binary cache with guided setup** (the onboarding row). Without it an
  x86_64 box builds from source. That row carries most of the remaining level.
- **Direct mail accounts** (the `directmailonboarding` row). Mail sign-in is the
  same on every Linux, so this plan changes nothing there.
- **The container and the single binary**, for the reasons in §2.
- **Systems without systemd**, other private networks, macOS and Windows.
- **The Android app and the vault restore script** (`bootstrap-box.sh`). The
  script was not checked for this plan. It needs its own look after stage 2.
