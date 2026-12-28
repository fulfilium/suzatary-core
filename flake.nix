{
  description = "Suzatary: a self-hosted secretary over the Prodrome";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";

    # THE DATABASE, AS AN INPUT (docs/ARCHITECTURE.md §2), public under MIT OR Apache-2.0.
    #
    # PINNED TO THE COMMIT `app/Cargo.toml` names, as two shas would be two readings of one spec:
    # `scripts/pin.sh` moves them together.
    prodrome.url = "github:fulfilium/prodrome/6f27a6253fee71ec09f7661527ec51a4ea56e3f8";
    # One nixpkgs in the closure: this pin carries what the Prodrome's build needs, `cargo`/`rustc`
    # and `wasm-bindgen-cli_0_2_127` (in lockstep with the `=0.2.127` crate).
    prodrome.inputs.nixpkgs.follows = "nixpkgs";
    prodrome.inputs.flake-utils.follows = "flake-utils";
    prodrome.inputs.crane.follows = "crane";

    # THE PAGE FRAMEWORK, public under MIT OR Apache-2.0: its crates by `app/Cargo.toml`, its web sources and its generated
    # TypeScript by the outputs below. PINNED TO THE SAME COMMIT as the `rev`s in `app/Cargo.toml` and `app/Cargo.lock`.
    prosopon.url = "github:fulfilium/prosopon/63a5e1c953b3b77c5fae751e5b614f3f185cdea5";
    prosopon.inputs.nixpkgs.follows = "nixpkgs";
    prosopon.inputs.flake-utils.follows = "flake-utils";
    prosopon.inputs.crane.follows = "crane";

    # THE RUST BUILD IS CRANE: the dependencies are one derivation keyed on Cargo.lock alone
    # (`cargoArtifacts` below).
    crane.url = "github:ipetkov/crane";

    # THE LOOK, AS AN INPUT: the owner's design system, the one source of every colour, mark and
    # template, so the box and the tab compile against one package (`typstPackages` below).
    typst-design.url = "github:bmabsout/typst-design/79d9dbafcd6457f269c3cd8b6f88c0ac27e35851";
    typst-design.inputs.nixpkgs.follows = "nixpkgs";

    # THE JUNK CHURN SEED'S TWO SOURCES: public spam-domain lists. `flake = false`: each is a
    # plain tree, locked by hash in `flake.lock`.
    disposable-email-domains = {
      url = "github:disposable-email-domains/disposable-email-domains";
      flake = false;
    };
    blocklist-project = {
      url = "github:blocklistproject/Lists";
      flake = false;
    };

    # THE PLUGINS' STANDARD LIBRARY: nixpkgs' rustc carries no wasm32-wasip2 std, so the plugin
    # derivation alone takes a rustup toolchain from this overlay.
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, flake-utils, prodrome, prosopon, crane, typst-design, disposable-email-domains, blocklist-project, rust-overlay }:
    let
      inherit (nixpkgs) lib;

      # THE APP'S VERSION IS DERIVED FROM THE TREE: versionCode is the release number packed as
      # MAJOR * 100000000 + MINOR * 100000 + PATCH (2.1.436 is 200100436), which Android orders
      # for a PATCH up to 99999.
      # No crate compiles the release file, so a train rebuilds no binary.
      appRelease = builtins.readFile ./app/release.toml;
      appVersion =
        let
          line = lib.findFirst (lib.hasPrefix "version = ")
            (throw "flake.nix: no version line in app/release.toml")
            (lib.splitString "\n" appRelease);
        in
        lib.removeSuffix "\"" (lib.removePrefix "version = \"" line);
      appVersionName = "${appVersion}+${self.shortRev or self.dirtyShortRev or "dirty"}";
      appVersionCode =
        let
          part = i: lib.toInt (builtins.elemAt (lib.splitString "." appVersion) i);
        in
        toString (part 0 * 100000000 + part 1 * 100000 + part 2);
    in
    # The host's configuration takes this repo as a `path:` flake input for the NixOS module.
    {
      nixosModules.default = import ./nix/nixos-module.nix;
      nixosModules.suzatary = self.nixosModules.default;

      # What a new user's private repository starts from: `nix flake init -t <this>#user`.
      templates.user = {
        path = ./templates/user;
        description = "A secretary's user repository: its data, and the app it pins";
      };
      templates.default = self.templates.user;
    }
    //
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs {
          inherit system;
          # claude-code is unfree: named, never a blanket allowUnfree.
          config.allowUnfreePredicate = pkg:
            builtins.elem (nixpkgs.lib.getName pkg) [ "claude-code" ];
        };

        # What the background jobs run, without systemd, so `nix run .#web` and the NixOS unit
        # invoke one store path.
        services = import ./nix/services.nix { inherit pkgs; };

        # The mail programs the verbs run, one list for the `.#triage` shell and for `.#suzatary`,
        # which links them at `libexec/suzatary/bin`: the triage pass puts that directory on its
        # model's PATH, so a deploy brings them and no unit's PATH needs them.
        mailTools = with pkgs; [ notmuch isync ];
        mailToolsBin = pkgs.buildEnv {
          name = "suzatary-mail-tools";
          paths = mailTools;
          pathsToLink = [ "/bin" ];
        };

        # The Android portal. It takes `nixpkgs`, not `pkgs`: the SDK is unfree, and nix/apk.nix
        # imports its own pkgs so that permission stays in the one file that needs it.
        apk = import ./nix/apk.nix {
          inherit nixpkgs system;
          src = ./android;
          icon = ./web/static/icon-512.png;
          signScript = ./scripts/sign-apk.sh;
          signSecretsScript = ./scripts/sign-apk-secrets.sh;
          versionCode = appVersionCode;
          versionName = appVersionName;
        };
        # An APK is a function of its PROFILE: the generic one names no deployment; an impure build
        # reads a person's from `SUZATARY_APK_PROFILE`, and fails without it at build time, not
        # evaluation, so `nix flake check` still evaluates every package.
        apkProfile = import ./nix/apk-profile.nix { inherit (nixpkgs) lib; };
        apkNamed =
          build:
          let
            path = builtins.getEnv "SUZATARY_APK_PROFILE";
          in
          if path == "" then
            pkgs.runCommand "suzatary-apk-unnamed" { } ''
              echo "apk: name a profile's TOML file in SUZATARY_APK_PROFILE and build with --impure" >&2
              exit 1
            ''
          else
            build (apkProfile path);

        # The model crates, the application's library (`merge_gate.rs`'s `LIBRARY_CRATES`): each
        # fileset below names the part of each it reads, so a new crate is one word here.
        libraryCrates = [ "address" "base" "record" "release" "store" "skeleton"
          "signatures" "todo" "plan" "held" "memory" "mail" "health" "triage" "services" "grant" "google"
          "connect" "inbox" "taps" "conversations" "lines" "topics" "digest" "stores" "cards" "secretary" "api" ];
        library = part: map (crate: ./app + "/${crate}${part}") libraryCrates;
        # The library crates no wasm module depends on, so a change to one rebuilds no wasm layer
        # (`wasm_closure.rs` checks this list against `cargo metadata`).
        outsideWasm = [ "secretary" "taps" ];
        wasmLibrary = part: map (crate: ./app + "/${crate}${part}") (lib.subtractLists outsideWasm libraryCrates);
        # The test supports their libraries include, of the crates that have one.
        supports = lib.filter builtins.pathExists (library "/tests/support");
        # The other workspace members, but those in `except`: every build names each member's
        # manifest, or cargo cannot load the workspace.
        members = part: except: map (crate: ./app + "/${crate}${part}") (lib.subtractLists except [
          "cli" "os" "io-access" "io-local" "io-typeset" "io-chains" "io-model" "io-mail" "io-sources" "server" "plugin" "plugin-fence" "plugin-ics" "testkit" "script-guards"
          "pages" "wasm" "tooling" ]);

        # THE SOURCE IS `app/` AND THE FILES ITS TESTS READ: a `fileset`, so a briefing, a commit
        # or a document does not change this hash, and `target/` never reaches the store.
        appSrc = lib.fileset.toSource {
          root = ./.;
          fileset = lib.fileset.unions ([
            ./app/Cargo.toml
            ./app/Cargo.lock
            # The plugin worlds the host binds at compile time.
            ./app/wit
            # A test pins the file by which the site vouches for the Android app.
            ./web/static/.well-known/assetlinks.json
            # The app's own stylesheets, which `prodrome pages` writes beside a store's pages.
            ./web/static/look.css
            ./web/static/tokens.css
            ./web/static/style.css
            # THE SAMPLE, NOT THE DEPLOYMENT: `tests/init.rs` pins it as `suzatary init`'s output;
            # the tests that read this box's deployment skip when it is absent, as it is here.
            ./instance.sample.toml
            # The colour roles a picture of a public store is drawn in (`prodrome draw`).
            ./tokens.typ
          ] ++ members "" [ ] ++ library "");
        };

        # THE BUILD STAMP IS `appSrc`'s hash, so `GET /api/about`'s `build` moves with the
        # binary's inputs, never on a chain write or a doc.
        appSrcBuild = builtins.substring 0 8 (builtins.baseNameOf (toString appSrc));

        # ONE DEPENDENCY BUILD FOR EVERY DERIVATION BELOW, against a dummy copy of the crates, so
        # its hash moves only with `app/Cargo.lock` or the toolchain; restored into `./target`.
        craneLib = crane.mkLib pkgs;
        # The plugins' toolchain: rustup's 1.98.1, nixpkgs' version at this lock, with the
        # wasm32-wasip2 std, whose linker writes the component itself.
        craneWasi = craneLib.overrideToolchain
          ((rust-overlay.lib.mkRustBin { } pkgs).stable."1.98.1".minimal.override {
            targets = [ "wasm32-wasip2" ];
          });
        # Every phase runs INSIDE `app/`: crane's install hook runs `cargo metadata` from the working
        # directory and takes no `--manifest-path`; the tree above stays for the tests' `../../`.
        commonArgs = {
          pname = "suzatary";
          src = appSrc;
          cargoToml = ./app/Cargo.toml;
          cargoLock = ./app/Cargo.lock;
          sourceRoot = "source/app";
          CARGO_TARGET_DIR = "target";
          strictDeps = true;
          cargoVendorDir = dependencies.vendor;
        };
        # THE DEPENDENCY BUILDS DO NOT READ THE RELEASE: the workspace's version is fixed
        # (`app/Cargo.toml`), and the release is a stamp on the binary alone.
        dependencies = import ./nix/deps.nix {
          inherit lib pkgs craneLib;
          lock = ./app/Cargo.lock;
          manifest = ./app/Cargo.toml;
        };
        inherit (dependencies) depsOf;
        cargoArtifacts = depsOf commonArgs;
        appCrate = args: craneLib.buildPackage (commonArgs // { inherit cargoArtifacts; } // args);

        # THE MODEL CRATES ALONE: what the wire's generator and the conformance vectors compile, so
        # an edit to the server, the CLI, a live pin or a crate's integration tests moves neither.
        modelFiles = lib.fileset.unions ([
          ./app/Cargo.toml
          ./app/Cargo.lock
          ./app/wit/schemas
          ./app/todo/examples
          ./app/plugin-ics/plugin.toml
          # `suzatary-api`'s tests build on the kit, which reads `base` and `prodrome-data` alone.
          ./app/testkit/src
          # `topics`' table of every stored act's card reads the stored acts.
          ./app/inbox/tests/acts.golden
        ] ++ members "/Cargo.toml" [ ] ++ library "/Cargo.toml" ++ library "/src" ++ supports);
        modelSrc = lib.fileset.toSource { root = ./.; fileset = modelFiles; };
        # In cargo's own profiles and the generators' own feature sets, since against the release,
        # whole-workspace `cargoArtifacts` they compile every dependency again.
        modelArgs = commonArgs // {
          src = modelSrc;
          CARGO_PROFILE = "";
        };
        # `.#suzatary-model-deps`: the dependencies of the wire's generator (the api crate's unit
        # tests) and of the todo crate's examples, built once per lock and rooted by the merge gate.
        suzatary-model-deps = depsOf (modelArgs // {
          pname = "suzatary-model";
          buildPhaseCargoCommand = "cargo build --locked -p suzatary-todo --examples";
          checkPhaseCargoCommand = "cargo test --locked -p suzatary-api --lib --no-run";
        });
        modelCrate = args: craneLib.buildPackage (modelArgs // { cargoArtifacts = suzatary-model-deps; } // args);

        # No OpenSSL; `doCheck` is off, as the laws are the merge gate's `test` step. IT DOES NOT
        # READ THE RELEASE, so a release commit recompiles nothing (scripts/release-free.sh).
        suzatary-bin = appCrate {
          pname = "suzatary";
          doCheck = false;
          # `SUZATARY_BUILD` is the revision `GET /api/about` shows; a binary cargo built outside
          # the flake says `dev`.
          SUZATARY_BUILD = appSrcBuild;
          meta = {
            description = "Suzatary's binary, without its release; `.#suzatary` installs both";
            mainProgram = "suzatary";
          };
        };

        # THE MERGE TRAIN'S TOOL (`train`, app/tooling), built alone from the flake's pins: the
        # publication's two jobs measure what they push with it, and it runs nothing of the tree.
        toolingSrc = lib.fileset.toSource {
          root = ./.;
          fileset = lib.fileset.unions ([ ./app/Cargo.toml ./app/Cargo.lock ./app/tooling ]
            ++ members "/Cargo.toml" [ "tooling" ] ++ library "/Cargo.toml");
        };
        toolingArgs = commonArgs // {
          pname = "suzatary-tooling";
          src = toolingSrc;
          cargoExtraArgs = "--locked -p suzatary-tooling";
        };
        suzatary-tooling = craneLib.buildPackage (toolingArgs // {
          cargoArtifacts = depsOf toolingArgs;
          doCheck = false;
          meta = {
            description = "The merge train's typed program";
            mainProgram = "train";
          };
        });

        # The binary COPIED (a link would resolve to `suzatary-bin`, which holds no release) beside
        # its release, so a release commit rebuilds this copy alone. The binary finds gitleaks,
        # the mail tools and the design system at these paths, so no unit's PATH needs them.
        suzatary-app = pkgs.runCommand "suzatary-${appVersion}" {
          release = ./app/release.toml;
          rules = ./scripts/secret-rules.toml;
          meta = {
            description = "Suzatary: FPL-driven todos and mail triage over the Prodrome";
            longDescription = "See docs/ARCHITECTURE.md in the Suzatary repository.";
            mainProgram = "suzatary";
          };
        } ''
          mkdir -p $out/bin $out/share/suzatary $out/libexec/suzatary
          cp ${suzatary-bin}/bin/* $out/bin/
          cp $release $out/share/suzatary/release.toml
          cp $rules $out/share/suzatary/secret-rules.toml
          ln -s ${pkgs.gitleaks}/bin/gitleaks $out/libexec/suzatary/gitleaks
          ln -s ${mailToolsBin}/bin $out/libexec/suzatary/bin
          ln -s ${typstPackages} $out/share/suzatary/typst-packages
          ln -s ${suzatary-junk-seed} $out/share/suzatary/junk-seed
          [ "$($out/bin/suzatary --version)" = "suzatary ${appVersion}" ] \
            || { echo "the binary does not read its release file as ${appVersion}" >&2; exit 1; }
        '';

        # `suzatary-dev`: EVERY VERB PLUS THE END-TO-END FIXTURE (every peer one login), as a SECOND
        # DERIVATION, not a flag, which would be a write path for anything that sets an environment
        # variable; `.#suzatary` does not contain the code.
        suzatary-fixture = appCrate {
          pname = "suzatary-fixture";
          doCheck = false;
          cargoExtraArgs = "--features fixture --bin suzatary-dev";
          meta = {
            description = "suzatary-dev: the end-to-end fixture — never deployed";
            mainProgram = "suzatary-dev";
          };
        };

        # THE BROWSER MODULES: `package` compiled to wasm32 from the manifests, the model crates and
        # `crates`, so a server edit rebuilds none; panic locations are remapped off the vendor
        # directory. Three layers: `deps` (third-party crates, both modules; moves with the lock),
        # `libs` (a module's model crates, over empty browser crates) and the module.
        wasmBuilds = {
          optimised = { profile = "wasm-release"; suffix = ""; wasmOpt = true; };
          development = { profile = "wasm-dev"; suffix = "-dev"; wasmOpt = false; };
        };
        browserCrates = [ "wasm" "pages" ];
        wasmSrc = crates: lib.fileset.toSource {
          root = ./.;
          fileset = lib.fileset.unions ([
            ./app/Cargo.toml
            ./app/Cargo.lock
            # The published reading schemas, which the calendar's reader compiles in.
            ./app/wit/schemas
          ] ++ members "/Cargo.toml" [ ] ++ library "/Cargo.toml" ++ wasmLibrary "/src" ++ map (c: ./app + "/${c}") crates);
        };
        wasmLayers = build: let
          inherit (wasmBuilds.${build}) profile suffix;
          cargoBuild = packages: ''
            cargo build --offline --frozen \
              --profile ${profile} --target wasm32-unknown-unknown ${lib.concatMapStringsSep " " (p: "-p ${p}") packages}
          '';
          args = commonArgs // {
            src = wasmSrc [ ];
            CARGO_BUILD_RUSTFLAGS = lib.concatMapStringsSep " "
              (dir: "--remap-path-prefix=${dir}=/build/cargo-vendor-dir") dependencies.registryDirs;
            nativeBuildInputs = [ pkgs.lld ];
            doCheck = false;
          };
          # Exposed so the merge gate can root them: a build-time input no output holds, which a
          # collection of the store takes.
          deps = depsOf (args // {
            pname = "suzatary-wasm" + suffix;
            buildPhaseCargoCommand = cargoBuild [ "suzatary-wasm" "suzatary-pages" ];
          });
        in {
          inherit args cargoBuild deps;
          libs = { pname, package }: craneLib.mkCargoDerivation (args // {
            pname = pname + suffix + "-libs";
            cargoArtifacts = deps;
            postUnpack = lib.concatMapStrings (c: ''
              mkdir -p source/app/${c}/src
              : >source/app/${c}/src/lib.rs
            '') browserCrates;
            buildPhaseCargoCommand = cargoBuild [ package ];
          });
        };
        wasmModule = build: { pname, package, name, crates, description }: let
          inherit (wasmBuilds.${build}) profile wasmOpt suffix;
          layers = wasmLayers build;
          libs = layers.libs { inherit pname package; };
        in {
          inherit libs;
          module = craneLib.mkCargoDerivation (layers.args // {
            pname = pname + suffix;
            src = wasmSrc crates;
            cargoArtifacts = libs;
            # Cargo skips a file older than its artifact, and `libs` built these crates empty.
            postUnpack = lib.concatMapStrings (c: ''
              find source/app/${c} -name '*.rs' -exec touch {} +
            '') crates;
            buildPhaseCargoCommand = layers.cargoBuild [ package ];
            nativeBuildInputs = [ pkgs.lld pkgs.wasm-bindgen-cli_0_2_127 pkgs.binaryen ];
            doInstallCargoArtifacts = false;
            # `wasm-opt -Os` over what bindgen emits, naming the proposals rustc's wasm32 baseline
            # uses, which wasm-opt's default refuses. `SIZES` is the module before and after it.
            installPhaseCommand = ''
              wasm=target/wasm32-unknown-unknown/${profile}/${builtins.replaceStrings ["-"] ["_"] package}.wasm
              features="--enable-bulk-memory --enable-bulk-memory-opt --enable-sign-ext"
              features="$features --enable-nontrapping-float-to-int --enable-mutable-globals"
              features="$features --enable-multivalue --enable-reference-types"
              for target in web nodejs; do
                wasm-bindgen --target "$target" --out-dir "$out/$target" --out-name ${name} "$wasm"
                bound=$(stat -c %s "$out/$target/${name}_bg.wasm")
              '' + lib.optionalString wasmOpt ''
                # shellcheck disable=SC2086
                wasm-opt -Os $features -o "$out/$target/${name}_bg.wasm" "$out/$target/${name}_bg.wasm"
              '' + ''
              done
              printf 'cargo\t%s bytes\nbindgen\t%s bytes\n' "$(stat -c %s "$wasm")" "$bound" | tee "$out/SIZES"
              '' + lib.optionalString wasmOpt ''
              printf 'wasm-opt\t%s bytes\n' "$(stat -c %s "$out/web/${name}_bg.wasm")" | tee -a "$out/SIZES"
            '';
            meta.description = description;
          });
        };
        # The glue keeps the name `prodrome` the loader and the tests fetch.
        prodromeModule = build: wasmModule build {
          pname = "suzatary-wasm";
          package = "suzatary-wasm";
          name = "prodrome";
          crates = [ "wasm" ];
          description = "Suzatary's browser module: the Prodrome's exports at Suzatary's schemas, with the JS glue";
        };
        suzatary-wasm-deps = (wasmLayers "optimised").deps;
        suzatary-wasm-libs = (prodromeModule "optimised").libs;
        suzatary-wasm = (prodromeModule "optimised").module;
        suzatary-wasm-dev-deps = (wasmLayers "development").deps;
        suzatary-wasm-dev-libs = (prodromeModule "development").libs;
        suzatary-wasm-dev = (prodromeModule "development").module;
        viewsModule = build: wasmModule build {
          pname = "suzatary-views-wasm";
          package = "suzatary-pages";
          name = "views";
          crates = [ "pages" ];
          description = "Suzatary's pages as Rust programs, with the JS glue the painter loads";
        };
        suzatary-views-wasm-libs = (viewsModule "optimised").libs;
        suzatary-views-wasm = (viewsModule "optimised").module;
        suzatary-views-wasm-dev-libs = (viewsModule "development").libs;
        suzatary-views-wasm-dev = (viewsModule "development").module;

        # THE PLUGIN HOST'S ADVERSARY: `app/plugin-fence`, each mode trying one of the host's
        # fences (`app/plugin/tests/fence.rs`); `escapee.wasm` also imports a filesystem and a
        # network, which the host must refuse, `mailbox.wasm` a mailbox and `sink.wasm` a sink. Built for
        # wasm32-unknown-unknown and wrapped by `wasm-tools component new`, so no WASI is linked. A test fixture, never loaded.
        suzatary-plugin-fence = craneLib.mkCargoDerivation (commonArgs // {
          pname = "suzatary-plugin-fence";
          src = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions ([
              ./app/Cargo.toml
              ./app/Cargo.lock
              ./app/plugin-fence
              ./app/wit
            ] ++ members "/Cargo.toml" [ "plugin-fence" ] ++ library "/Cargo.toml");
          };
          cargoArtifacts = null;
          nativeBuildInputs = [ pkgs.lld pkgs.wasm-tools ];
          doCheck = false;
          doInstallCargoArtifacts = false;
          buildPhaseCargoCommand = ''
            cargo rustc --offline --frozen --release --target wasm32-unknown-unknown \
              -p suzatary-plugin-fence --crate-type cdylib
            cargo rustc --offline --frozen --release --target wasm32-unknown-unknown \
              -p suzatary-plugin-fence --crate-type cdylib --features escapee --target-dir target/escapee
            cargo rustc --offline --frozen --release --target wasm32-unknown-unknown \
              -p suzatary-plugin-fence --crate-type cdylib --features mailbox --target-dir target/mailbox
            cargo rustc --offline --frozen --release --target wasm32-unknown-unknown \
              -p suzatary-plugin-fence --crate-type cdylib --features sink --target-dir target/sink
          '';
          installPhaseCommand = ''
            mkdir -p "$out"
            wasm-tools component new target/wasm32-unknown-unknown/release/suzatary_plugin_fence.wasm -o "$out/fence.wasm"
            wasm-tools component new target/escapee/wasm32-unknown-unknown/release/suzatary_plugin_fence.wasm -o "$out/escapee.wasm"
            wasm-tools component new target/mailbox/wasm32-unknown-unknown/release/suzatary_plugin_fence.wasm -o "$out/mailbox.wasm"
            wasm-tools component new target/sink/wasm32-unknown-unknown/release/suzatary_plugin_fence.wasm -o "$out/sink.wasm"
            # Its `emit` mode stands in for a calendar: `calendar/` is that bundle, with no tape,
            # which an instance's table pins by digest.
            cp "$src/app/wit/schemas/calendar.schema" "$out/calendar.schema"
            mkdir -p "$out/calendar"
            cp "$out/fence.wasm" "$out/calendar/fence.wasm"
            cp "$out/calendar.schema" "$out/calendar/calendar.schema"
            printf 'name = "calendar"\ncomponent = "fence.wasm"\nschema = "calendar.schema"\n' >"$out/calendar/plugin.toml"
          '';
          meta.description = "The plugin host's fence tests' adversary: four components, never loaded by the app";
        });

        # THE APP'S REFERENCE PLUGINS: `ics.wasm`, the calendar's source, built for wasm32-wasip2;
        # it imports `fetch` and the WASI the host links, and the fence tests load it, so it is
        # held to the adversary's fences.
        suzatary-plugins = craneWasi.mkCargoDerivation (commonArgs // {
          pname = "suzatary-plugins";
          src = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions ([
              ./app/Cargo.toml
              ./app/Cargo.lock
              ./app/plugin-ics
              # The address recogniser and the attendee's name, which the plugin links.
              ./app/address/src
              ./app/wit
            ] ++ members "/Cargo.toml" [ "plugin-ics" ] ++ library "/Cargo.toml");
          };
          cargoArtifacts = null;
          doCheck = false;
          doInstallCargoArtifacts = false;
          buildPhaseCargoCommand = ''
            cargo rustc --offline --frozen --release --target wasm32-wasip2 \
              -p suzatary-plugin-ics --crate-type cdylib
          '';
          installPhaseCommand = ''
            mkdir -p "$out"
            # One directory per bundle, which `release:<bundle>` names: its manifest, its component,
            # the calendar's reading schema it writes, and the tapes `plugin check` replays it over.
            mkdir -p "$out/ics"
            cp "$src/app/plugin-ics/plugin.toml" "$out/ics/plugin.toml"
            cp target/wasm32-wasip2/release/suzatary_plugin_ics.wasm "$out/ics/ics.wasm"
            cp "$src/app/wit/schemas/calendar.schema" "$out/ics/ics.schema"
            cp -r "$src/app/plugin-ics/tapes" "$out/ics/tapes"
          '';
          meta.description = "Suzatary's release bundles, one directory each: ics/, the calendar";
        });
        # THE TAB'S TYPESETTER: Prosopon's `typeset` module with HTML export and the editor (`typeset_bg.wasm`, its brotli file and `SIZES`).
        suzatary-typeset-wasm = prosopon.packages.${system}.typeset-full-wasm;

        suzatary-wire-ts = modelCrate {
          pname = "suzatary-wire-ts";
          doCheck = false;
          # This build phase is a `cargo test`, not a `cargo build`: there is
          # no build log and no binary for crane's post-build hook to install.
          doNotPostBuildInstallCargoBinaries = true;
          buildPhase = ''
            runHook preBuild
            mkdir -p $out
            TS_RS_EXPORT_DIR=$out cargo test --offline -p suzatary-api --lib -- wire::tests::generates
            runHook postBuild
          '';
          installPhase = ''
            runHook preInstall
            test -s $out/wire.ts
            test -s $out/payload.ts
            echo "wire.ts: $(wc -l < $out/wire.ts) lines, payload.ts: $(wc -l < $out/payload.ts)"
            runHook postInstall
          '';
          meta.description = "The TypeScript for Suzatary's wire, generated from suzatary-api";
        };
        # THE BROWSER CRATES' TYPESCRIPT, each printed by one test of its crate from its sources and the model
        # crates', so the wire's own derivation stays the model crates' alone: the pages' boundary
        # (`app/pages/tests/boundary.rs`) and the surface of the tab's core (`app/wasm/src/surface.rs`).
        browserTs = { crate, test, files }: modelCrate {
          pname = "suzatary-${crate}-ts";
          src = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions [ modelFiles (./app + "/${crate}") ];
          };
          doCheck = false;
          doNotPostBuildInstallCargoBinaries = true;
          buildPhase = ''
            runHook preBuild
            mkdir -p $out
            TS_RS_EXPORT_DIR=$out cargo test --offline -p suzatary-${crate} ${test}
            runHook postBuild
          '';
          installPhase = ''
            runHook preInstall
            ${lib.concatMapStringsSep "\n" (file: "test -s $out/${file}") files}
            runHook postInstall
          '';
          meta.description = "The TypeScript generated from suzatary-${crate}";
        };
        suzatary-pages-ts = browserTs { crate = "pages"; test = "--test boundary -- generates"; files = [ "pages.ts" ]; };
        suzatary-wasm-ts = browserTs { crate = "wasm"; test = "--lib -- surface::generates"; files = [ "core.ts" "answers.ts" "machines.ts" "spoken.ts" ]; };
        # THE FRAMEWORK'S TYPESCRIPT, from its input: the five contract files (`viewtree.ts`, `prosopon.ts`, `components.ts`, `sourcefield.ts`, `tileshost.ts`) that `pages.ts`
        # and the web import, and the page runtime (`web/src/prosopon`) `scripts/web-inputs.sh` puts in the checkout.
        suzatary-framework-ts = prosopon.packages.${system}.prosopon-ts;
        suzatary-framework-web = pkgs.runCommand "suzatary-framework-web" { } ''
          mkdir -p $out
          cp -r ${prosopon}/web/src/prosopon/. $out
          chmod -R u+w $out
          # The components' stylesheet is built, each class under the library's prefix, so it comes from the build.
          cp ${suzatary-framework-ts}/components.css $out/
          # The slides' door, which parses markup its own typesetter draws; no page of ours imports it, and the one door for
          # markup here is `web/src/rich.ts`.
          rm $out/typeset.ts
        '';
        suzatary-web-ts = pkgs.symlinkJoin {
          name = "suzatary-web-ts";
          paths = [ suzatary-wire-ts suzatary-pages-ts suzatary-wasm-ts suzatary-framework-ts ];
        };

        # THE FRONTEND BUNDLE, AS A BUILD: content-addressed, so a rebuild in a dev checkout cannot
        # overwrite the bundle a running server serves; `scripts/build-web.sh`'s checks gate it too.
        suzatary-web = pkgs.stdenv.mkDerivation {
          pname = "suzatary-web";
          version = "0";
          # web/ and the one script that builds it, so a todo or a briefing moves no hash.
          src = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions [
              ./web
              ./scripts/build-web.sh
              ./scripts/wasm-ceiling.sh
              ./scripts/web-inputs.sh
              ./scripts/nix-out.sh
              ./scripts/wire.sh
              ./scripts/typst-packages.mjs

              ./scripts/web-static.sh
            ];
          };
          nativeBuildInputs = [ pkgs.esbuild pkgs.typescript pkgs.nodejs_24 pkgs.brotli ];
          SUZATARY_PRODROME_WASM = "${suzatary-wasm}";
          SUZATARY_VIEWS_WASM = "${suzatary-views-wasm}";
          SUZATARY_TYPESET_WASM = "${suzatary-typeset-wasm}";
          SUZATARY_WIRE_TS = "${suzatary-web-ts}";
          SUZATARY_FRAMEWORK_WEB = "${suzatary-framework-web}";
          TYPST_PACKAGE_PATH = "${typstPackages}";
          dontConfigure = true;
          buildPhase = ''
            runHook preBuild
            bash scripts/build-web.sh
            runHook postBuild
          '';
          installPhase = ''
            runHook preInstall
            cp -r web/dist $out
            runHook postInstall
          '';
          meta.description = "Suzatary's web frontend bundle — scripts/build-web.sh, as a derivation";
        };

        # THE WEB TEST'S FPL/SERIES VECTORS, read from the Prodrome's `conformance/*.py` with the
        # crate's own parser (`app/todo/examples/vector_json.rs`), so `web/test/wasm.test.ts` needs
        # no second reader of that grammar; `env`/`json` come from `prodrome-wasm`'s frozen
        # `term-json.json` as they are.
        suzatary-vector-json = modelCrate {
          pname = "suzatary-vector-json";
          doCheck = false;
          # A `cargo run` of an example: nothing for the post-build hook.
          doNotPostBuildInstallCargoBinaries = true;
          buildPhase = ''
            runHook preBuild
            mkdir -p $out
            cargo run --offline -p suzatary-todo --example vector_json -- \
              fpl ${prodrome}/conformance/fpl.py \
              ${prodrome}/wasm/conformance/term-json.json \
              > $out/fpl.json
            cargo run --offline -p suzatary-todo --example vector_json -- \
              series ${prodrome}/conformance/series.py \
              > $out/series.json
            runHook postBuild
          '';
          installPhase = ''
            runHook preInstall
            test -s $out/fpl.json
            test -s $out/series.json
            echo "fpl.json: $(wc -c < $out/fpl.json) bytes; series.json: $(wc -c < $out/series.json) bytes"
            runHook postInstall
          '';
          meta.description = "fpl/series conformance vectors, regenerated from prodrome's own literal grammar for web/test/wasm.test.ts";
        };

        # THE MONTHLY JUNK SWEEP'S CHURN SEED, which `.#suzatary` links at `share/suzatary/junk-seed`
        # so the deployed binary reads its own; `suzatary_triage::mail::junk::normalize_seed_file`
        # is the one normaliser.
        suzatary-junk-seed = appCrate {
          pname = "suzatary-junk-seed";
          doCheck = false;
          doNotPostBuildInstallCargoBinaries = true;
          buildPhase = ''
            runHook preBuild
            mkdir -p $out
            cargo run --offline -p suzatary-triage --example junk_seed -- $out \
              disposable-email-domains ${disposable-email-domains.rev} \
                ${disposable-email-domains}/disposable_email_blocklist.conf \
              blocklistproject-phishing ${blocklist-project.rev} \
                ${blocklist-project}/alt-version/phishing-nl.txt \
              blocklistproject-scam ${blocklist-project.rev} \
                ${blocklist-project}/alt-version/scam-nl.txt \
              blocklistproject-fraud ${blocklist-project.rev} \
                ${blocklist-project}/alt-version/fraud-nl.txt \
              blocklistproject-abuse ${blocklist-project.rev} \
                ${blocklist-project}/alt-version/abuse-nl.txt
            runHook postBuild
          '';
          installPhase = ''
            runHook preInstall
            test -s $out/domains.txt
            test -s $out/sources.txt
            echo "domains.txt: $(wc -l < $out/domains.txt) domains"
            cat $out/sources.txt
            runHook postInstall
          '';
          meta.description = "Suzatary's Junk churn seed: disposable-email-domains + blocklistproject/Lists, normalised into one domains.txt";
        };

        typstPackages = typst-design.lib.packagePath pkgs;

        fontPaths = [
          "${pkgs.libertinus}/share/fonts/opentype"
          # the working document's body face (typst-design): the CV's and the site's.
          "${pkgs.eb-garamond}/share/fonts"
          "${pkgs.font-awesome_5}/share/fonts/truetype"
          "${pkgs.font-awesome_5}/share/fonts/opentype"
          "${pkgs.merriweather}/share/fonts"
          "${pkgs.crimson-pro}/share/fonts"
          "${pkgs.source-serif}/share/fonts"
          "${pkgs.jost}/share/fonts"
          "${pkgs.libre-baskerville}/share/fonts"
          "${pkgs.lato}/share/fonts"
        ];

        # The Rust toolchain app/ builds with, defined once so `.#rust` and `.#triage` cannot drift.
        rustToolchain = {
          # nixpkgs' rustc carries the wasm32 std but not its linker, so `lld` is on PATH.
          packages = with pkgs; [ cargo rustc rustfmt clippy lld mold ];
          RUST_BACKTRACE = "1";
          CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS = "-C link-arg=-fuse-ld=mold";
          CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS = "-C link-arg=-fuse-ld=mold";
        };

        testTools = {
          packages = with pkgs; [ typst poppler-utils ];
          TYPST_FONT_PATHS = pkgs.lib.concatStringsSep ":" fontPaths;
          TYPST_PACKAGE_PATH = "${typstPackages}";
        };

        # The units as directories of files, for settings named as `services.suzatary`'s. The
        # programs are Nix's but for `systemctl` and `tailscale`, which talk to daemons the host
        # runs, so they are the host's.
        checkedSettings = settings: (pkgs.lib.evalModules {
          modules = [ ./nix/options.nix { services.suzatary = settings; } ];
        }).config.services.suzatary;
        hostUnits = settings:
          let
            hostProgram = name: pkgs.linkFarm "host-${name}" { "bin/${name}" = "/usr/bin/${name}"; };
          in
            import ./nix/units.nix {
              inherit pkgs;
              settings = checkedSettings settings;
              host = {
                inherit (pkgs) nix;
                systemd = hostProgram "systemctl";
                tailscale = hostProgram "tailscale";
                environment = {
                  LOCALE_ARCHIVE = "${pkgs.glibcLocales}/lib/locale/locale-archive";
                  TZDIR = "${pkgs.tzdata}/share/zoneinfo";
                };
              };
            };
        # Regular files: `systemctl link` refuses a path that is a link.
        directory = name: texts: pkgs.runCommandLocal name { } "cp -rL ${pkgs.linkFarm "${name}-links"
          (pkgs.lib.mapAttrs (path: pkgs.writeText (baseNameOf path)) texts)} $out";
        # The user's units, and the files only root may put under /etc.
        unitsDirectory = settings:
          let unitFiles = hostUnits settings;
          in directory "suzatary-units" (pkgs.lib.mapAttrs (_: unitFiles.print) unitFiles.units);
        etcDirectory = settings: directory "suzatary-etc" (hostUnits settings).etc;
      in
      {
        packages = {
          roots = services.roots;
          web = services.web;
          # Unsigned: a key in the store is a key published; `nix run .#apk-sign` is the impure half.
          apk-unsigned = apk.unsigned (apkProfile ./android/profile/generic.toml);
          apk-profiled-unsigned = apkNamed apk.unsigned;
          # A spike: the portal joining the tailnet itself through an embedded tsnet node.
          apk-tsnet-unsigned = apkNamed apk.tsnet;
          apk-sign = apk.sign;
          suzatary = suzatary-app;
          inherit suzatary-bin;
          inherit suzatary-tooling;
          # The dependency builds, exposed so a gate can root them: no output keeps them alive.
          suzatary-deps = cargoArtifacts;
          inherit suzatary-wasm-deps suzatary-wasm-libs suzatary-views-wasm-libs suzatary-model-deps;
          inherit suzatary-wasm-dev-deps suzatary-wasm-dev-libs suzatary-views-wasm-dev-libs;
          inherit suzatary-wire-ts;
          inherit suzatary-pages-ts suzatary-wasm-ts suzatary-web-ts;
          inherit suzatary-framework-web suzatary-framework-ts;
          inherit suzatary-web;
          inherit suzatary-vector-json;
          inherit suzatary-wasm;
          inherit suzatary-views-wasm;
          inherit suzatary-wasm-dev suzatary-views-wasm-dev;
          inherit suzatary-plugin-fence;
          inherit suzatary-plugins;
          # THE HOST'S ADMISSION LAWS FOR A PLUGIN'S AUTHOR, the host's own code: `nix run
          # .#plugin-check -- <bundle>` checks a bundle offline over its tapes and reads no
          # deployment. The binary alone, so a substitute holds no mail tool or design system.
          plugin-check = pkgs.writeShellScriptBin "plugin-check" ''
            exec ${suzatary-bin}/bin/suzatary plugin check "$@"
          '' // { meta.mainProgram = "plugin-check"; };
          inherit suzatary-typeset-wasm;
          inherit suzatary-fixture;
          inherit suzatary-junk-seed;
          # The guide, its HTML compiled in the app's closed world and its PDF by typst; no network.
          docs = pkgs.runCommand "suzatary-docs" {
            nativeBuildInputs = [ pkgs.typst ];
            TYPST_FONT_PATHS = lib.concatStringsSep ":" fontPaths;
            TYPST_PACKAGE_PATH = "${typstPackages}";
            guide = ./docs/guide;
            images = ./docs/images;
          } ''
            mkdir -p $out
            ${suzatary-fixture}/bin/suzatary-dev guide --from $guide --out $out
            cp $images/*.png $out/
            typst compile --root $out $out/guide.typ $out/guide.pdf
          '';
        };

        # The merge gate's `nix-module` step builds it; the application's suites are its cargo steps.
        checks = {
          apk-profile = import ./nix/apk-profile-check.nix { inherit nixpkgs system; };
          suzatary-module = import ./nix/module-check.nix {
            inherit nixpkgs system;
            module = self.nixosModules.default;
            # Every cargo build of the workspace reads the vendored lock, so a closure that holds a
            # build of the app holds this.
            workspace = dependencies.vendor;
            anAppBuild = suzatary-junk-seed;
          };
          # systemd reads every unit, all the optional ones included. It only warns of a key or a
          # value it ignores, so any word from it fails.
          suzatary-units = pkgs.runCommand "suzatary-units-verified" { nativeBuildInputs = [ pkgs.systemd ]; } ''
            export XDG_RUNTIME_DIR=$TMPDIR SYSTEMD_UNIT_PATH=${unitsDirectory {
              user = "ada";
              userRepo = "/home/ada/suzatary-data";
              rootsDir = "/home/ada/.local/state/suzatary/roots";
              protonBridge.enable = true;
              vault.enable = true;
              nightlyGate.checkout = "/home/ada/src/suzatary";
            }}:${pkgs.systemd}/example/systemd/user
            said=$(systemd-analyze verify --user --man=no ''${SYSTEMD_UNIT_PATH%%:*}/* 2>&1) && [ -z "$said" ] \
              || { echo "$said"; exit 1; }
            touch $out
          '';
        };

        # A person's user repository builds its own APK from the profile it holds:
        # `inputs.suzatary.lib.<system>.apk { profile = ./apk.toml; }` is the unsigned APK, which that
        # repository's workflow signs with its own key (`apps.apk-sign-secrets`).
        lib.apk = { profile }: apk.unsigned (apkProfile profile);
        # `inputs.suzatary.lib.<system>.units { user = …; userRepo = …; rootsDir = …; }`.
        lib.units = unitsDirectory;
        lib.etc = etcDirectory;
        # `nix run <app>#box -- install`, for a Linux that is not NixOS.
        apps.box = {
          type = "app";
          program = toString (pkgs.writeShellScript "suzatary-box" ''
            exec ${pkgs.bash}/bin/bash ${./scripts/box.sh} ${self} ${system} "$@"
          '');
          meta.description = "Install, roll back or uninstall Suzatary's user units";
        };

        apps.apk-sign = {
          type = "app";
          program = "${apk.sign}/bin/suzatary-sign-apk";
          meta.description = "Sign an unsigned Suzatary APK from $SUZATARY_KEYSTORE";
        };
        apps.apk-sign-secrets = {
          type = "app";
          program = "${apk.signSecrets}/bin/suzatary-sign-apk-secrets";
          meta.description = "Sign an unsigned Suzatary APK with the keystore in $ANDROID_KEYSTORE_B64 and $ANDROID_KEYSTORE_PASSWORD";
        };
        # A first run of the framework: its example application, built and served on localhost by the framework's own flake.
        apps.prosopon-example = prosopon.apps.${system}.prosopon-example;
        apps.default = {
          type = "app";
          program = toString (pkgs.writeShellScript "suzatary" ''
            export SUZATARY_REPO=${self}
            # A new box has no secretspec of its own when `init` asks the secret store.
            export PATH="${pkgs.secretspec}/bin''${PATH:+:$PATH}"
            exec ${suzatary-app}/bin/suzatary "$@"
          '');
          meta.description = "Suzatary, with this source as its code root";
        };

        # `.#rust` is the EDITOR's shell for `app/`.
        devShells.rust = pkgs.mkShell {
          packages = rustToolchain.packages ++ testTools.packages ++ [ pkgs.rust-analyzer ];
          inherit (rustToolchain) RUST_BACKTRACE CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS
            CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS;
          inherit (testTools) TYPST_FONT_PATHS TYPST_PACKAGE_PATH;
        };

        devShells.triage = let
          # The variables a gate's steps read: scripts/train.sh refuses a gate where one came from
          # anywhere else, and reads which are the shell's from SUZATARY_SHELL_SETS.
          sets = {
            inherit (testTools) TYPST_FONT_PATHS TYPST_PACKAGE_PATH;
            inherit (rustToolchain) RUST_BACKTRACE CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS
              CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS;
          };
        in pkgs.mkShell (sets // {
          # scripts/train.sh gates only inside this shell.
          SUZATARY_SHELL = "triage";
          SUZATARY_SHELL_SETS = builtins.concatStringsSep " " (builtins.attrNames sets);
          # The browser's fonts are the shell's: a runner has none, and chromium dies in Skia's font
          # manager with nothing to fall back to; DejaVu Sans alone, so both measure the same text.
          FONTCONFIG_FILE = pkgs.makeFontsConf { fontDirectories = [ pkgs.dejavu_fonts.minimal ]; };
          # A SHELL IS TOOLS, NOT BUILDS: entering it builds nothing of this repository's. Every
          # command runs through it, so the commit-msg hook is wired here, relative for every
          # worktree (→ `hookspath`).
          shellHook = ''
            if git rev-parse --is-inside-work-tree >/dev/null 2>&1 \
               && [ -d scripts/hooks ] \
               && [ "$(git config core.hooksPath 2>/dev/null)" != scripts/hooks ]; then
              git config core.hooksPath scripts/hooks
            fi
          '';
          packages = with pkgs; [
            # esbuild/typescript/nodejs: the TypeScript frontend (web/), with no npm.
            # ⚠️ NO INTERPRETER HERE: decisions over JSON are verbs of the binary.
            # ⚠️ `nodejs_24` BY NAME, not the alias, which moves with nixpkgs: web-test.sh
            # (`--test`, `crypto.subtle`) and web-e2e.sh (a global `WebSocket`) need node 24.
            esbuild typescript nodejs_24
            brotli
            chromium
            openssl curl
            protonmail-bridge pass gnupg  # Proton: Bridge serves localhost IMAP; pass/gnupg back its keyring on this headless box
            secretspec
            wasm-tools
            util-linux
            getent
            gitleaks
            actionlint
            gh git openssh systemdMinimal
          ] ++ mailTools ++ rustToolchain.packages ++ testTools.packages;
        });
      }
    );
}
