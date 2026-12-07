//! `train live` and `train admit`: the poller of core's merge queue. It keeps nothing that GitHub
//! and the verdict table do not hold, so a second poller or a restart does no harm.

use crate::admitted::Terminal;
use crate::data::Data;
use crate::entries::Entries;
use crate::gate_run::{Depth, Kept, Train, said};
use crate::gating::{Alarm, Plan};
use crate::github::{Gh, GitHub};
use crate::matcher::Matcher;
use crate::oid::Oid;
use crate::outbound::{self, Post, Text};
use crate::poll::{self, Next};
use crate::queue::{self, BASE, Head, Queue};
use crate::settings::Settings;
use crate::supervisor::Event;
use crate::{Ended, Error, Reading, git};

/// Whether a poll posts and judges, or prints what it would and touches nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Touch {
    Dry,
    Post,
}

/// One pass, or a pass every poll interval until a signal.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Polls {
    Once,
    Watch,
}

/// The local names a judged head and core's master are fetched to.
const FETCHED: &str = "refs/train/queue";
const FETCHED_BASE: &str = "refs/train/queue-base";
/// The admitted pull request heads, under `.git/train` (`entries::Entries`).
const ADMITTED: &str = "queue-admitted";

/// One poll: the queue read, the step run, its statuses passed through the door and, unless
/// `touch` is dry, posted. `admitted` says whether the maintainer admitted a pull request's head
/// commit, and `judged` reads the table for a head.
pub(crate) fn poll(
    github: &mut impl GitHub,
    matcher: &Matcher,
    admitted: impl Fn(&Oid) -> bool,
    judged: impl Fn(&Head) -> Result<Reading, Error>,
    touch: Touch,
) -> Result<Next, Error> {
    let queue = Queue::parse(&github.queue()?, admitted)?;
    let readings = queue
        .units
        .iter()
        .map(|unit| Ok((unit.head.commit.clone(), judged(&unit.head)?)))
        .collect::<Result<Vec<_>, Error>>()?;
    let poll = poll::step(&queue, |head| {
        readings
            .iter()
            .find(|(commit, _)| *commit == head.commit)
            .map_or(Reading::Unjudged, |(_, reading)| *reading)
    });
    for posting in &poll.posts {
        let to = Post {
            head: posting.head.commit.clone(),
            state: posting.state,
        };
        let status = outbound::text(
            matcher,
            Text::new(posting.why.to_string(), to),
            "Nothing posted.",
        )?;
        let said = format!(
            "{} on {} ({}): {}",
            queue::state(posting.state),
            posting.head.commit.short(),
            posting.head.branch,
            posting.why
        );
        match touch {
            Touch::Dry => println!("would post {said}"),
            Touch::Post => {
                github.post(&status)?;
                eprintln!("train: posted {said}");
            }
        }
    }
    Ok(poll.next)
}

impl Train {
    pub fn live(&mut self, matcher: &Matcher, touch: Touch, polls: Polls) -> Result<u8, Error> {
        let repo = self.repo()?.to_owned();
        let Some((owner, name)) = repo.split_once('/') else {
            return Err(said(format!("{repo} is not <owner>/<name>.")));
        };
        let mut github = Gh {
            program: self.seams.gh.clone(),
            owner: owner.to_owned(),
            name: name.to_owned(),
        };
        loop {
            match (self.pass(&mut github, matcher, touch), polls) {
                (Ok(()), Polls::Once) => return Ok(0),
                (Err(e), Polls::Once) | (Err(e @ Error::Stopped(_)), Polls::Watch) => {
                    return Err(e);
                }
                (Err(e), Polls::Watch) => eprintln!("train: {e}: the next poll asks again"),
                (Ok(()), Polls::Watch) => {}
            }
            self.sup.wake(self.seams.poll, Alarm::Poll);
            loop {
                match self.sup.recv() {
                    Event::Signal(signal) => return Err(Error::Stopped(signal.as_raw())),
                    Event::Woke(Alarm::Poll) => break,
                    Event::Woke(Alarm::Grace) | Event::Exited { .. } => {}
                }
            }
        }
    }

    /// The queue's ruleset, its status check timeout `timeout` minutes or the least there is.
    pub fn ruleset(&self, timeout: Option<u64>) -> Result<serde_json::Value, Error> {
        let gate = self.seams.gate.clone();
        let mut list =
            std::process::Command::new(gate.unwrap_or_else(|| self.scripts.join("merge-gate.sh")));
        let list = crate::process::out(list.arg("--list"))?;
        let dir = self.state.join("logs");
        let io = |source| Error::Io {
            path: dir.clone(),
            source,
        };
        let mut logs = Vec::new();
        let entries = match std::fs::read_dir(&dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            entries => entries.map_err(io)?.collect(),
        };
        for entry in entries {
            let entry = entry.map_err(io)?;
            let (path, name) = (entry.path(), entry.file_name());
            let name = name.to_string_lossy();
            if name.starts_with("live-") && name.ends_with(".log") {
                logs.push(std::fs::read_to_string(&path).map_err(|source| Error::Io {
                    path: path.clone(),
                    source,
                })?);
            }
        }
        let least = Settings::least(&list, &logs, self.seams.poll)?;
        let settings = Settings::new(timeout.unwrap_or(least), least)?;
        Ok(settings.ruleset())
    }

    pub fn admit(&self, pr: u32, commit: &Oid) -> Result<u8, Error> {
        let Some(terminal) = Terminal::stdin() else {
            return Err(said(
                "a pull request is admitted by a person at a terminal, and stdin is none.",
            ));
        };
        let mut view = std::process::Command::new(&self.seams.gh);
        view.args(["api", &format!("repos/{}/pulls/{pr}", self.repo()?)])
            .args(["--jq", ".head.sha"]);
        let head = Oid::parse(&crate::process::out(&mut view)?)?;
        if head != *commit {
            return Err(said(format!(
                "#{pr}'s head is {head} now, not {commit}: read it again, then admit that."
            )));
        }
        Entries::admit(&self.state.join(ADMITTED), pr, commit, &terminal)?;
        println!("admitted: #{pr} at {}", commit.short());
        Ok(0)
    }

    /// Polls until the step names no head, judging each it names; a head whose run wrote no row,
    /// or the lock held by a train, ends the pass, and the next pass asks again.
    fn pass(&mut self, github: &mut Gh, matcher: &Matcher, touch: Touch) -> Result<(), Error> {
        loop {
            let data = Data::of_checkout(&self.root)?;
            let entries = Entries::read(&self.state.join(ADMITTED))?;
            let admitted = |commit: &Oid| entries.admits(commit);
            let judged = |head: &Head| self.table.head(&head.tree, &head.commit, &data);
            let next = poll(github, matcher, admitted, judged, touch)?;
            let Next::Judge(head) = next else {
                return Ok(());
            };
            let short = head.commit.short();
            if touch == Touch::Dry {
                println!(
                    "would judge {short} ({}) at the stores' digest {}",
                    head.branch,
                    data.short()
                );
                return Ok(());
            }
            match self.holder("live").take() {
                Err(Error::Busy(holder)) => {
                    eprintln!(
                        "train: a train holds the lock ({holder}): {short} waits for the next poll"
                    );
                    return Ok(());
                }
                taken => self.lock = Some(taken?),
            }
            let ended = self.judge(&head, data, &entries);
            self.lock = None;
            if let Ended::Unjudged = ended? {
                eprintln!(
                    "train: the live half gave no verdict on {short}: the next poll asks again"
                );
                return Ok(());
            }
        }
    }

    /// The live half of `head`, fetched from its queue branch alone (never a pull request's), in
    /// the train's worktree; it writes the head's row at `data`. Each merge between core's master
    /// and the head must merge a pull request head the maintainer admitted, whatever the poll's
    /// answer said, or nothing runs.
    fn judge(&mut self, head: &Head, data: Data, entries: &Entries) -> Result<Ended, Error> {
        self.environment("live")?;
        let branch = format!(
            "+refs/heads/gh-readonly-queue/{BASE}/{}:{FETCHED}",
            head.branch
        );
        let base = format!("+refs/heads/{BASE}:{FETCHED_BASE}");
        if !git::act(&["fetch", "--quiet", "--no-tags", "core", &branch, &base])? {
            return Err(Error::Unrun(format!(
                "core's queue branch {} could not be fetched.",
                head.branch
            )));
        }
        if git::commit(FETCHED)? != head.commit {
            eprintln!(
                "train: {} moved since the poll: the next poll reads it again",
                head.branch
            );
            return Ok(Ended::Unjudged);
        }
        let range = [FETCHED, &format!("^{FETCHED_BASE}")];
        let merges =
            git::out(&[&["rev-list", "--first-parent", "--parents"][..], &range].concat())?;
        for merge in merges.lines() {
            match merge.split(' ').collect::<Vec<_>>()[..] {
                [_, _, change] if entries.admits(&Oid::parse(change)?) => {}
                _ => {
                    return Err(said(format!(
                        "{} holds {merge}, which merges no pull request head the maintainer \
                         admitted (train admit): nothing runs.",
                        head.branch
                    )));
                }
            }
        }
        eprintln!(
            "train: judging {} ({}) at the stores' digest {}",
            head.commit.short(),
            head.branch,
            data.short()
        );
        self.depth = Depth::Kept(Kept::Selective, data);
        let ran = self.run(Plan::live(head.commit.clone()))?;
        let [_, live] = ran.ended;
        Ok(live)
    }
}

#[cfg(test)]
mod tests {
    use super::{Touch, poll};
    use crate::github::GitHub;
    use crate::matcher::Matcher;
    use crate::outbound::Checked;
    use crate::poll::Next;
    use crate::public_tree::Script;
    use crate::{Error, Outcome, Reading};

    /// A recorded answer, and the `gh` arguments of each status posted.
    struct Recorded {
        answer: String,
        posted: Vec<Vec<String>>,
    }

    impl GitHub for Recorded {
        fn queue(&mut self) -> Result<String, Error> {
            Ok(self.answer.clone())
        }

        fn post(&mut self, status: &Checked) -> Result<(), Error> {
            self.posted.push(status.status("example/core"));
            Ok(())
        }
    }

    /// `train live --dry` posts nothing, and a poll that posts sends statuses alone: each write
    /// is a commit status on a queue head, which `Checked::status` alone builds.
    #[test]
    fn a_dry_poll_posts_nothing_and_a_poll_posts_only_statuses() {
        let clean = Script::stub("/bin/true".into());
        let matcher = Matcher::stub("/bin/false".into(), &clean);
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/queue/three.json");
        let answer = std::fs::read_to_string(path).expect("a recorded answer");
        let unadmitted = crate::oid::Oid::parse(&format!("{:0>40}", "e2")).expect("an oid");
        let admitted = |head: &crate::oid::Oid| *head != unadmitted;
        let judged = |_: &crate::queue::Head| Ok(Reading::Agreed(Outcome::Green));
        for touch in [Touch::Dry, Touch::Post] {
            let mut github = Recorded {
                answer: answer.clone(),
                posted: Vec::new(),
            };
            let next = poll(&mut github, &matcher, admitted, judged, touch).expect("a poll");
            assert_eq!(next, Next::Idle);
            let want = match touch {
                Touch::Dry => 0,
                Touch::Post => 3,
            };
            assert_eq!(github.posted.len(), want, "{touch:?}");
            for args in &github.posted {
                assert_eq!(args[..3], ["api", "--silent", "-X"]);
                assert_eq!(args[3], "POST");
                assert!(
                    args[4].starts_with("repos/example/core/statuses/"),
                    "{args:?}"
                );
                assert!(args.contains(&"context=live".to_owned()));
            }
        }
    }
}
