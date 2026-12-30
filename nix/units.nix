# The units, once, as data: files in systemd's own section and key names, and `print`, which turns
# one into a unit file. `units` are the user's; `root` is what only root may set, and `etc` is `root`
# as files under /etc. nix/nixos-module.nix and the flake's `lib.<system>.units` and `.etc` read them.
#
# `settings` is `services.suzatary` (nix/options.nix, whose types refuse what a unit file would read
# as syntax). `host` is what differs between Linux systems: `nix`, `systemd` and `tailscale`, the
# packages whose programs a unit runs, and `environment`, the variables every unit gets.
{ pkgs, settings, host }:

let
  inherit (pkgs) lib;
  cfg = settings;
  services = import ./services.nix { inherit pkgs; };
  inherit (services) runtimeDeps;

  # THE TWO CLASSES of work on this box, and the one place that says what each is. A unit that
  # answers a person (the web, the mail path) is SERVING; everything the box runs for itself is
  # BACKGROUND, and a unit is serving only by saying so. The weights split the cores and the disk
  # only while the two compete, so a background job still uses all of an idle box.
  # scripts/background.sh is the same class for a script run at a terminal.
  classes = {
    serving = {
      weight = 800;
      service.Slice = "suzatary-serving.slice";
    };
    background = {
      weight = 10;
      service = {
        Slice = "suzatary-background.slice";
        Nice = 19;
        IOSchedulingClass = "idle";
      };
    };
  };
  slices = lib.mapAttrs' (class: { weight, ... }:
    lib.nameValuePair "suzatary-${class}.slice" { Slice = { CPUWeight = weight; IOWeight = weight; }; })
    classes;

  instance = "${cfg.userRepo}/instance.toml";

  # A unit's PATH is all it can run by name: systemd adds nothing a program here relies on.
  environment = path: variables: host.environment // variables // {
    PATH = "${lib.makeBinPath path}:${lib.makeSearchPathOutput "bin" "sbin" path}";
  };

  # ConditionUser: NixOS renders these into every user's manager, and root autologs in on the
  # console, where a second Proton Bridge would fight over vault.enc. The substituter gate lives in
  # the wrappers (nix/services.nix): `network-online.target` does not exist in a user manager.
  # `runs` names the programs a unit needs beyond runtimeDeps.
  job = description: { class ? "background", runs ? [ ], variables ? { }, unit ? { }, install ? { } }: service: {
    Unit = { Description = description; ConditionUser = cfg.user; } // unit;
    Service = {
      # SUZATARY_REPO is each wrapper's own: the app's store path (nix/services.nix). The roots are
      # the units' links; unset, scripts link into `roots-dev`, so a dev build never repoints them.
      Environment = environment (lib.unique (runtimeDeps ++ runs)) ({
        SUZATARY_USER_REPO = cfg.userRepo;
        SUZATARY_INSTANCE = instance;
        SUZATARY_ROOTS = cfg.rootsDir;
      } // variables);
      # These jobs write what quotes mail: files 0600 whatever a script forgets, and a /tmp of their
      # own.
      PrivateTmp = true;
      UMask = "0077";
    } // classes.${class}.service // service;
  } // lib.optionalAttrs (install != { }) { Install = install; };

  login.WantedBy = [ "default.target" ];

  # A long-running unit runs the app it started with, so it is PartOf the target scripts/deploy.sh
  # try-restarts; nix/module-check.nix fails on one that is not.
  longRunning = description: { runs ? [ ], variables ? { } }: job description {
    inherit runs variables;
    class = "serving";
    unit.PartOf = "suzatary-app.target";
    install = login;
  };

  timer = description: OnCalendar: Persistent: {
    Unit.Description = description;
    Timer = { inherit OnCalendar Persistent; };
    Install.WantedBy = [ "timers.target" ];
  };

  rootsDescription = "Suzatary roots: build the app the user repository's lock names";

  units = slices // {
    # Serving: a person waits for the mail this pass files, and its work is mostly the network.
    "suzatary-triage.service" = job "Suzatary mail sync + triage (every 5 min)"
      # `systemctl`: a sync asked for during the pass starts this unit.
      { class = "serving"; runs = [ host.systemd ]; }
      { Type = "oneshot"; ExecStart = "${services.triage}/bin/suzatary-triage"; };
    # The journal's "Starting …" line is the evidence of the cadence: keep the description in step
    # with OnCalendar. It is the fallback beside the IDLE watcher, which does not watch every account
    # and can drop. Persistent: catch up after downtime rather than silently skip the missed pass.
    "suzatary-triage.timer" = timer "Run Suzatary triage every 5 minutes" "*:0/5" true;

    # A plugin sync's stores only gain, and its clean-up of the health register reads and writes
    # under the register's own lock, so it needs no ordering with anything here.
    "suzatary-plugins.service" = job "Suzatary plugin sync (calendars into the cache tier, every 15 min)" { }
      { Type = "oneshot"; ExecStart = "${services.plugins}/bin/suzatary-plugins"; };
    # Odd minutes, off the 5-minute triage ticks.
    "suzatary-plugins.timer" = timer "Run Suzatary's plugin sync every 15 minutes" "*:02/15" true;

    # A fetch only gains objects, under the copy's own lock, so it needs no ordering with anything here.
    "suzatary-follows.service" = job "Suzatary followed stores' fetch (every hour)" { }
      { Type = "oneshot"; ExecStart = "${services.follows}/bin/suzatary-follows"; };
    # An hour bounds how stale a followed store's rows read; every reading dates the copy.
    "suzatary-follows.timer" = timer "Fetch Suzatary's followed stores every hour" "*:37" true;

    # A measure sets only the situations `[[measures]]` names, each from its own reading, so it needs
    # no ordering with anything here.
    "suzatary-measure.service" = job "Suzatary measuring job (the levels of measured situations, daily)" { }
      { Type = "oneshot"; ExecStart = "${services.measure}/bin/suzatary-measure"; };
    # Once a day, because every reading covers a window of days; an odd minute, off the triage ticks
    # and the vault's 04:17.
    "suzatary-measure.timer" = timer "Measure Suzatary's declared situations once a day" "*-*-* 03:29:00" true;

    # IMAP IDLE for each Microsoft account, starting the triage (`systemctl`) on a debounced wake; it
    # never syncs. A watch that ends fails and restarts; a roster with no such account exits 0 and
    # stays down.
    "suzatary-mail-idle.service" = longRunning
      "Suzatary IMAP IDLE watcher (lowers triage latency; the 5-minute timer stays the fallback)"
      { runs = [ host.systemd ]; }
      { Restart = "on-failure"; RestartSec = 10; ExecStart = "${services.mailIdle}/bin/suzatary-mail-idle"; };

    # Nothing starts it; it is the list a deploy restarts, and stopping it would stop every unit on it.
    "suzatary-app.target".Unit = {
      Description = "Suzatary: the long-running units that run the app the lock names";
      RefuseManualStart = true;
      RefuseManualStop = true;
    };

    # BUILD WHEN THE LOCK MOVES, NOT WHEN THE BOX IS ASKED: the user repository's flake.lock IS the
    # deployment's version, moved only by scripts/deploy.sh, in a commit.
    "suzatary-roots.path" = {
      Unit = { Description = rootsDescription; ConditionUser = cfg.user; };
      Path.PathChanged = "${cfg.userRepo}/flake.lock";
      Install.WantedBy = [ "paths.target" ];
    };
    # systemd coalesces PathChanged activations against an already-active unit, so this never
    # overlaps itself and needs no lock file.
    "suzatary-roots.service" = job rootsDescription { }
      { Type = "oneshot"; ExecStart = "${services.roots}/bin/suzatary-roots"; };

    # On-failure, not always: nothing is downstream of it, and a crash loop shows as a FAILED unit.
    # scripts/serve-web.sh refuses to start without the tailnet address (`tailscale`) or a
    # certificate; the two variables are what the settings decide and the instance file cannot. The
    # secretary's sync starts the triage (`systemctl`).
    "suzatary-web.service" = longRunning "Suzatary web app on the tailnet (https on web.port)"
      {
        runs = [ host.systemd host.tailscale ];
        variables = { SUZATARY_TLS_DIR = cfg.web.tlsDir; SUZATARY_WEB_PORT = toString cfg.web.port; };
      }
      { Type = "simple"; Restart = "on-failure"; RestartSec = 10; ExecStart = "${services.web}/bin/suzatary-web"; };
  }
  // lib.optionalAttrs cfg.protonBridge.enable {
    # Bridge is Proton's only IMAP path, so every other mail job is downstream of it: always restart.
    # Not PartOf the app: it runs no build of it. ExecStart is a store path, so a start evaluates
    # nothing: the .#triage shell's bridge, which wrote vault.enc.
    "proton-bridge.service" = job "Proton Mail Bridge (localhost IMAP 1143 / SMTP 1025)"
      { class = "serving"; install = login; }
      { Restart = "always"; RestartSec = 10; ExecStart = "${services.protonBridge}/bin/suzatary-proton-bridge"; };
  }
  // lib.optionalAttrs cfg.vault.enable {
    # Encrypts to the vault PUBLIC key (the private half is off-box), so this unit carries no secret;
    # it needs the Drive CLI session in the pass store (proton-drive auth login).
    "suzatary-vault.service" = job "Encrypted state snapshot to Proton Drive" { }
      { Type = "oneshot"; ExecStart = "${services.vault}/bin/suzatary-vault"; };
    # Daily, because what was written since the last snapshot is lost with the box; pruned to a week,
    # so a forgotten fact's words leave the backups within seven days; an odd minute, so it never
    # lands on a triage tick.
    "suzatary-vault.timer" = timer "Daily encrypted state snapshot to Proton Drive" "*-*-* 04:17:00" true;
  }
  // lib.optionalAttrs (cfg.nightlyGate.checkout != null) {
    # No `job`: the train refuses an inherited variable the gate reads, so this sets the instance
    # alone, never SUZATARY_ROOTS. The dev shell it enters brings what else the gate runs.
    "suzatary-nightly-gate.service" = {
      Unit = {
        Description = "Suzatary nightly gate: the live half, full, on origin/master";
        ConditionUser = cfg.user;
      };
      Service = {
        Environment = environment
          (with pkgs; [ host.nix git bash coreutils util-linux openssh secretspec findutils gnugrep gnused host.systemd ])
          { SUZATARY_INSTANCE = instance; };
        Type = "oneshot";
        WorkingDirectory = cfg.nightlyGate.checkout;
        ExecStart = "${host.nix}/bin/nix develop .#triage --command scripts/train.sh nightly";
        # The live half, and the wait for a train before it, ends within hours.
        TimeoutStartSec = "3h";
        PrivateTmp = true;
        UMask = "0077";
      } // classes.background.service;
    };
    # An odd minute, so it never lands on a triage tick, and long before the vault's 04:17. Not
    # persistent: a night missed is not run in the day, beside the trains.
    "suzatary-nightly-gate.timer" = timer "Run Suzatary's nightly gate at 01:43" "*-*-* 01:43:00" false;
  };

  # THE CERTIFICATE is minted by root, because tailscale's socket is root's, and written by the
  # person's account, because the directory is theirs: root must not follow a link they put there.
  # The person's shell reads what root already opened, and reopens no path of root's.
  # The web unit is restarted because the server does not reload the files. `tailscale cert` returns
  # the cached certificate until renewal is due, so weekly is a check, not a fetch.
  mint =
    let
      user = lib.escapeShellArg cfg.user;
      dir = lib.escapeShellArg cfg.web.tlsDir;
      write = mode: file:
        ''setpriv --reuid=${user} --regid="$(id -g ${user})" --clear-groups ${pkgs.runtimeShell} -c 'umask 077 && cat >"$2.new" && chmod "$1" "$2.new" && mv "$2.new" "$2"' sh ${mode} ${dir}/${file} <"$RUNTIME_DIRECTORY/${file}"'';
    in
    pkgs.writeShellScript "suzatary-tls" ''
      set -euo pipefail
      [ -d ${dir} ] || install -d -m 700 -o ${user} ${dir}
      tailscale cert --cert-file "$RUNTIME_DIRECTORY/cert.pem" --key-file "$RUNTIME_DIRECTORY/key.pem" ${lib.escapeShellArg cfg.web.tlsDomain}
      ${write "644" "cert.pem"}
      ${write "600" "key.pem"}
      systemctl --machine=${user}@.host --user restart suzatary-web.service || true
    '';

  root = {
    units = lib.optionalAttrs (cfg.web.tlsDomain != null) {
      "suzatary-tls.service" = {
        Unit = {
          Description = "Suzatary: mint or renew the tailnet TLS certificate for the web app";
          After = "tailscaled.service network-online.target";
          Wants = "tailscaled.service network-online.target";
        };
        Service = {
          Type = "oneshot";
          ExecStart = "${mint}";
          Environment = environment [ host.tailscale pkgs.coreutils pkgs.util-linux host.systemd ] { };
          RuntimeDirectory = "suzatary-tls";
          RuntimeDirectoryMode = "0700";
        };
      };
      "suzatary-tls.timer" = lib.recursiveUpdate
        (timer "Weekly renewal check of the web app's tailnet certificate" "weekly" true)
        { Timer.RandomizedDelaySec = "1h"; };
    };

    dropIns = {
      # The user manager hands its units the cpu controller and, with this, the io one. It takes it
      # at its next start.
      "user@.service".Service.Delegate = "io";
      # Nix builds run under the daemon, outside any user's slice, so they get the background weight here.
      "nix-daemon.service".Service = { CPUWeight = classes.background.weight; IOWeight = classes.background.weight; };
    };

    sysctl = lib.optionalAttrs cfg.web.unprivilegedPorts {
      "net.ipv4.ip_unprivileged_port_start" = lib.min 443 cfg.web.port;
    };
  };

  etc =
    let at = path: lib.mapAttrs' (name: unit: lib.nameValuePair "systemd/system/${path name}" (print unit));
    in at (name: name) root.units
    // at (name: "${name}.d/50-suzatary.conf") root.dropIns
    // lib.optionalAttrs (root.sysctl != { }) {
      "sysctl.d/50-suzatary.conf" =
        lib.concatStrings (lib.mapAttrsToList (key: v: "${key}=${toString v}\n") root.sysctl);
    };

  # A section or a key this does not know cannot be dropped: an unknown section fails the sort.
  sections = { Unit = 0; Service = 1; Timer = 1; Path = 1; Slice = 1; Install = 2; };
  value = v: if builtins.isBool v then lib.boolToString v else toString v;
  lines = key: v:
    if key == "Environment"
    # Quoted whole, so a space stays in the value.
    then lib.mapAttrsToList (name: x: "Environment=${builtins.toJSON "${name}=${toString x}"}\n")
      (lib.filterAttrs (_: x: x != null) v)
    else map (x: "${key}=${value x}\n") (lib.toList v);
  print = unit: lib.concatMapStringsSep "\n"
    (section: "[${section}]\n" + lib.concatStrings (lib.concatLists (lib.mapAttrsToList lines unit.${section})))
    (lib.sort (a: b: sections.${a} < sections.${b}) (lib.attrNames unit));
in
{
  inherit units print root etc;
}
