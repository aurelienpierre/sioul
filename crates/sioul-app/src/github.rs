// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! GitHub's notification mail, tied to its issue's task (docs/github.md):
//! the issues themselves come through the GitHub extension's door now
//! (`extensions`); the mail stays the core's to read, since mail never
//! crosses into an extension's sandbox.

use sioul_core::config::Config;
use sioul_core::github;
use sioul_core::links::{self, LocalLinks};
use sioul_core::porch;
use sioul_core::trust::Trust;
use std::path::PathBuf;

/// The first bytes of a message read to tell whether it may be GitHub's.
const HEAD: usize = 16 << 10;

/// GitHub's notification mail, tied to the task, in any list, whose link is
/// its issue's address (`github::task_of_issue`), and to that task's first
/// project. Mail about an issue that is not one of the person's tasks makes
/// nothing; nor does a message that only claims to come from GitHub: its
/// signature must say so, as the Porch judges it, or anyone could slip a
/// message into a project. Only messages whose first bytes name GitHub's
/// sender are judged.
pub(crate) fn tie_mail(config: &Config, files: &[PathBuf], ties: &mut LocalLinks) {
    let head = |path: &PathBuf| crate::files::read_head(path, HEAD).unwrap_or_default();
    let maybe: Vec<PathBuf> = files.iter().filter(|path| github::may_be_from_github(&head(path))).cloned().collect();
    if maybe.is_empty() {
        return;
    }
    let senders = porch::Senders::load(config);
    let judged = porch::judge(&maybe, &config.mail_sources(), None, &porch::KnownSenders::default(), &senders, sioul_core::zone::now().timestamp().as_second());
    let mut tasks: Option<Vec<sioul_core::tasks::Task>> = None;
    for card in judged.into_iter().filter(|t| t.trust == Trust::Verified).map(|t| t.card) {
        let (Some((repo, number)), Some(mid)) = (github::thread_of(&card), card.message_id.as_deref()) else { continue };
        let tasks = tasks.get_or_insert_with(|| sioul_core::tasks::all(&sioul_core::zone::current()));
        let Some(task) = github::task_of_issue(tasks, &repo, number) else { continue };
        ties.add(&links::mail_uri(mid), &links::task_uri(&task.uid), "link");
        if let Some(project) = task.projects.first() {
            ties.add(&links::mail_uri(mid), &links::project_uri(project), "project");
        }
    }
}
