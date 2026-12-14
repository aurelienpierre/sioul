# GitHub: issues and pull requests as tasks, through an extension

GitHub's issues and pull requests now come through the **GitHub extension** (Settings ▸ Extensions), on the tasks' door every extension may use ([extensions.md](extensions.md#where-tasks-go-a-task-list-of-the-persons-own)). Sioul 0.1.0 and before had a connector of its own, switched on in Tasks ⚙ ▸ Code; it has left the code, and what someone who used it had moves to the extension on Enable, binding the same tasks rather than copying them (below, "The move").

What stays in the core is the reading of GitHub's notification mail: an extension never receives mail, since its sandbox can reach its hosts.

## What comes

The extension (`github/` in the extensions' repository) reads with a fine-grained token that reads issues and pull requests, nothing more, and hands back four sets of tasks, each written only when it has a list in Settings ▸ Extensions ("Not brought" otherwise):

| Set | What it holds |
|---|---|
| `assigned`, "Assigned to you" | issues and pull requests whose assignees include you |
| `reviews`, "Reviews asked of you" | pull requests whose review is asked of you by name |
| `authored`, "Opened by you" | your own issues and pull requests, while open |
| `mentioned`, "Mentioning you" | where someone wrote your name |

An issue found by two sets is one task, in the list of the first set that has one. Its labels, who it is assigned to and why it is yours are shown on the task's card under "From GitHub"; its link is among its ties. Your projects' routes place a new task as they place mail, on the subject `[owner/repo] Title`: a route on the words `[owner/repo]` takes a repository's issues. A route that names GitHub's sender (`notifications@github.com`, or the domain github.com) places its mail still, but no new task: the move says which projects have one.

What the service owns and what you do is the tasks' door's rule ([extensions.md](extensions.md#where-tasks-go-a-task-list-of-the-persons-own)): open, done or dropped follows GitHub only when GitHub's state changes; a title, notes or a date you changed stay yours; what you add stays; an issue no longer yours is dropped here once, never deleted. Nothing is written to GitHub.

## Its mail

GitHub's notification mail is tied, as it arrives, to the task in any list whose link is that issue's address (`https://github.com/owner/repo/issues/12`, or `/pull/12`: GitHub sends one to the other), and to that task's first project (`github::task_of_issue`, the window's `github::tie_mail`). It finds the tasks Sioul's own connector made, the extension's, and a task you made by hand with that link, alike. The message must be proven from `notifications@github.com` by its signature, as the Porch judges it (`Trust::Verified`); only messages whose first bytes name that sender are judged. The issue is the thread's root, read from `In-Reply-To`, else `Message-ID` (`<owner/repo/issues/12@github.com>`, `<owner/repo/pull/7/c345@github.com>`, `<owner/repo/issue/5/issue_event/6@github.com>`): forms seen in GitHub's mail, not documented by GitHub. Mail about an issue that is not one of your tasks makes nothing. The reply address GitHub puts in `To` (replying to it posts as you) is never shown, logged or exported.

## The move

On a device whose shared settings still say `[github] enabled = true` (Sioul's own connector was on), Tasks ⚙ ▸ Code shows one line, "GitHub now comes as an extension.", with **Enable**, and the Porch says it once. Until then the tasks stay as they are and are no longer refreshed: nothing is lost. Enable (there, or the extension's own on Settings ▸ Extensions, on any device) moves what the connector had (`extensions::begin_move`, `finish_move`; `sioul_core::github`):

1. Each set the connector's switches brought (`assigned`, `reviews`, `created` → `authored`, `mentioned`) gets the list "GitHub" (`local/github`) when this device holds it, unless a list is chosen for it already; never made for it (the hard rule of 3 December 2026): on a device without it, each set waits on the extension's page for a list chosen, or a new one under the name typed. The lists are given before the extension is recorded as enabled here (`enabled_after_move`): a Sioul quit in between leaves the lists given and the extension not enabled, so the Porch still invites and the next Enable goes on, never an extension enabled with no list whose refreshes write nothing.
2. The token the connector kept in the keyring entry "GitHub token" is handed to the extension's sign-in as if typed (never shown, never logged: the engine hides every credential), and that entry is forgotten once the extension signed in. A sign-in that did not end well (offline, GitHub slow, Sioul quit meanwhile) leaves it there, and the extension's **Sign in…** hands it again rather than showing the form, until GitHub refuses it (`kept_connector_token`). A device without it asks the token in Sioul's form, with "Make one on github.com".
3. The first refresh binds every task the connector made by its link (UID `github:owner/repo#12`, file, steps, ties, time, project and marks kept), reading `X-SIOUL-GITHUB` once as GitHub's last word: nothing is written on them but the extension's mark and its line.
4. After that refresh, `[github] enabled` becomes false (a shared setting: an older device's own connector stops, so two writers never meet), the connector's tasks get the area work written once (the list `local/github` counted as work until then), and the projects whose routes name GitHub's sender are said once in the status line.

A device on 0.1.0 meanwhile keeps its own connector until the shared setting turns it off. For an issue it already had, it writes the same file the door binds, so that one is never doubled (its title would replace one renamed by hand, as it always did). For an issue new to both, in the window between the door's first write and the moment the switch reaches that device, the door makes `github-<hash>.ics` and the connector `github-<owner>-<repo>-<n>.ics`: two tasks. The connector's copy is never bound afterwards (the item is held by its mark already), so the next refresh lets it go once, whether the sets are whole or not: its own line says `X-SIOUL-GITHUB:gone`, and it is dropped unless already closed; its other lines, steps and ties stay, and nothing is deleted. One open task stays for the issue, the door's. A change both devices write to one bound task within one exchange still leaves the sharing's conflicted copy beside it (same UID, never updated again), as for any file. The window is short when the first refresh after Enable works, longer when it fails; turning GitHub back on in Tasks ⚙ on a 0.1.0 device opens it again until the next move. A task with the issue's link in a list the door does not look in (one not chosen for any of the extension's sets) is not found either, so a second task is made in the chosen list.

## What was tested

The tasks' door with invented issues (`extensions::tasks`'s tests: binding a task the connector made, a task made by hand, the state rule, a renamed task, gone, two sets), the move's parts (`github`'s tests), and the mail's thread reading. Not against GitHub itself, nor on real notification mail.

## Files

- `crates/sioul-core/src/github.rs`: the mail's thread, the task an issue's mail ties to, the move's parts.
- `crates/sioul-core/src/extensions/tasks.rs`: the tasks' door.
- `crates/sioul-app/src/github.rs`: the mail tied as it arrives.
- `crates/sioul-app/src/extensions.rs`: the move.
