//! `train core-settings`: the settings that let core (the public repository) run the gate and its
//! merge queue, set once by the operator at a terminal. Idempotent. Only an administrator may move
//! master, else a gate branch's workflow could move master and run its own code beside the cache
//! token, and the token goes to GitHub on stdin, so it is in no argument, file or printed line.
//!
//! Every call goes through [`Hub`], which names a read and a write apart, so `--dry` sends the
//! reads and prints the writes by what each call is, never by reading its arguments.

use crate::Error;
use crate::live::Touch;
use crate::settings::RULESET;
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};

/// The workflows that run in core; the CLI's guard holds the list to their own `on:` and `if:`.
pub const CORE_WORKFLOWS: [&str; 4] = [
    "gate.yml",
    "gate-passes.yml",
    "gate-store.yml",
    "publication.yml",
];
/// The ruleset under which only an administrator may move master.
const UPDATE_RULES: &str = "master-updates-admin-only";
/// The environment that holds the cache token, which a run on master alone enters.
const ENVIRONMENT: &str = "cachix";
const TOKEN: &str = "CACHIX_AUTH_TOKEN";

/// Core's merge queue, left as it is, set in shadow with its ruleset, or deleted.
pub enum Queue {
    Untouched,
    Shadow(Value),
    Off,
}

/// The token, which no print can show.
pub(crate) struct Token(String);

/// What the operator asked of the settings.
pub struct Settle {
    pub repo: String,
    pub queue: Queue,
}

/// `gh`, by what a call does to GitHub.
pub(crate) trait Hub {
    fn read(&mut self, args: &[&str]) -> Result<String, Error>;
    fn write(&mut self, args: &[&str], body: Option<&Value>) -> Result<(), Error>;
    /// `name` as a secret of `environment`, its value read only when it is to be sent.
    fn set_secret(
        &mut self,
        repo: &str,
        environment: &str,
        name: &str,
        value: &mut dyn FnMut() -> Result<Token, Error>,
    ) -> Result<(), Error>;
}

/// `gh`, logged in as an administrator of core.
pub(crate) struct Gh;

/// A hub that sends the reads and prints each write instead of sending it, and reads no secret.
pub(crate) struct Dry<H>(pub(crate) H);

fn gh(args: &[&str]) -> Command {
    let mut gh = Command::new("gh");
    gh.args(args);
    gh
}

/// `word` as a shell would take it back.
fn quoted(word: &str) -> String {
    if !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_./:=@%+,-".contains(c))
    {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

impl<H: Hub> Hub for Dry<H> {
    fn read(&mut self, args: &[&str]) -> Result<String, Error> {
        self.0.read(args)
    }

    fn write(&mut self, args: &[&str], body: Option<&Value>) -> Result<(), Error> {
        let words: Vec<String> = args.iter().map(|word| quoted(word)).collect();
        println!("core-settings: would run: gh {}", words.join(" "));
        if let Some(body) = body {
            for line in serde_json::to_string_pretty(body)
                .unwrap_or_default()
                .lines()
            {
                println!("core-settings:     {line}");
            }
        }
        Ok(())
    }

    fn set_secret(
        &mut self,
        _: &str,
        _: &str,
        _: &str,
        _: &mut dyn FnMut() -> Result<Token, Error>,
    ) -> Result<(), Error> {
        println!("core-settings: would set it from secretspec, on stdin (--dry reads no secret)");
        Ok(())
    }
}

impl Hub for Gh {
    fn read(&mut self, args: &[&str]) -> Result<String, Error> {
        crate::process::out(&mut gh(args))
    }

    fn write(&mut self, args: &[&str], body: Option<&Value>) -> Result<(), Error> {
        let mut cmd = gh(args);
        match body {
            None => crate::process::out(&mut cmd).map(|_| ()),
            Some(body) => piped(&mut cmd, &body.to_string()),
        }
    }

    fn set_secret(
        &mut self,
        repo: &str,
        environment: &str,
        name: &str,
        value: &mut dyn FnMut() -> Result<Token, Error>,
    ) -> Result<(), Error> {
        let token = value()?;
        let args = ["secret", "set", name, "--env", environment, "--repo", repo];
        piped(&mut gh(&args), &token.0)
    }
}

/// `cmd` run with `text` on its stdin.
fn piped(cmd: &mut Command, text: &str) -> Result<(), Error> {
    let program = cmd.get_program().to_string_lossy().into_owned();
    let failed = |why: String| Error::Run {
        command: program.clone(),
        why,
    };
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| failed(e.to_string()))?;
    child
        .stdin
        .take()
        .ok_or_else(|| failed("no stdin".into()))?
        .write_all(text.as_bytes())
        .map_err(|e| failed(e.to_string()))?;
    let status = child.wait().map_err(|e| failed(e.to_string()))?;
    if status.success() {
        Ok(())
    } else {
        Err(failed(format!("exited {status}")))
    }
}

fn say(text: &str) {
    println!("core-settings: {text}");
}

/// The tab-separated rows of a `--jq` answer.
fn rows(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.lines().map(|line| line.split('\t').collect())
}

fn read_token() -> Result<Token, Error> {
    let said = crate::process::out(Command::new("secretspec").args([
        "get",
        TOKEN,
        "--file",
        "secretspec.toml",
        "--reason",
        "core-settings: the publication's Cachix push token",
    ]))
    .map_err(|_| {
        Error::Said(format!(
            "secretspec has no {TOKEN}: secretspec set {TOKEN}, then run this again"
        ))
    })?;
    if said.is_empty() {
        return Err(Error::Said(format!(
            "secretspec's {TOKEN} is empty: nothing set"
        )));
    }
    Ok(Token(said))
}

/// The ruleset under which only an administrator may move master: no workflow, whatever it asks
/// for, can move master to run code of its own in the publication.
fn update_rules() -> Value {
    json!({
        "name": UPDATE_RULES,
        "target": "branch",
        "enforcement": "active",
        "conditions": {"ref_name": {"include": ["refs/heads/master"], "exclude": []}},
        "rules": [{"type": "update"}],
        "bypass_actors": [{"actor_type": "RepositoryRole", "actor_id": 5, "bypass_mode": "always"}],
    })
}

/// The id of the ruleset called `name`, if core has it.
fn ruleset_id(hub: &mut impl Hub, repo: &str, name: &str) -> Result<Option<String>, Error> {
    let jq = format!(".[] | select(.name == \"{name}\") | .id");
    let id = hub.read(&["api", &format!("repos/{repo}/rulesets"), "--jq", &jq])?;
    Ok((!id.is_empty()).then_some(id))
}

/// The ruleset `body` named as it names itself, created or replaced.
fn put_ruleset(hub: &mut impl Hub, repo: &str, body: &Value) -> Result<(), Error> {
    let name = body["name"].as_str().unwrap_or_default();
    let path = format!("repos/{repo}/rulesets");
    match ruleset_id(hub, repo, name)? {
        Some(id) => hub.write(
            &[
                "api",
                "--silent",
                "-X",
                "PUT",
                &format!("{path}/{id}"),
                "--input",
                "-",
            ],
            Some(body),
        ),
        None => hub.write(
            &["api", "--silent", "-X", "POST", &path, "--input", "-"],
            Some(body),
        ),
    }
}

fn actions(hub: &mut impl Hub, repo: &str) -> Result<(), Error> {
    say(&format!(
        "Actions on in {repo}, GitHub's actions and the two Nix actions alone"
    ));
    let at = |tail: &str| format!("repos/{repo}/actions/permissions{tail}");
    hub.write(
        &[
            "api",
            "--silent",
            "-X",
            "PUT",
            &at(""),
            "-F",
            "enabled=true",
            "-f",
            "allowed_actions=selected",
        ],
        None,
    )?;
    hub.write(
        &[
            "api",
            "--silent",
            "-X",
            "PUT",
            &at("/selected-actions"),
            "-F",
            "github_owned_allowed=true",
            "-F",
            "verified_allowed=false",
            "-f",
            "patterns_allowed[]=cachix/install-nix-action@*",
            "-f",
            "patterns_allowed[]=nix-community/cache-nix-action/restore@*",
            "-f",
            "patterns_allowed[]=nix-community/cache-nix-action/save@*",
        ],
        None,
    )?;
    say("the runs' token reads only");
    hub.write(
        &[
            "api",
            "--silent",
            "-X",
            "PUT",
            &at("/workflow"),
            "-f",
            "default_workflow_permissions=read",
            "-F",
            "can_approve_pull_request_reviews=false",
        ],
        None,
    )?;
    say("an outside contributor's run waits for an approval");
    hub.write(
        &[
            "api",
            "--silent",
            "-X",
            "PUT",
            &at("/fork-pr-contributor-approval"),
            "-f",
            "approval_policy=all_external_contributors",
        ],
        None,
    )
}

/// The core workflows on and every other off.
fn workflows(hub: &mut impl Hub, repo: &str) -> Result<(), Error> {
    say(&format!(
        "{} on, every other workflow off",
        CORE_WORKFLOWS.join(" ")
    ));
    let listed = hub.read(&[
        "api",
        "--paginate",
        &format!("repos/{repo}/actions/workflows"),
        "--jq",
        r#".workflows[] | "\(.id)\t\(.path)\t\(.state)""#,
    ])?;
    for row in rows(&listed) {
        let [id, path, state] = row[..] else {
            return Err(Error::Malformed(format!(
                "a workflow row of {} words",
                row.len()
            )));
        };
        let runs = CORE_WORKFLOWS.contains(&path.trim_start_matches(".github/workflows/"));
        let active = state == "active";
        if runs != active {
            let (change, word) = if runs {
                ("enable", "on")
            } else {
                ("disable", "off")
            };
            let at = format!("repos/{repo}/actions/workflows/{id}/{change}");
            hub.write(&["api", "--silent", "-X", "PUT", &at], None)?;
            say(&format!("  {path} {word}"));
        }
    }
    Ok(())
}

/// The environment the cache token lives in, entered by a run on master alone, and the token in it.
fn cache_token(
    hub: &mut impl Hub,
    repo: &str,
    token: &mut dyn FnMut() -> Result<Token, Error>,
) -> Result<(), Error> {
    say(&format!(
        "the environment {ENVIRONMENT}, which a run on master alone enters"
    ));
    let at = format!("repos/{repo}/environments/{ENVIRONMENT}");
    let policy = json!({"deployment_branch_policy": {"protected_branches": false, "custom_branch_policies": true}});
    hub.write(
        &["api", "--silent", "-X", "PUT", &at, "--input", "-"],
        Some(&policy),
    )?;
    let policies = format!("{at}/deployment-branch-policies");
    let listed = hub.read(&[
        "api",
        &policies,
        "--jq",
        r#".branch_policies[] | "\(.id)\t\(.type // "branch")\t\(.name)""#,
    ])?;
    let mut master = false;
    for row in rows(&listed) {
        let [id, kind, name] = row[..] else {
            return Err(Error::Malformed(format!(
                "a policy row of {} words",
                row.len()
            )));
        };
        if (kind, name) == ("branch", "master") {
            master = true;
        } else {
            hub.write(
                &[
                    "api",
                    "--silent",
                    "-X",
                    "DELETE",
                    &format!("{policies}/{id}"),
                ],
                None,
            )?;
            say(&format!("  the {kind} {name} may no longer enter it"));
        }
    }
    if !master {
        hub.write(
            &[
                "api",
                "--silent",
                "-X",
                "POST",
                &policies,
                "-f",
                "name=master",
                "-f",
                "type=branch",
            ],
            None,
        )?;
    }
    say(&format!(
        "the secret {TOKEN}, from secretspec, in the environment {ENVIRONMENT}"
    ));
    hub.set_secret(repo, ENVIRONMENT, TOKEN, token)?;
    let names = hub.read(&[
        "secret", "list", "--app", "actions", "--repo", repo, "--json", "name", "--jq", ".[].name",
    ])?;
    if names.lines().any(|name| name == TOKEN) {
        hub.write(
            &[
                "secret", "delete", TOKEN, "--app", "actions", "--repo", repo,
            ],
            None,
        )?;
        say("  the repository's own copy deleted");
    }
    Ok(())
}

fn merge_queue(hub: &mut impl Hub, repo: &str, queue: &Queue) -> Result<(), Error> {
    match queue {
        Queue::Untouched => {}
        Queue::Shadow(ruleset) => {
            say(&format!(
                "the ruleset {RULESET}: the merge queue on, the status live not required"
            ));
            put_ruleset(hub, repo, ruleset)?;
        }
        Queue::Off => {
            say(&format!(
                "the ruleset {RULESET} deleted: the merge queue off"
            ));
            if let Some(id) = ruleset_id(hub, repo, RULESET)? {
                hub.write(
                    &[
                        "api",
                        "--silent",
                        "-X",
                        "DELETE",
                        &format!("repos/{repo}/rulesets/{id}"),
                    ],
                    None,
                )?;
            }
        }
    }
    Ok(())
}

/// Core's settings made as `settle` asks. Nothing is set where the repository is private, whose
/// runners are not free.
pub(crate) fn settle_with(
    hub: &mut impl Hub,
    settle: &Settle,
    token: &mut dyn FnMut() -> Result<Token, Error>,
) -> Result<(), Error> {
    let repo = &settle.repo;
    let visibility = hub.read(&[
        "repo",
        "view",
        repo,
        "--json",
        "visibility",
        "-q",
        ".visibility",
    ])?;
    if visibility != "PUBLIC" {
        return Err(Error::Said(format!(
            "{repo} is not public, so its runners are not free: nothing set"
        )));
    }
    actions(hub, repo)?;
    workflows(hub, repo)?;
    // The train's publish pushes as the owner, an administrator; a run's token never is one.
    // Core's fast-forward ruleset is left as it is.
    say(&format!(
        "the ruleset {UPDATE_RULES}, under which only an administrator may move master"
    ));
    put_ruleset(hub, repo, &update_rules())?;
    cache_token(hub, repo, token)?;
    merge_queue(hub, repo, &settle.queue)?;
    say("done");
    Ok(())
}

/// Core's settings made as `settle` asks, with `gh` and secretspec; sends no write when `touch` is dry.
pub fn run(settle: &Settle, touch: Touch) -> Result<u8, Error> {
    if touch == Touch::Post && crate::admitted::Terminal::stdin().is_none() {
        return Err(Error::Said(
            "the operator runs this at a terminal, once; it is never run by a script.".into(),
        ));
    }
    match touch {
        Touch::Post => settle_with(&mut Gh, settle, &mut read_token)?,
        Touch::Dry => settle_with(&mut Dry(Gh), settle, &mut read_token)?,
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::Fake;

    fn core(queue: Queue) -> (Fake, Settle) {
        let mut hub = Fake::default();
        hub.says.insert("repo view".into(), "PUBLIC".into());
        hub.says.insert(
            "actions/workflows".into(),
            "1\t.github/workflows/gate.yml\tdisabled_manually\n2\t.github/workflows/apk.yml\tactive\n".into(),
        );
        hub.says.insert(
            "deployment-branch-policies --jq".into(),
            "7\tbranch\tmaster\n8\tbranch\tgate/x\n".into(),
        );
        hub.says.insert("secret list".into(), format!("{TOKEN}\n"));
        (
            hub,
            Settle {
                repo: "example/core".into(),
                queue,
            },
        )
    }

    /// Master moves only for an administrator, and the cache token is held by the one
    /// environment that a run on master alone enters, so no workflow can move master or reach the
    /// token with code of its own.
    #[test]
    fn only_an_administrator_moves_master_and_only_master_reaches_the_token() {
        let (mut hub, settle) = core(Queue::Untouched);
        settle_with(&mut hub, &settle, &mut || Ok(Token("secret".into()))).expect("settled");
        let log = hub.logged();
        let rules = log
            .iter()
            .find(|call| call.contains("rulesets --input"))
            .expect("the ruleset");
        for part in [
            r#""rules":[{"type":"update"}]"#,
            r#""ref_name":{"exclude":[],"include":["refs/heads/master"]}"#,
            r#""bypass_actors":[{"actor_id":5,"actor_type":"RepositoryRole","bypass_mode":"always"}]"#,
        ] {
            assert!(rules.contains(part), "{part} in {rules}");
        }
        assert!(
            log.iter()
                .any(|call| call.ends_with("deployment-branch-policies/8")),
            "{log:?}"
        );
        assert!(
            !log.iter()
                .any(|call| call.ends_with("deployment-branch-policies/7"))
        );
        assert!(log.contains(&format!("secret {TOKEN} in {ENVIRONMENT}")));
        assert!(
            log.iter()
                .any(|call| call.starts_with("write secret delete")),
            "the repository's own copy goes"
        );
        assert!(log.iter().any(|call| call.contains("workflows/1/enable")));
        assert!(log.iter().any(|call| call.contains("workflows/2/disable")));
    }

    /// A private repository is left alone, whose runners are not free.
    #[test]
    fn a_private_repository_is_left_alone() {
        let (mut hub, settle) = core(Queue::Untouched);
        hub.says.insert("repo view".into(), "PRIVATE".into());
        settle_with(&mut hub, &settle, &mut || Ok(Token("secret".into()))).expect_err("refused");
        assert!(
            hub.logged().iter().all(|call| call.starts_with("read")),
            "{:?}",
            hub.logged()
        );
    }

    /// `--dry` sends the reads and no write, and never reads the secret.
    #[test]
    fn a_dry_run_sends_no_write_and_reads_no_secret() {
        let (hub, settle) = core(Queue::Off);
        let mut dry = Dry(hub);
        settle_with(&mut dry, &settle, &mut || panic!("the secret was read")).expect("settled");
        assert!(
            dry.0.logged().iter().all(|call| call.starts_with("read")),
            "{:?}",
            dry.0.logged()
        );
    }
}
