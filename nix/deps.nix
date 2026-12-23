# Two dependency layers for one lock. The lower one is built as if every library of ours were
# empty and at a fixed revision, so only a registry crate, a feature or a flag moves it; the upper
# one starts from it and compiles our libraries. Both read the registry crates at one path, which
# cargo's fingerprints hold.
{ lib, pkgs, craneLib, lock, manifest }:
let
  ours = p: builtins.match "git\\+https://(www\\.)?github\\.com/fulfilium/.*" (p.source or "") != null;
  lockText = builtins.readFile lock;
  packages = (fromTOML lockText).package;
  # `git+<url>?rev=<rev>#<commit>`.
  gitSource = source:
    let parts = builtins.match "git\\+([^?]+)\\?rev=([^#]+)#(.+)" source;
    in { url = builtins.elemAt parts 0; rev = builtins.elemAt parts 1; };
  revs = lib.unique (map (p: (gitSource p.source).rev) (builtins.filter ours packages));
  noRev = lib.fixedWidthString 40 "0" "";
  pinless = builtins.replaceStrings revs (map (_: noRev) revs);
  # A release of a library moves its version, which the lock names beside the revision.
  noVersion = "0.0.0";
  stubLockText =
    let
      spellings = p: version: [
        "name = \"${p.name}\"\nversion = \"${version}\"\nsource = \"git+"
        "\"${p.name} ${version} (git+"
      ];
      libraries = builtins.filter ours packages;
    in pinless (builtins.replaceStrings
      (lib.concatMap (p: spellings p p.version) libraries)
      (lib.concatMap (p: spellings p noVersion) libraries)
      lockText);
  stubLock = builtins.toFile "Cargo.lock" stubLockText;
  stubManifest = builtins.toFile "Cargo.toml" (pinless (builtins.readFile manifest));

  # THE REGISTRY CRATES AT THEIR OWN STORE PATH: crane's vendor directory links them under its own
  # hash, which moves with the libraries' revisions.
  registry = craneLib.vendorCargoRegistries { lockPackages = packages; };
  registryDirs = builtins.attrValues registry.sources;
  vendor = { lockPackages, overrideVendorGitCheckout ? _: drv: drv }:
    let git = craneLib.vendorGitDeps { inherit lockPackages overrideVendorGitCheckout; };
    in pkgs.runCommandLocal "vendor-cargo-deps" {
      config = builtins.replaceStrings
        (map (h: "${builtins.placeholder "out"}/${h}") (builtins.attrNames registry.sources))
        (map toString registryDirs)
        registry.config + git.config;
      passAsFile = [ "config" ];
    } ''
      mkdir -p $out/registry
      cp "$configPath" $out/config.toml
      # crane strips from a binary the paths its vendor directory links to, one level down.
      ${lib.concatStrings (lib.mapAttrsToList (name: source: ''
        ln -s ${source} $out/registry/${name}
      '') registry.sources)}
      ${lib.concatStrings (lib.mapAttrsToList (name: source: ''
        ln -s ${source} $out/${name}
      '') git.sources)}
    '';

  # Every package of a repository of ours: its manifest, its directory and its workspace.
  repository = url: rev:
    let
      root = builtins.fetchGit { inherit url rev; allRefs = true; submodules = true; };
      top = fromTOML (builtins.readFile "${root}/Cargo.toml");
      walk = dir:
        lib.concatLists (lib.mapAttrsToList (name: type:
          if type == "directory" then walk "${dir}/${name}"
          else lib.optional (name == "Cargo.toml")
            { inherit dir; manifest = fromTOML (builtins.readFile "${dir}/${name}"); }
        ) (builtins.readDir dir));
    in {
      workspace = top.workspace or { };
      members = lib.listToAttrs (map (m: lib.nameValuePair m.manifest.package.name m)
        (builtins.filter (m: m.manifest ? package) (walk "${root}")));
    };

  # A package's manifest as far as the resolver reads one: its features and what it depends on.
  stubOf = workspace: { manifest, dir }:
    let
      inherited = name: spec:
        let
          own = if builtins.isString spec then { version = spec; } else spec;
          base = workspace.dependencies.${name};
          shared = if builtins.isString base then { version = base; } else base;
        in if !(own.workspace or false) then own
          else shared // removeAttrs own [ "workspace" "features" ]
            // { features = shared.features or [ ] ++ own.features or [ ]; };
      dependency = name: spec:
        let d = inherited name spec;
        in if d ? path
          then removeAttrs d [ "version" ] // { path = "../${d.package or name}-${noVersion}"; }
          else if d ? git then d // { rev = noRev; }
          else d;
      # An empty table is left out, so a library's dev-dependencies do not show.
      nonEmpty = lib.filterAttrs (_: t: t != { });
      tables = of: nonEmpty (lib.genAttrs [ "dependencies" "build-dependencies" ]
        (t: lib.mapAttrs dependency (of.${t} or { })));
    in tables manifest // {
      package = { inherit (manifest.package) name; version = noVersion; edition = "2021"; };
      lib = lib.filterAttrs (k: _: k == "name" || k == "proc-macro") (manifest.lib or { })
        // { path = "src/lib.rs"; };
      features = manifest.features or { };
      target = nonEmpty (lib.mapAttrs (_: tables) (manifest.target or { }));
    };

  stubCheckout = locked: _:
    let
      inherit (gitSource (builtins.head locked).source) url;
      # The stubbed lock names no real revision; the manifests are read at the locked one.
      at = lib.findFirst (p: ours p && (gitSource p.source).url == url) null packages;
      repo = repository url (gitSource at.source).rev;
      stub = p:
        let member = repo.members.${p.name};
        in ''
          mkdir -p $out/${p.name}-${noVersion}/src
          cp ${craneLib.writeTOML "Cargo.toml" (stubOf repo.workspace member)} \
            $out/${p.name}-${noVersion}/Cargo.toml
          touch $out/${p.name}-${noVersion}/src/lib.rs
          echo '{"files":{},"package":null}' >$out/${p.name}-${noVersion}/.cargo-checksum.json
          ${lib.optionalString (builtins.pathExists "${member.dir}/build.rs") ''
            echo 'fn main() {}' >$out/${p.name}-${noVersion}/build.rs
          ''}
        '';
    in pkgs.runCommandLocal "stub-checkout" { }
      (lib.concatMapStrings stub (builtins.filter ours locked));

  stubVendor = vendor {
    lockPackages = (fromTOML stubLockText).package;
    # A library that is not ours keeps its own sources.
    overrideVendorGitCheckout = locked: drv:
      if builtins.all ours locked then stubCheckout locked drv else drv;
  };
  vendored = vendor { lockPackages = packages; };
in {
  inherit registryDirs stubVendor;
  vendor = vendored;

  # `craneLib.buildDepsOnly args`, over the layer of registry crates.
  depsOf = args:
    let
      registryLayer = craneLib.buildDepsOnly (removeAttrs args [ "src" ] // {
        pname = args.pname + "-registry";
        cargoToml = stubManifest;
        cargoLock = stubLock;
        cargoVendorDir = stubVendor;
        dummySrc = craneLib.mkDummySrc {
          # The real manifest names the revisions, so it is not an input.
          src = lib.cleanSourceWith {
            inherit (args) src;
            filter = path: _: !lib.hasSuffix "/app/Cargo.toml" path;
          };
          cargoLock = stubLock;
          extraDummyScript = ''
            mkdir -p $out/app
            cp ${stubManifest} $out/app/Cargo.toml
          '';
        };
      });
    in (craneLib.buildDepsOnly (args // { cargoVendorDir = vendored; })).overrideAttrs {
      cargoArtifacts = registryLayer;
    };
}
