# Optional features

Sioul starts small: mail, the agenda, tasks, projects, contacts, notes and sites. Everything else is an **optional feature**, off for a new person and turned on when they ask: their clients, invoices, the time spent, budgets, papers, paper letters, supplies, health, AI agents. Someone who has set up their basic admin extends Sioul when they want more, rather than facing every place on the first day (progressive disclosure: [research/README.md](research/README.md); Nielsen, "Progressive Disclosure", Nielsen Norman Group, 2006).

This note is for developers: what a feature is, what "off" means, how to add one, and what must never happen. The code is `crates/sioul-core/src/features.rs` (`sioul_core::features`); its tests are `features_tests.rs` beside it, `share_features_tests.rs` in `sioul-sync` and `features_close_their_tools` in `sioul-cli`'s MCP tests.

## What is a feature, and what is not

**The backbone, never a feature.** Mail, the Agenda, Tasks, Projects and Contacts are what everything else stands on: projects are the umbrella of mail, tasks, events, clients, invoices and time; contacts decide who reaches the person (What reaches you reads their circles); the agents' consent is given project by project. Notes and Sites are always on too (Sites holds the banks, insurers and offices). None of the seven has a key, an offer, a row in Settings ▸ Features or a switch anywhere: `features::ALWAYS_ON` lists their ids so that a caller asking about one hears "on", and `Feature::parse` knows none of them. A key or an offer naming one in the file is never read.

**The frame, never a feature either**: the Porch, Accounts (the password manager, security keys, encryption), Settings (Hours with meals, naps and nights, What reaches you, Pauses and Free time, Devices, Sharing, Words, Rules, Features), closing the work day and the day, the status line. **Your phone on your computers** (texts, the phone's messages, the calls' list) keeps its sharing parts as its one switch (Settings ▸ Sharing). **Extensions** keep their own Enable, listed after Sioul's own features in the same tab.

**The optional features**, one entry each of `features::LIST`, in the order of the places' column:

| id | Name | Brings | Needs |
|---|---|---|---|
| `clients` | Clients | the people one works for and their files | nothing optional |
| `supplies` | Supplies | stock used up by tasks, a task to buy more | nothing |
| `time` | Time spent | the Time page, New ▾ Time spent (the timer stays Tasks') | nothing |
| `invoices` | Invoices | drafts, issued invoices, credit notes, deposits, the books | Clients |
| `budgets` | Budgets | budgets, movements, bank accounts, contracts, the mail about money | nothing |
| `papers` | Papers | the papers' wallet | nothing |
| `letters` | Letters | paper letters read from scans (on a computer) | nothing |
| `health` | Health | medicines, prescriptions, today's doses | nothing |
| `ai` | AI agents | `sioul mcp` answers; Settings ▸ AI agents | nothing |

Each entry is data: its id (its key, its words `feature-<id>` and `feature-<id>-about`), what it needs, its places, its New ▾ kinds, the ⚙ views and Settings tabs it owns, its actions on other things' cards, its Porch sections, its notices, its background jobs, its MCP tools, the wiring's types it owns, the Words lines it alone uses, and whether an offer may be made of it. Every layer reads the list; nothing is declared twice.

## Whether a feature is on

```rust
let features = sioul_core::features::Features::read(&config);   // all nine, the real profile
if features.on(Feature::Budgets) { … }
sioul_core::features::on(&config, Feature::Health)              // one question
sioul_core::features::of_tool("movements")                       // Some(Feature::Budgets)
```

A feature is on when:
1. **the person switched it on** (`[features] budgets = true`): `Why::Set`;
2. **or it was never switched and the profile holds its data** (`features::held`): `Why::Held`. Nothing is migrated and nothing is written at the update: whoever used a feature keeps it, a new profile starts on the backbone, and two devices never race to write a guess;
3. **or a feature on needs it**, whichever way that one came on: `Why::Needed` (Invoices on, by its switch or its data, makes Clients read on);
4. **or it is Health and a medicine still reminds**, whatever its key: `Why::Reminds`. A medicine taken up again on a device that never heard the switch shows Health again, so that no dose is ever silenced without the person's choice.

A key `false` is off even with data: the person's word wins over the guess.

**Until the window has its switches** (Settings ▸ Features, still to come), `features::UNUSED_OFF` is false: a feature never switched and unused reads as on all the same (`Why::Unswitched`, applied by `Features::read` through `until_switches`), as before this list existed, so that nothing is hidden that the person could not turn on again. Only a key `false`, written by hand, hides a feature meanwhile. The branch that adds the switches sets it to true, and a new profile then starts on the backbone. `Features::at` alone (the tests') always reads as designed.

**What "holds data" reads**, each with a test of its own (`each_feature_reads_on_where_its_data_is`, `what_counts_as_a_features_data`):

| Feature | Holds data when |
|---|---|
| Clients | a client profile (`sioul-clients.toml`) or a client of the sealed store (`Clients::load`), or the clients' templates set (`[clients]`) |
| Invoices | an invoice or a draft (`invoices/`, `invoices/drafts/`), an issuer named (`[invoice] name`), or the books' regime chosen (`[invoice] regime`: one who declares turnover from a budget keeps the books) |
| Time spent | a session typed by hand, given to a project, or billed; a session the timer measured only when begun before `TIMER_COUNTED_UNTIL` (until then the Time page was everyone's; after it, the timer is the base's) |
| Budgets | a budget, a line, a reserve, a cover, a split, an assignment, a bank account or a preset of the budgets' file; an account or a line of the bank's; a contract; a word of the person's own in the movements' store (fees and carried payments included) |
| Papers | a paper in the wallet |
| Letters | a letter in the list, or a folder for scans chosen (`[letters] inbox`) |
| Supplies | a supply |
| Health | a medicine or a prescription; meals, naps and nights are the frame's and do not count |
| AI agents | a project or a person opened to agents, a key of `[mcp]` away from its default, or a call answered on this device before (a line of the agents' log with its tool and no error) |

A file there that does not read counts as data: a broken file never hides what it is a feature of. While the place of Sioul's lists is not known (`Profile::lost`), every feature whose data lives there reads as held. Every file is read through the sealed store's door (`crate::files`), so that a sealed profile's data counts as it does in clear.

**What Sioul reads now** (`Features::read`, `Features::of`): while `UNUSED_OFF` is false, each feature by its key alone, one never switched on (`Why::Unswitched`) without its data read, and Health while a medicine reminds: the same on and off as `Features::at(…).until_switches(…)`, at the cost of one small read (the health file) per question, and no cache kept between calls (no global state). `Features::at` reads every feature's data; once `UNUSED_OFF` is true, `Features::of` is `at`, and the branch that flips it brings a cache owned by its callers (the window's `Shared`, the agents' `Server`), passed explicitly, so that each minute does not read every feature's files.

## Where the switches are kept

`config.toml`, beside the other settings:

```toml
[features]
budgets = true      # one key per optional feature: only what the person set
invoices = false

[offers]
budgets = 2026-11-24     # each offer made once, on any device, with its day
```

- `[features]` is written **only** by `features::set`, which the person's switch calls (Settings ▸ Features, a use's **Turn these on**, an accepted offer): its key, and the dependency's, under the file's lock, in place, comments kept. It returns every key it wrote, for the status line (`features::said`) and for Undo (`features::restore`, which puts each key back as it was, an absent one taken out again). `settings::apply` routes a key `features.<id>` to it and refuses `offers.*`.
- `[offers]` is written **only** by `features::offer`, when an offer is shown: one key per feature, its day (its first kept), so that two devices recording two offers keep both and "one a week" can read the last day (`offers_made`); never for Health, Supplies or Letters.
- **Between devices**: both travel with the part "settings", one entry per key (the later written kept on a disagreement, as every setting; a key Undo took out goes on every device). Not in `CONFIG_LOCAL`: what a person uses is the same on every device; what a device does by its kind stays as it is (a phone reads no scans).
- **A device on Sioul 0.1.0** reads `config.toml` without refusing unknown tables and writes it in place: it keeps `[features]` and `[offers]` through its own saves and the sharing, sends them on, and shows every place and runs every job, as before (`share_features_tests.rs`). Nothing breaks there; it is only not calmer until updated. A feature used only on that device (a movement added there) holds data, so the newer devices show it.
- No format number changes: a table an older Sioul does not know is carried and read around.

## What "off" means

**Hidden and quiet, never unplugged.**

- **Hidden**: its places, its New ▾ kinds, its Settings tab and its rows elsewhere (`settings::for_view_with`: a ⚙ view a feature owns is empty, a tab it owns has no rows, the Words lines it alone uses leave), its actions on other things' cards, its Porch sections and cards, its agenda layer, its home-card lines, its download places, its rows in What reaches you. The window reads one property, `sioul.features` (`Features::json`), which fails open: `hidden` lists what to hide (each feature off's places, New ▾ kinds, ⚙ views and Settings tabs), the window hides only what is listed, so that no part of the backbone or of the frame can ever read as off; then each feature's name, sentence, state, and for Health whether a medicine still reminds.
- **Quiet**: no date in the agenda's What comes, the home card or the agents' `agenda` (`dated::read_all`: letters Letters', contracts and planned payments Budgets', papers Papers', invoices Invoices', a prescription's dates Health's); no notice, no reminder, no Porch row (`notices::view`, `reminders::told_with`: payments, contracts and the money watch are Budgets', papers to renew Papers'; a paper letter's bill stays told while Letters is on), no offer of its own; a supply used by a task finished in the window is written all the same, and said nothing; its background jobs do nothing of their own (`letters::tick`, `books::tick`, `projects::keep_invoices`, `supplies::upkeep`, Health's errands, the money reader of a phone's background step). The job keeps its own "nothing to do" test; the feature's state is one more test at its top. A kind of notice whose feature is off is not looked at, so its words (dismissed, said) are kept for when it is on again.
- **Kept**: every file, untouched; every line Sioul wrote in a task or an event (`REFID`, `X-SIOUL-SUPPLY`, `X-SIOUL-BILLABLE`); issued invoices and each series' last number.
- **Still shared**: the sharing's parts do not change with features. Turned on again on any device, everything is as it was; convergent bookkeeping catches up (`supplies::settle`).
- **Guards keep running**, whatever the state: the agents' consent (a project, hidden or not, still closes its mail, tasks and notes), the plan's areas, the sharing's guards, the invoices' series.
- **The rules**: each type of the rules' declarations names its feature (`TypeDecl::feature`, from `Entry::types`: movement and contract Budgets', supply Supplies', invoice Invoices', paper Papers', letter Letters'); the rules' editor is to leave out a type whose feature is off once the window has its switches. Until then the rules run as written.
- **Agents**: a tool of a feature off is left out of `tools/list` and a call is refused with one sentence ("“movements” is off: the person does not use Budgets in Sioul."). AI agents off, no tool is listed and every call, a resource's too, is refused with one sentence; the connection leaves one line in the log (`"event": "refused"`), never a call, so that a refusal never reads as an agent answered. The server reads the configuration at each call: a feature turned on reaches an agent already connected.
- **The Porch's mail lanes** have nothing to hide: every lane is Mail's or a project's, and both are the backbone.

## Adding a feature

1. An entry in `features::LIST` and a variant of `Feature` (in the column's order), its id never to change; its words `feature-<id>` and `feature-<id>-about` in both languages.
2. Its "holds data" test in `holds` and its files in `files_of`, with a test in `features_tests.rs`: off on an empty profile, on with its data, off by the person's word.
3. Its parts named in the entry (places, kinds, views, sections, tools, types, words); each gate reads the list, never a second copy.
4. Its jobs gated at their top; its notices and reminders left out while it is off, their words kept.
5. Its row in Settings ▸ Features comes from the list; no other place carries its switch or a sentence pointing to it.

## What must never happen

- Delete, move, rename or stop sharing a feature's data because it is off; lose a line Sioul wrote in a task or an event.
- Delete, renumber or stop keeping an issued invoice, or lose a series' last number.
- Silence a dose without the person's choice: Health is not turned off while a medicine reminds (`features::set` refuses it, and Health reads on while one does).
- Loosen a guard: an off feature opens nothing to an agent; a hidden project still closes its things.
- Read the person's mail for health to offer Health, or send anything anywhere to decide an offer.
- Ask a list of switches at the first run, or a question to answer.
- Give a feature's switch a second place, or split features into sub-kinds.
- Use the words of a shop ("unlock", "upgrade", "pro", "premium"): a feature is a part one chooses to see, not a thing bought.
- Give the backbone (Mail, the Agenda, Tasks, Projects, Contacts) or Notes and Sites a key, an offer or a switch.
