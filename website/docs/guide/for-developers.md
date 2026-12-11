---
description: Sioul for developers - GitHub's issues and pull requests as tasks in your plan, what GitHub owns and what stays yours, a project per repository with its mail tied to each task, notes that document the work, and a day lived with it. What Sioul will not do, and what is not there yet.
---

# Sioul for developers {#for-developers}

"My work comes as issues and pull requests, its news as mail, and what I learn ends up nowhere."

Sioul brings the issues and pull requests that are yours as tasks, in the same plan as the rest of your work, ties GitHub's mail to them, and keeps your notes beside them. It reads GitHub and never writes to it. This page strings the places that do it into one setup and one day; each step ends with the page that says the rest.

## Set it up, once {#set-it-up}

1. **The GitHub extension, with a token that reads.** In **Settings ▸ Extensions**, GitHub's line: **Enable**, then **Sign in…**. **Make one on github.com** opens GitHub's page with its rights filled in (issues, pull requests and metadata, read only, for a year); choose the repositories, all of yours or some, make the token, and paste it into Sioul's form. It stays in your system's keyring. When it ends, GitHub refuses it, Sioul says so, and a new one goes in the same place. If you used Sioul's own GitHub connector (Sioul 0.1.0), **Enable** moves your list and your token, binding the same tasks rather than copying them. [Extensions](settings.md#extensions)
2. **What comes.** Four sets, each brought only when you give it a task list on the extension's line: **Assigned to you**, **Reviews asked of you**, **Opened by you**, **Mentioning you**; a set without a list stays **Not brought**. They are refreshed with the other extensions, and soon after GitHub's own notification mail arrives. A list counts as work if you set it so: its tasks then come in your working hours.
3. **A project per repository**, or per client: on the project's page, **Mail that comes here by itself**, with the repository's name in **Its subject has** (`fernhill-site`). The repository's new tasks go into that project, and so does GitHub's mail about it. [Mail that comes here by itself](projects.md#mail-that-comes-here-by-itself)
4. **Look, or plan.** In Agenda ⚙ ▸ **Your agendas**, the GitHub list's **Details…** has **Its tasks in your plan**: on, its tasks take time in your plan like any other; unticked, they stay on the Tasks page to look at, and take no time in **Now**, the Day or the Week. [Several agendas](agenda.md#several-agendas)

## What GitHub owns, and what stays yours {#what-github-owns}

- **GitHub's**: the title and the link, written again when they change; whether it is open. Closed there, it is done here (dropped when closed as not planned or a duplicate); reopened there, it comes back.
- **Yours**: a date, a length, steps, a kind, a project, notes, a list to tick. They stay through GitHub's changes. A task you marked done or dropped here stays so while it stays open there.
- **No longer yours** (unassigned, the review given): it is dropped here once, never deleted, and never disappears without a trace.
- **Its mail**: GitHub's notification mail about an issue that is yours is tied to its task, and to that task's project, as it arrives. Mail about an issue that is not yours makes nothing. The reply address GitHub puts in a notification, which would post as you, is never shown.

## Notes that document the work {#notes}

- **From a task**: its card's **Add ▾ ▸ A note** makes a note tied to the task and its project. [A task, open](tasks.md#a-task-open)
- **Plain Markdown**, in your notes folder: an Obsidian vault or Nextcloud Notes' folder as it is, `[[links]]` and `#tags` included. A note shows what is tied to it, and its tasks open from it. [Notes](notes.md)
- **A checklist in a note** ("Release 2.3": `- [ ] Changelog`, `- [ ] Tag`) ticks as you read it; a line not ticked is one click from a task, **Make it a task**, tied to its note. [Reading and writing](notes.md#reading-and-writing)

## A day with Sioul {#a-day-with-sioul}

Sacha, who maintains an invented free library and works for one client, in the invented town of Exempleville.

- **09:00.** **Now**: "Review: fix the date parser (#88)", asked by a co-maintainer, in the library's project; why it comes now, about 30 minutes. **Start**.
- **09:40.** Merged on GitHub. At the next round, thirty minutes later at most, the task is done here; its mail stays tied to it.
- **10:00.** "Release 2.3" is a bigger task with steps; its note "Release 2.3 checklist" opens from its card, and its boxes tick as Sacha goes.
- **14:00.** An issue closed on GitHub as not planned: dropped here, with nothing to answer.
- **17:00.** **Work done for today**: the GitHub list waits for tomorrow's working hours.

## What Sioul will not do for you {#what-sioul-will-not-do}

- Write anything to GitHub: no comment, label, close or merge.
- Read your code or your CI.
- Reach GitLab, Codeberg or a GitHub Enterprise Server.

## Not there yet {#not-there-yet}

- **Tried for real**: Sioul's GitHub list was tested against a stand-in of GitHub's interface only, never against GitHub itself nor with real notification mail.
- **GitHub's notifications as such**: they come by mail; Sioul reads none from GitHub's own list of them.
- **The people of your threads** as contacts.
