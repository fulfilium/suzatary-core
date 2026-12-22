# The settings of a Suzatary box, `services.suzatary`: nix/nixos-module.nix declares them as NixOS
# options, and the flake's `lib.<system>.units` evaluates them alone.
{ lib, ... }:

let
  # What can stand in a unit file as itself: no `%` (a specifier), quote, backslash or control
  # character, and no space at an end, which systemd strips.
  plain = type:
    let end = "[^%\"[:space:][:cntrl:]\\\\]"; in
    lib.types.addCheck type (value: builtins.match "${end}([^%\"[:cntrl:]\\\\]*${end})?" (toString value) != null) // {
      description = "${type.description} without %, quotes, backslashes, control characters or outer spaces";
    };
in
{
  options.services.suzatary = {
    enable = lib.mkEnableOption "the Suzatary mail-triage and daily-notes background jobs";

    user = lib.mkOption {
      type = plain lib.types.str;
      description = ''
        The single user whose systemd manager runs these jobs. This is not a
        multi-user system: the mail store, the notmuch DB, the Proton Bridge
        vault, the pass/GPG keyring and the Claude credentials all live in one
        home directory and are meaningless outside it.
      '';
    };

    userRepo = lib.mkOption {
      type = plain (lib.types.pathWith { inStore = false; absolute = true; });
      # A path literal stays a path: never copied into the store.
      apply = toString;
      example = "/home/ada/suzatary-data";
      description = ''
        The checkout of the USER REPOSITORY (docs/USERREPO-PLAN-2026-10-01.md):
        a mutable working tree of its own git repository holding
        `instance.toml` and everything it names (the stores, `state.json`,
        the briefings), which the jobs commit and push, its `flake.nix`,
        whose `suzatary` input declares the app's publication (suzatary-core's
        master), and `flake.lock`, whose commit of that input is the app every
        unit runs. The roots refresh
        fires when that lock changes; `scripts/deploy.sh` is what changes it.
      '';
    };

    rootsDir = lib.mkOption {
      type = plain lib.types.str;
      defaultText = lib.literalExpression
        ''"''${config.users.users.''${config.services.suzatary.user}.home}/.local/state/suzatary/roots"'';
      description = ''
        Where the units' GC-rooted links live (`app`, `app-bin`, `web-dist` and
        each long-running unit's serving roots), set as `SUZATARY_ROOTS` for
        every unit. A shell without it links into `roots-dev` beside it, so
        a dev build cannot repoint what the units run. The NixOS module
        gives it the default; the flake's `units` function has no home
        directory to read and takes it as given.
      '';
    };

    web.tlsDomain = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      description = ''
        This box's MagicDNS name (e.g. `<your-box>.<tailnet>.ts.net`). When set,
        a root unit mints and weekly renews a Let's Encrypt certificate for it
        through `tailscale cert` into `web.tlsDir`, and the web app serves
        https. Null mints nothing, and the web app refuses to start until a
        certificate is in `web.tlsDir`: it never serves plain http on a
        tailnet address. The tailnet must have HTTPS certificates enabled in
        its admin console.
      '';
    };

    web.port = lib.mkOption {
      type = lib.types.port;
      default = 443;
      description = ''
        The web app's port. 443 by default since 2026-09-05: Android verifies
        an app's claim to a site's links only over https on 443, and a URL
        without a port is what a person types. The user unit can bind it
        because the host sets `net.ipv4.ip_unprivileged_port_start` to 443
        (see `web.unprivilegedPorts`).
      '';
    };

    web.unprivilegedPorts = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = ''
        Let unprivileged processes bind ports from 443 up (a sysctl), so the
        user unit serves 443 without capabilities a user manager cannot grant.
        On a single-person box that is the whole threat model; a host that
        objects sets this false and `web.port` above 1024.
      '';
    };

    web.tlsDir = lib.mkOption {
      type = plain lib.types.str;
      default = "/var/lib/suzatary/tls";
      description = "Where cert.pem and key.pem live; owned by `user`, key mode 600.";
    };

    protonBridge.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = ''
        Run Proton Mail Bridge (`proton-bridge.service`), the local IMAP and
        SMTP that every `sync = "proton"` mail account reads and sends
        through. Set it exactly when the instance file declares such an
        account: the module cannot read the instance, which lives in the user
        repository outside the store, and a bridge nobody logged into
        restarts every ten seconds forever.
      '';
    };

    vault.enable = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = ''
        Run the daily encrypted snapshot of the box's irreplaceable state
        to Proton Drive (`suzatary-vault.timer`, scripts/vault-backup.sh),
        which keeps the last seven and deletes the rest. It
        needs the user repository's `VAULT_RECIPIENT` (the public key it
        encrypts to) and a Proton Drive CLI signed in at `~/bin/proton-drive`;
        set it once both exist, since a declared vault that cannot upload is
        a FAILED unit every day, which is the point.
      '';
    };

    nightlyGate.checkout = lib.mkOption {
      type = lib.types.nullOr (plain (lib.types.pathWith { inStore = false; absolute = true; }));
      apply = path: if path == null then null else toString path;
      default = null;
      example = "/home/ada/src/suzatary";
      description = ''
        The code checkout where `scripts/train.sh nightly` runs each night: a clone
        of the public repository, whose `origin/master` it gates in the live half
        alone (the tree half runs on GitHub, on a schedule) and whose red files a
        todo on the upkeep chain, which its next green completes. Null runs no nightly
        gate.
      '';
    };
  };
}
