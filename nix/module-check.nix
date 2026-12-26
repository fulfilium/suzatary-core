# The NixOS module, EVALUATED: a host's configuration built from it, and the
# facts a deploy rests on read off the result rather than off the module's text.
# A failed fact fails evaluation with its name; the derivation is the witness.
#
#   nix build .#checks.<system>.suzatary-module
#
# `workspace` is a derivation every cargo build of the app depends on; `anAppBuild` is one such
# build, planted in a second host to show that the closure scan finds it.
{ nixpkgs, system, module, workspace, anAppBuild }:
let
  inherit (nixpkgs) lib;
  pkgs = nixpkgs.legacyPackages.${system};

  userRepo = "/home/ada/suzatary-data";

  host = extra: nixpkgs.lib.nixosSystem {
    inherit system;
    modules = [
      module
      {
        boot.isContainer = true;
        system.stateVersion = "26.05";
        nixpkgs.config.allowUnfreePredicate = pkg: lib.getName pkg == "claude-code";
        users.users.ada = { isNormalUser = true; home = "/home/ada"; };
        services.suzatary = { enable = true; user = "ada"; inherit userRepo; };
      }
      extra
    ];
  };

  config = (host { }).config;
  services = import ./services.nix {
    pkgs = import nixpkgs {
      inherit system;
      config.allowUnfreePredicate = pkg: lib.getName pkg == "claude-code";
    };
  };
  # A script's text, one line per command, for facts about its order: the
  # roots run's, and the app's builds it shares with scripts/deploy.sh.
  lineIn = lines: needle: lib.lists.findFirstIndex (lib.hasInfix needle) null lines;
  beforeIn = lines: a: b:
    lineIn lines a != null && lineIn lines b != null && lineIn lines a < lineIn lines b;
  roots = lib.splitString "\n" services.rootsScript;
  lineOf = lineIn roots;
  before = beforeIn roots;
  builds = lib.splitString "\n" (builtins.readFile ../scripts/app-builds.sh);
  buildsLineOf = lineIn builds;
  buildsBefore = beforeIn builds;
  # The user units as data (nix/units.nix). The fact on their text holds them to what NixOS gets.
  dataOf = extra: (host extra).config.services.suzatary.units;
  data = dataOf { };
  # The services of a set of units, under their bare names.
  servicesIn = set: lib.mapAttrs' (name: lib.nameValuePair (lib.removeSuffix ".service" name))
    (lib.filterAttrs (name: _: lib.hasSuffix ".service" name) set);
  # The module's own units: the services that name the user repository.
  ours = set: lib.filterAttrs (_: unit: unit.Service.Environment ? SUZATARY_USER_REPO) (servicesIn set);
  units = ours data;
  unitsOf = extra:
    let
      c = (host extra).config.systemd;
      named = kind: set: map (name: "${name}.${kind}") (lib.attrNames set);
      prefixed = lib.filterAttrs (name: _: lib.hasPrefix "suzatary" name);
      made = kind: lib.filter (lib.hasSuffix ".${kind}") (lib.attrNames (prefixed c.user.units));
    in
    lib.sort lib.lessThan (lib.concatLists [
      (named "service" (ours (lib.intersectAttrs c.user.units (dataOf extra))))
      (made "timer")
      (made "path")
      (made "target")
      # Every system unit, however the module states it.
      (lib.attrNames (prefixed c.units))
    ]);
  # What every host runs: the units whose work is a function of the instance
  # the binary reads at run time (an empty roster or plugin list is no work).
  core = [
    "suzatary-app.target"
    "suzatary-follows.service"
    "suzatary-follows.timer"
    "suzatary-mail-idle.service"
    "suzatary-measure.service"
    "suzatary-measure.timer"
    "suzatary-plugins.service"
    "suzatary-plugins.timer"
    "suzatary-roots.path"
    "suzatary-roots.service"
    "suzatary-triage.service"
    "suzatary-triage.timer"
    "suzatary-web.service"
  ];
  execOf = unit: toString unit.Service.ExecStart;
  full = ours (dataOf {
    services.suzatary = {
      protonBridge.enable = true;
      vault.enable = true;
      web.tlsDomain = "box.example.ts.net";
    };
  });

  serving = lib.filterAttrs
    (_: unit: lib.elem "suzatary-app.target" (lib.toList (unit.Unit.PartOf or [ ])));
  # The app's service wrappers (nix/services.nix `appService`).
  appBins = lib.mapAttrsToList (_: wrapper: "/bin/${wrapper.name}")
    (lib.filterAttrs (_: value: lib.isAttrs value && value.runsTheApp or false) services);
  runsTheApp = unit: lib.any (bin: lib.hasSuffix bin (execOf unit)) appBins;
  # A oneshot reads the lock at each start; any other unit runs the app it
  # started with until it restarts.
  longRunning = unit: (unit.Service.Type or "simple") != "oneshot";
  # The units that would keep running an old app through a deploy.
  unlisted = set: lib.attrNames (lib.filterAttrs
    (name: unit: runsTheApp unit && longRunning unit && !(serving set ? ${name}))
    set);

  # The class of every unit the module makes, written out: a new unit fails the check below
  # until it is named here, and a unit made without a class is the background one.
  classOf = {
    proton-bridge = "serving";
    suzatary-follows = "background";
    suzatary-mail-idle = "serving";
    suzatary-measure = "background";
    suzatary-nightly-gate = "background";
    suzatary-plugins = "background";
    suzatary-roots = "background";
    suzatary-triage = "serving";
    suzatary-vault = "background";
    suzatary-web = "serving";
  };
  everyUnitOn = {
    services.suzatary = {
      protonBridge.enable = true;
      vault.enable = true;
      web.tlsDomain = "box.example.ts.net";
      nightlyGate.checkout = "/home/ada/src/suzatary";
    };
  };
  everyUnit = servicesIn (dataOf everyUnitOn);
  classed = lib.mapAttrs (_: unit: unit.Service.Slice or null)
    (lib.filterAttrs (name: _: classOf ? ${name}) everyUnit);
  # `print` reads neither argument, so this is the printer alone.
  inherit (import ./units.nix { inherit pkgs; settings = null; host = null; }) print;
  sliceOf = class: "suzatary-${class}.slice";
  systemd = config.systemd;

  evaluates = extra:
    (builtins.tryEval (builtins.deepSeq (host extra).config.services.suzatary.userRepo true)).success;

  facts = {
    "a host with the module evaluates, so each refusal below is the option's" =
      evaluates { };
    "NixOS gets each unit's printed text, and the links its [Install] names" =
      let c = (host everyUnitOn).config;
      in lib.all
        (name: let unit = c.services.suzatary.units.${name}; made = c.systemd.user.units.${name}; in
          made.text == print unit && made.wantedBy == unit.Install.WantedBy or [ ])
        (lib.attrNames c.services.suzatary.units);
    "the roots refresh watches the user repository's flake.lock, and nothing else" =
      data."suzatary-roots.path".Path.PathChanged == "${userRepo}/flake.lock";
    "the roots refresh runs the one reader of the lock" =
      lib.hasSuffix "/bin/suzatary-roots" (execOf units.suzatary-roots);
    "the roots run reads only a committed lock" =
      before "show HEAD:flake.lock" "app-input.nix";
    "the roots run builds only a revision a deploy pinned on the branch this box follows, checked first" =
      before "followed.sh admit" "locked source.outPath";
    "the roots run builds the app's builds under its own names, then links the app last" =
      before "app-builds.sh \"$app\" \"$roots/lock-\"" "\"$roots/app\"";
    "the roots run keeps one generation of the operator's profile" =
      lineOf "wipe-history --profile \"$roots/triage-profile\"" != null;
    "the app's builds root the tree before building from it" =
      buildsBefore "--add-root \"\${at}src\"" "nix build \"$installable\"";
    "the app's builds refuse a tree without the lock interface before building" =
      buildsBefore "/nix/app-input.nix\" ]]" "nix build \"$installable\"";
    "the app's builds are the binary, the bundle, the plugins and the shell" =
      lib.all (needle: buildsLineOf needle != null) [
        "outputs=(suzatary:bin suzatary-tooling:train suzatary-web:dist suzatary-plugins:plugins)"
        "nix build \"$installable\" -o \"$at\${output#*:}\""
        "--profile \"\${at}shell\" --command"
      ];
    "the app's builds keep one generation of the shell, after building it" =
      buildsBefore "--profile \"\${at}shell\" --command" "wipe-history --profile \"\${at}shell\"";
    "a path literal for userRepo never becomes a store copy: refused, or the same string" =
      let
        value = (host { services.suzatary.userRepo = lib.mkForce /home/ada/suzatary-data; })
          .config.services.suzatary.userRepo;
        read = builtins.tryEval (builtins.deepSeq value value);
      in
      !read.success || read.value == userRepo;
    "every unit names the user repository and its instance" =
      lib.all
        (unit: unit.Service.Environment.SUZATARY_USER_REPO == userRepo
          && unit.Service.Environment.SUZATARY_INSTANCE == "${userRepo}/instance.toml")
        (lib.attrValues units);
    "no unit names a code checkout: each wrapper sets SUZATARY_REPO to the app's store path" =
      lib.all (unit: !(unit.Service.Environment ? SUZATARY_REPO)) (lib.attrValues units);
    "every unit has a /tmp of its own and creates its files for its user alone" =
      lib.all (unit: unit.Service.PrivateTmp == true && unit.Service.UMask == "0077")
        (lib.attrValues full);
    "every unit links into the units' roots, never roots-dev" =
      lib.all (unit: unit.Service.Environment.SUZATARY_ROOTS == "/home/ada/.local/state/suzatary/roots")
        (lib.attrValues units);
    "the hourly pass has every program door 2 runs on its path, so a public store's push is scanned" =
      let path = lib.splitString ":" units.suzatary-triage.Service.Environment.PATH;
      in lib.all (program: lib.elem "${lib.getBin program}/bin" path) (lib.attrValues services.doorTwo);
    "every unit of the module is named in the class table, and runs in the slice of its class" =
      lib.attrNames classed == lib.attrNames classOf
      && lib.attrNames everyUnit == lib.attrNames classOf
      && lib.all (name: classed.${name} == sliceOf classOf.${name}) (lib.attrNames classOf);
    "a background unit runs at nice 19 with idle I/O" =
      lib.all
        (name: let unit = everyUnit.${name}.Service; in
          unit.Nice == 19 && unit.IOSchedulingClass == "idle")
        (lib.filter (name: classOf.${name} == "background") (lib.attrNames classOf));
    "a serving unit is never niced, so the web keeps the default priority within its slice" =
      lib.all
        (name: !(everyUnit.${name}.Service ? Nice) && !(everyUnit.${name}.Service ? IOSchedulingClass))
        (lib.filter (name: classOf.${name} == "serving") (lib.attrNames classOf));
    "the serving slice outweighs the background slice, for the CPU and for the disk" =
      let
        serving = data."suzatary-serving.slice".Slice;
        background = data."suzatary-background.slice".Slice;
      in
      serving.CPUWeight > 10 * background.CPUWeight && serving.IOWeight > 10 * background.IOWeight;
    "the user manager delegates the io controller, which the slices' IOWeight needs" =
      systemd.services."user@".serviceConfig.Delegate == "io";
    "the Nix daemon's builds run at the background weight, unless the host sets another" =
      systemd.services.nix-daemon.serviceConfig.CPUWeight == 10
      && systemd.services.nix-daemon.serviceConfig.IOWeight == 10;
    "the web runs its wrapper" =
      lib.hasSuffix "/bin/suzatary-web" (execOf units.suzatary-web);
    "a minimal host (enable, user, userRepo) runs the core units and nothing else" =
      unitsOf { } == core;
    "each option adds exactly its own units to the core" =
      unitsOf {
        services.suzatary = {
          protonBridge.enable = true;
          vault.enable = true;
          web.tlsDomain = "box.example.ts.net";
        };
      } == lib.sort lib.lessThan (core ++ [
        "proton-bridge.service"
        "suzatary-tls.service"
        "suzatary-tls.timer"
        "suzatary-vault.service"
        "suzatary-vault.timer"
      ]);
    "a nightly gate adds its timer, at 01:43 and never caught up in the day" =
      let
        nightly = { services.suzatary.nightlyGate.checkout = "/home/ada/src/suzatary"; };
        timer = (dataOf nightly)."suzatary-nightly-gate.timer".Timer;
      in
      unitsOf nightly == lib.sort lib.lessThan (core ++ [ "suzatary-nightly-gate.timer" ])
      && timer.OnCalendar == "*-*-* 01:43:00" && timer.Persistent == false;
    "the nightly gate runs the checkout's train in the triage shell, naming the data tree and no roots" =
      let
        unit = (dataOf { services.suzatary.nightlyGate.checkout = "/home/ada/src/suzatary"; })
          ."suzatary-nightly-gate.service";
      in
      unit.Service.WorkingDirectory == "/home/ada/src/suzatary"
      && lib.hasSuffix "/bin/nix develop .#triage --command scripts/train.sh nightly" (execOf unit)
      && lib.filterAttrs (name: _: lib.hasPrefix "SUZATARY_" name) unit.Service.Environment
        == { SUZATARY_INSTANCE = "${userRepo}/instance.toml"; }
      && unit.Service.PrivateTmp && unit.Service.UMask == "0077";
    "the nightly gate's checkout refuses a relative path" =
      !(builtins.tryEval (builtins.deepSeq
        (host { services.suzatary.nightlyGate.checkout = "src/suzatary"; }).config.services.suzatary.nightlyGate.checkout
        true)).success;
    "a declared vault snapshots daily, at a minute no triage tick lands on" =
      (dataOf { services.suzatary.vault.enable = true; })
        ."suzatary-vault.timer".Timer.OnCalendar == "*-*-* 04:17:00";
    "the followed stores are fetched hourly by the deployed binary, catching up after downtime" =
      let timer = data."suzatary-follows.timer".Timer;
      in timer.OnCalendar == "*:37" && timer.Persistent
        && units.suzatary-follows.Service.Type == "oneshot";
    "the measuring job runs once a day, catching up after downtime, at the lowest priority" =
      let
        timer = data."suzatary-measure.timer".Timer;
        service = units.suzatary-measure.Service;
      in timer.OnCalendar == "*-*-* 03:29:00" && timer.Persistent
        && service.Type == "oneshot" && service.Nice == 19 && service.IOSchedulingClass == "idle";
    "a declared bridge restarts always, as every Proton job is downstream of it" =
      (dataOf { services.suzatary.protonBridge.enable = true; })
        ."proton-bridge.service".Service.Restart == "always";
    "every unit that runs one of the app's wrappers for longer than one job is part of suzatary-app.target, which a deploy restarts" =
      unlisted full == [ ];
    "a long-running unit that runs the app and is left off suzatary-app.target is found" =
      unlisted (ours (dataOf {
        services.suzatary.units."suzatary-mail-idle.service".Unit.PartOf = lib.mkForce [ ];
      })) == [ "suzatary-mail-idle" ];
    "suzatary-app.target refuses a manual start and stop, which would stop every unit on it" =
      let unit = data."suzatary-app.target".Unit;
      in unit.RefuseManualStart && unit.RefuseManualStop;
    "suzatary-app.target holds the IMAP watcher and the web" =
      lib.attrNames (serving full) == [ "suzatary-mail-idle" "suzatary-web" ];
    "each unit of suzatary-app.target runs the wrapper named for it, which roots its app as <unit>-app" =
      lib.all (name: lib.hasSuffix "/bin/${name}" (execOf full.${name})) (lib.attrNames (serving full));
    "the IMAP watcher restarts a broken watch and leaves an empty one down" =
      units.suzatary-mail-idle.Service.Restart == "on-failure";
    "userRepo refuses a relative path" =
      !evaluates { services.suzatary.userRepo = lib.mkForce "suzatary-data"; };
    "userRepo refuses a store path, which is not a checkout" =
      !evaluates { services.suzatary.userRepo = lib.mkForce "/nix/store/00000000000000000000000000000000-data"; };
    "the live clone's option is gone" =
      !evaluates { services.suzatary.repo = "/home/ada/.local/share/suzatary/live"; };
    "the separate data option is gone: userRepo is the one" =
      !evaluates { services.suzatary.dataDir = userRepo; };
  };

  failed = lib.attrNames (lib.filterAttrs (_: holds: !holds) facts);

  # A host's system as its `.drv` alone, an input that brings every `.drv` it rests on and no
  # output; pure evaluation reads no `.drv`, and `exportReferencesGraph` adds outputs.
  systemOf = extra: builtins.unsafeDiscardOutputDependency
    (host extra).config.system.build.toplevel.drvPath;
  planted = {
    services.suzatary.units."suzatary-web.service".Service.Environment.PLANTED = "${anAppBuild}";
  };
in
if failed == [ ] then
  pkgs.runCommand "suzatary-module-check"
    {
      facts = lib.concatLines (lib.attrNames facts);
      host = systemOf everyUnitOn;
      planted = systemOf planted;
      # A name to look for, not an input: the check builds nothing of the app.
      workspace = builtins.unsafeDiscardStringContext workspace.drvPath;
    } ''
    # Prints every .drv reachable from $1's, each file read once.
    derivations() {
      test -f "$1"
      printf '%s\n' "$1" > reached
      cp reached frontier
      while [ -s frontier ]; do
        xargs grep -ohE '/nix/store/[a-z0-9]{32}-[^"]*\.drv' < frontier | sort -u | comm -23 - reached > new
        sort -u reached new -o reached
        mv new frontier
      done
      cat reached
    }
    derivations "$planted" > planted.drvs
    derivations "$host" > host.drvs
    grep -qxF "$workspace" planted.drvs \
      || { echo "the closure scan misses a build of the app that a unit names" >&2; exit 1; }
    ! grep -qxF "$workspace" host.drvs \
      || { echo "a host's system closure holds a build of the app, so its rebuild compiles one" >&2; exit 1; }
    echo "the host's system rests on $(wc -l < host.drvs) derivations, none of the app's" >&2
    printf '%s%s\n' "$facts" "a host's system closure holds no build of the app" > $out
  ''
else
  throw "the NixOS module, evaluated, breaks: ${lib.concatStringsSep "; " failed}"
