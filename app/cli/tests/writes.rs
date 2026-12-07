//! The write surface is exactly the named POSTs and only `POST /api/objects` reaches the chain,
//! checked as this box's own node since these are claims about the router, not identity.

use crate::common;

use common::Fakes;

fn base() -> String {
    let fakes = Fakes::new("writes");
    let deployment = common::deployment([], []);
    common::start(
        std::sync::Arc::new(fakes),
        deployment,
        common::loopback_is_this_box(),
    )
}

/// A GET on any `/api/act/` path is a 405 with `Allow: POST`, never the frontend's index.
#[test]
fn a_get_on_an_act_route_is_405_with_allow_post() {
    let base = base();
    for path in [
        // The removed act verbs must fail loudly for an old client.
        "/api/act/complete",
        "/api/act/cancel",
        "/api/act/reopen",
        "/api/act/confirm",
        "/api/act/add",
        "/api/act/batch",
        "/api/act/device",
        "/api/act/key",
        "/api/act/pair",
        "/api/act/no-such-verb",
    ] {
        let response = common::get(&format!("{base}{path}"));
        assert_eq!(common::status(&response), 405, "{path}");
        assert_eq!(
            response
                .headers()
                .get("allow")
                .and_then(|v| v.to_str().ok()),
            Some("POST"),
            "{path}"
        );
    }
}

/// The router's whole mutating surface, enumerated so a new write is added on purpose; a POST
/// to a read route is 405, which tells "no handler" from "a handler refused".
#[test]
fn nothing_but_the_named_writes_answers_a_post() {
    let base = base();
    for path in [
        "/api/chain",
        "/api/fold",
        "/api/tip",
        "/api/tree",
        "/api/me",
        "/api/about",
        "/api/briefings",
        "/api/mail/inbox",
        "/api/mail/search",
        // The watches' read; its one write is `…/watches/<id>/cancel`.
        "/api/mail/watches",
        "/events",
        // A read whose sibling writes are separate paths.
        "/api/overview",
        // The memory's read; its one write is `…/memory/<id>/forget`.
        "/api/secretary/memory",
        // The record's read; its one write is `…/record/<node>/retract`.
        "/api/secretary/record",
        // A replica's pull of the lines, which the box alone writes.
        "/api/stores/lines/skeleton",
    ] {
        let mut response = common::agent()
            .post(format!("{base}{path}"))
            .send_json(serde_json::json!({}))
            .expect("the request completes");
        assert_eq!(
            common::status(&response),
            405,
            "{path} answered a POST — is it a write nobody decided to add?"
        );
        // Drained because the agent is pooled and a leftover body breaks the next request;
        // read as text because axum's own 405 has an empty body.
        let _ = response.body_mut().read_to_string();
    }
}

/// No CORS or cookie header rides with any answer.
#[test]
fn it_sends_no_cors_or_cookie_headers() {
    let base = base();
    let response = common::get(&format!("{base}/api/chain"));
    assert_eq!(common::status(&response), 200);
    assert!(
        response
            .headers()
            .get("access-control-allow-origin")
            .is_none()
    );
    assert!(response.headers().get("set-cookie").is_none());
}

/// Every API answer says `no-store`, so a phone's HTTP cache keeps no mail and no todo.
#[test]
fn every_answer_carries_the_policy_and_no_api_answer_is_stored() {
    let base = base();
    let header = |response: &ureq::http::Response<ureq::Body>, name: &str| {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    };
    for path in [
        "/api/chain",
        "/api/tip",
        "/api/me",
        "/api/about",
        "/api/mail/inbox",
        "/api/act/device",
    ] {
        let response = common::get(&format!("{base}{path}"));
        assert_eq!(
            header(&response, "content-security-policy").as_deref(),
            Some(suzatary_server::serve::POLICY),
            "{path}"
        );
        assert_eq!(
            header(&response, "cross-origin-opener-policy").as_deref(),
            Some("same-origin"),
            "{path}"
        );
        assert_eq!(
            header(&response, "cache-control").as_deref(),
            Some("no-store"),
            "{path}"
        );
    }
    let shell = common::get(&format!("{base}/"));
    assert_eq!(
        header(&shell, "content-security-policy").as_deref(),
        Some(suzatary_server::serve::POLICY)
    );
    assert_eq!(
        header(&shell, "cross-origin-opener-policy").as_deref(),
        Some("same-origin")
    );
    assert_ne!(header(&shell, "cache-control").as_deref(), Some("no-store"));
    for directive in [
        "default-src 'self'",
        "script-src 'self' 'wasm-unsafe-eval';",
        "style-src-attr 'unsafe-inline';",
        "object-src 'none'",
        "base-uri 'none'",
        "form-action 'none'",
        "frame-ancestors 'none'",
    ] {
        assert!(
            suzatary_server::serve::POLICY.contains(directive),
            "{directive}"
        );
    }
    // Typst's style attributes are the one inline thing a page may carry; no script, no eval.
    assert_eq!(
        suzatary_server::serve::POLICY
            .matches("'unsafe-inline'")
            .count(),
        1
    );
    assert!(!suzatary_server::serve::POLICY.contains("'unsafe-eval'"));
}

/// The device flow's `Consent` constructors each have exactly their named callers.
#[test]
fn the_device_flow_consent_is_claimed_in_exactly_the_named_places() {
    let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("app/cli has a parent")
        .to_path_buf();
    let repo = app.parent().expect("app has a parent").to_path_buf();
    let mut terminal = Vec::new();
    let mut by_tap = Vec::new();
    // `app/io-mail/src/oauth.rs` may claim `given_at_a_terminal` only from its test module.
    let mut oauth_offsets: Vec<usize> = Vec::new();
    let mut oauth_cfg_test_offset: Option<usize> = None;
    let mut walk = vec![app];
    while let Some(dir) = walk.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n == "target") {
                    continue;
                }
                walk.push(path);
                continue;
            }
            // The constructors' own file, and the law that mints a tap over a test chain.
            if path.extension().is_some_and(|e| e == "rs")
                && !path.ends_with("app/mail/src/mail/oauth.rs")
                && !path.ends_with("app/stores/tests/oauth_tap.rs")
            {
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let shown = path
                    .strip_prefix(&repo)
                    .unwrap_or(&path)
                    .display()
                    .to_string();
                // Assembled at runtime so this file's prose does not count itself.
                let at_terminal = ["Consent::", "given_at_a_terminal("].concat();
                let by_a_tap = ["Consent::", "given_by_tap("].concat();
                if shown == "app/io-mail/src/oauth.rs" {
                    oauth_offsets = text.match_indices(&at_terminal).map(|(i, _)| i).collect();
                    oauth_cfg_test_offset = text.find("#[cfg(test)]");
                }
                if text.contains(&at_terminal) {
                    terminal.push(shown.clone());
                }
                if text.contains(&by_a_tap) {
                    by_tap.push(shown);
                }
            }
        }
    }
    terminal.sort();
    by_tap.sort();
    // Exactly these two, since an `.all()` over an empty list would pass silently.
    assert_eq!(
        terminal,
        vec![
            "app/cli/src/commands/mail.rs".to_owned(),
            "app/io-mail/src/oauth.rs".to_owned(),
        ],
        "given_at_a_terminal callers"
    );
    let cfg_test_offset = oauth_cfg_test_offset.expect(
        "app/io-mail/src/oauth.rs has a #[cfg(test)] module — it is where this call must live",
    );
    assert!(
        !oauth_offsets.is_empty(),
        "app/io-mail/src/oauth.rs was counted as a caller but no occurrence was found"
    );
    assert!(
        oauth_offsets.iter().all(|&offset| offset > cfg_test_offset),
        "every given_at_a_terminal( in app/io-mail/src/oauth.rs must sit after its #[cfg(test)] \
         line (offset {cfg_test_offset}), so the only NON-TEST caller stays suzatary auth alone: \
         {oauth_offsets:?}"
    );
    assert_eq!(
        by_tap,
        vec!["app/server/src/secretary/routes.rs".to_owned()],
        "given_by_tap callers"
    );
}

/// A `Tap` is minted only by the route guard from the door's `Trusted` proof, so a route cannot
/// hold one without a device signature the history trusts.
#[test]
fn the_tap_is_minted_only_by_the_guard_from_a_proof() {
    let constructor = ["Tap::", "of("].concat();
    assert_eq!(
        production_callers(&constructor),
        vec!["server/src/serve/guard.rs"],
        "{constructor} callers outside test code"
    );
}

/// A stored request's witness is minted only by the executor, which performs what the store's
/// door took: its pass over the taps and its pass over the asks.
#[test]
fn the_stored_taps_witness_is_minted_only_by_the_executor() {
    let constructor = ["Tap::", "of_stored("].concat();
    assert_eq!(
        production_callers(&constructor),
        vec!["server/src/serve/asking.rs", "server/src/serve/executor.rs"],
        "{constructor} callers outside test code"
    );
}

/// No verb, read or other route reaches a connection edit or a mail delete; the one other edit
/// caller, the Google callback, is admitted only by the state drawn for the tap and its actor,
/// and moves a lieer account only once the grant read its mail.
#[test]
fn the_connection_edits_and_the_mail_delete_are_called_from_the_tap_alone() {
    let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("app/cli has a parent")
        .to_path_buf();
    // Assembled at runtime so this file's prose does not count itself; a method call, so the
    // trait's own declarations and the instance file's pure functions are not callers.
    let edits = [
        [".add_", "connection("].concat(),
        [".remove_", "connection("].concat(),
        [".add_", "origin("].concat(),
    ];
    // An account is what the mail delete is handed; the rendered blocks' forget is not this.
    let forget = [".forget", "(&account"].concat();
    let revoke = [".revoke", "("].concat();
    let mut editing: Vec<String> = Vec::new();
    let mut forgetting: Vec<String> = Vec::new();
    let mut revoking: Vec<String> = Vec::new();
    // The cli's test support holds the fixture, compiled into the dev binary.
    for crate_dir in [
        "base",
        "secretary",
        "api",
        "server",
        "os",
        "io-access",
        "io-local",
        "io-typeset",
        "io-chains",
        "io-model",
        "io-mail",
        "io-sources",
        "cli",
        "plugin",
        "wasm",
        "cli/tests/support",
    ] {
        let root = app.join(crate_dir);
        let mut walk = vec![if crate_dir.contains("tests") {
            root
        } else {
            root.join("src")
        }];
        while let Some(dir) = walk.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk.push(path);
                    continue;
                }
                if path.extension().is_none_or(|e| e != "rs") {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let shown = path
                    .strip_prefix(&app)
                    .unwrap_or(&path)
                    .display()
                    .to_string();
                if edits.iter().any(|needle| text.contains(needle.as_str())) {
                    editing.push(shown.clone());
                }
                if text.contains(&forget) {
                    forgetting.push(shown.clone());
                }
                if text.contains(&revoke) {
                    revoking.push(shown);
                }
            }
        }
    }
    editing.sort();
    forgetting.sort();
    revoking.sort();
    assert_eq!(
        editing,
        [
            "cli/tests/support/fixture.rs",
            "server/src/secretary/routes.rs",
            "server/src/serve/google.rs",
            "server/src/serve/noting.rs",
        ],
        "callers of the connection edits"
    );
    // The mail cache's own tests call it on a scratch root.
    assert_eq!(
        forgetting,
        [
            "cli/src/mail_cache.rs",
            "cli/tests/support/fixture.rs",
            "server/src/secretary/routes.rs",
        ],
        "callers of the mail delete"
    );
    // The token store's own deletion is called by the mail cache alone, under the sync's hold,
    // and by the token store's own tests.
    assert_eq!(
        revoking,
        ["cli/src/mail_cache.rs", "io-mail/src/oauth.rs"],
        "callers of the sign-ins' delete"
    );
}

/// No capability file names [`suzatary_connect::settings::Writes`], so no verb can reach it.
#[test]
fn no_capability_file_ever_names_the_settings_writer() {
    let capability_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("app/cli has a parent")
        .join("base/src/capability");
    let entries = std::fs::read_dir(&capability_dir)
        .unwrap_or_else(|e| panic!("reading {}: {e}", capability_dir.display()));
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("reading {}: {e}", path.display()));
        assert!(
            !text.contains("Writes"),
            "{} names `Writes` — an effect record must never carry the settings write, \
             which would make it reachable from a verb",
            path.display()
        );
    }
}

/// Every `.rs` file under `app/` naming `needle` outside test code: a file under a `tests/`
/// directory, a `tests.rs` module, or past the file's first `#[cfg(test)]` is test code.
fn production_callers(needle: &str) -> Vec<String> {
    let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("app/cli has a parent")
        .to_path_buf();
    let mut callers = Vec::new();
    let mut walk = vec![app.clone(), app.join("cli/tests/support")];
    while let Some(dir) = walk.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if path.is_dir() {
                if name != "target" && name != "tests" {
                    walk.push(path);
                }
                continue;
            }
            if path.extension().is_none_or(|e| e != "rs") || name == "tests.rs" {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let production = text
                .find("#[cfg(test)]")
                .map_or(text.as_str(), |at| &text[..at]);
            if production.contains(needle) {
                callers.push(
                    path.strip_prefix(&app)
                        .unwrap_or(&path)
                        .display()
                        .to_string(),
                );
            }
        }
    }
    callers.sort();
    callers
}

/// A writer's markup has one door, and authoring is its one caller: the routes, the agent's
/// verbs, the secretary's acts and the CLI all reach it through `authoring`.
#[test]
fn the_markup_door_is_opened_by_authoring_alone() {
    let needle = ["MarkupSource::", "checked("].concat();
    assert_eq!(production_callers(&needle), vec!["todo/src/authoring.rs"]);
}

/// Stored bytes are markup without a door only where they are READ: a record's literal, a
/// decision's, and the dev-only fixture's own data.
#[test]
fn stored_markup_is_minted_only_where_it_is_read() {
    let needle = ["MarkupSource::", "from_chain("].concat();
    assert_eq!(
        production_callers(&needle),
        vec![
            "cli/tests/support/fixture.rs",
            "record/src/record.rs",
            "todo/src/decisions/event.rs",
        ]
    );
}

/// This application builds no typst world or library of its own, since a second world would be
/// a second containment to keep in step with the tab's; `Library::Open`, the Prodrome's
/// unrestricted project, is built in the same file, and only the templates (the pages', a public
/// store's picture) name it.
#[test]
fn the_closed_world_is_the_one_world_and_library_built_here() {
    for needle in [
        ["impl World", " for "].concat(),
        ["impl typst::World", " for "].concat(),
        ["Library::", "builder("].concat(),
        ["Library::", "default("].concat(),
    ] {
        assert_eq!(
            production_callers(&needle),
            Vec::<String>::new(),
            "{needle}"
        );
    }
    for needle in [
        ["Project::", "restricted("].concat(),
        ["Project::", "new("].concat(),
    ] {
        assert_eq!(
            production_callers(&needle),
            vec!["io-typeset/src/typeset/mod.rs"],
            "{needle}"
        );
    }
    assert_eq!(
        production_callers(&["Library::", "Open,"].concat()),
        vec![
            "cli/src/commands/prodrome/picture.rs",
            "todo/src/rendering.rs"
        ]
    );
}
