# Optional features

Mail, the agenda, tasks, projects and contacts are the backbone of Sioul; notes, sites and bookmarks are always there too. The other parts are **optional features**: clients, supplies, time spent, invoices, budgets, papers, letters, health, AI agents. Each can be turned off in Settings ▸ Features (AI agents: the first row of Settings ▸ AI agents), so that someone who does not use a part does not see it, nor hear from it.

This note is for developers: what a feature is, what "off" means, where its switch is kept, and what must never happen. The code is `crates/sioul-core/src/features.rs` (`sioul_core::features`); its tests are `features_tests.rs` beside it and `share_features_tests.rs` in `sioul-sync`.

## What is a feature, and what is not

**The backbone, never a feature**: Mail, the Agenda, Tasks, Projects and Contacts, plus Notes, Sites and Bookmarks. None has a key, an offer or a switch: `features::ALWAYS_ON` lists their ids so that a caller asking about one hears "on", and `Feature::parse` knows none of them.

**The frame, never a feature either**: the Porch, Accounts, Settings, the day's meals, naps and nights (the Health page always shows them), the status line, the phone on the computers (its sharing parts are its switch), extensions (their own Enable).

**The optional features**, one entry each of `features::LIST`, in the order of the places' column:

| id | Name | Brings | Needs |
|---|---|---|---|
| `clients` | Clients | the people one works for and their files | nothing |
| `supplies` | Supplies | stock used up by tasks, a task to buy more | nothing |
| `time` | Time spent | the Time page, New ▾ Time spent (the timer stays Tasks') | nothing |
| `invoices` | Invoices | drafts, issued invoices, credit notes, deposits, the books | Clients |
| `budgets` | Budgets | budgets, movements, bank accounts, contracts, received invoices | nothing |
| `papers` | Papers | the papers' wallet | nothing |
| `letters` | Letters | paper letters, read from scans or written | nothing |
| `health` | Health | medicines, prescriptions, today's doses (the Health page stays for meals, naps and nights) | nothing |
| `ai` | AI agents | `sioul mcp` answers (its switch: Settings ▸ AI agents) | nothing |

Each entry is data: its id (its key, its words `feature-<id>` and `feature-<id>-about`), what it needs, its places, its New ▾ kinds, the ⚙ views and Settings tabs it owns, its parts of a page that always shows (Health's medicines), its MCP tools, the rules' types it owns (`TypeDecl::feature` says the same), the Words lines it alone uses, whether an offer may be made of it, and whether its switch is a row of Settings ▸ Features. Every layer reads the list; nothing is declared twice.

## Whether a feature is on

```rust
let features = sioul_core::features::Features::read(&config);   // the keys alone, no file read
if features.on(Feature::Budgets) { … }
sioul_core::features::on(&config, Feature::Health)              // one question
sioul_core::features::of_tool("movements")                       // Some(Feature::Budgets)
```

`Features::read` reads `[features]` alone: a key `true` is on, a key `false` is off, **a feature never set is on** (nothing is hidden that the person did not turn off; nothing changes at the update), and what a feature on needs is on with it (Invoices brings Clients). It reads no file, so every job, view and agent's call may ask it at no cost.

`Features::at(config, profile)` reads each feature's data as well ("holds data", `features::held`); only `offer_due` uses it, off the window's thread; `features::amount` counts a feature's data the same way for `set` and `offer_due`.

| Feature | Holds data when |
|---|---|
| Clients | a client profile or a client of the sealed store, or the clients' templates set (`[clients]`) |
| Invoices | an invoice or a draft, an issuer named (`[invoice] name`) or the books' regime chosen |
| Time spent | a session typed by hand, given to a project, or billed (the timer's sessions on a task are Tasks') |
| Budgets | a budget, a line, a reserve, a bank account or a preset; a bank's account or line; a contract; a word of the person's own in the movements' store |
| Papers | a paper in the wallet |
| Letters | a letter in the list, or a folder for scans chosen (`[letters] inbox`) |
| Supplies | a supply |
| Health | a medicine or a prescription; meals, naps and nights are the frame's |
| AI agents | a project or a person opened to agents, a key of `[mcp]` away from its default, or a call answered on this device |

A file that does not read counts as data; while the lists' place is unknown (`Profile::lost`), every feature whose data lives there counts as held. Every file is read through the sealed store's door (`crate::files`).

**The offers** (`features::offer_due`, `OfferCard.qml` on the Porch): a feature switched off that holds more data than when it was switched off (a movement an agent or another device added while Budgets was off) is offered once, in a calm card (« Activer », « Pas maintenant »), never for Health, Supplies, Letters or AI agents, once per feature on any device (`[offers]`), at most one a week; put away, nothing follows. How much data it held at the switch is noted then (`[offers] <id>-held`, `features::set_with`), so nothing is offered for what was there, nor right after the switch (review 16 R16-3). A feature switched off by an older Sioul has nothing noted and is never offered.

**No key is written at a start** (review 16 R16-4): a feature never set reads as on. Writing `true` for each feature holding data at a device's first start (`keep_seen`, removed) could undo a switch made on another device before they exchanged.

## Where the switches are kept (STORED FORMAT)

`config.toml`, beside the other settings:

```toml
[features]
budgets = true      # one key per optional feature: only what was set
invoices = false

[offers]
budgets = 2026-12-22     # each offer made once, on any device, with its day
papers-held = 4          # how much data a feature held when switched off
```

- `[features]` is written only by `features::set` (the person's switch: Settings ▸ Features, Settings ▸ AI agents' general switch, an accepted offer; `settings::apply` routes `features.<id>` there), `features::restore` (its Undo). Under the file's lock, in place, comments kept. Invoices on writes `clients = true` too; Clients off writes `invoices = false` when Invoices was on.
- `[offers]` is written only by `features::offer`, when an offer is shown: one key per feature, its first day kept.
- Both are read leniently: a value that is not a table reads as none, a key or value Sioul does not know is passed over, and the configuration still loads.
- **Between devices**: both travel with the part "settings", one entry per key (the later written kept on a disagreement, as every setting). Neither is local to a device. Neither changes the settings file's `format` (5) nor the settings' sharing format (3): plain leaves.
- **An older Sioul** (0.5.x and before) reads `config.toml` without refusing unknown tables and writes it in place: it keeps `[features]` and `[offers]` through its own saves and the sharing, sends them on, and shows every place and runs every job, as before. Nothing breaks there; it is only not quieter until updated.

## What "off" means

**Hidden and quiet, never unplugged.**

- **Where**: Settings ▸ Features (`ParametersPage.qml`'s tab `features`, rows from `settings::for_view`'s section `features`), saved through the settings' writer (`settings::apply` → `features::set`), said once on the status line (`features::said`). The window's `sioul.features` is read off its thread at the start, after each switch, and when settings come from an agent or another device (`backend::features_now`, `changes::settings_arrived`).
- **Hidden**: its places, its New ▾ kinds, its Settings tab, its parts of other pages, its rows of a ⚙ view (`settings::for_view_with`: a ⚙ view it owns is empty, a tab it owns has no rows, the Words lines it alone uses leave). The window reads one property, `sioul.features` (`Features::json`), which fails open: `hidden` lists what to hide, and the window hides only what is listed.
- **Quiet**: no date in the agenda, the home card or the agents' `agenda` (`dated::read_all_with`); no reminder (`reminders::told_with`, by `reminders::feature_of`); no rule (below); its jobs do nothing of their own, each asking its feature at its top: Letters' scans (`letters::tick`), the books (`books::tick`), the invoices' claim (`projects::keep_invoices`), supplies' upkeep (`supplies::upkeep`; finished tasks settled once it is on again), the phone's money reader (`ledger::background_step`), and Health's doses: no tick tells one, the phone's alarm plan is emptied (its alarms taken away), none on the home card (`health::health_on`). Meals, naps and nights go on.
- **Kept**: every file, untouched, still shared. Turned on again on any device, everything is as it was.
- **Health off** is never refused, even while a medicine reminds (the person's word wins): the status line says that its doses will no longer be reminded.
- **The rules**: a rule whose type, as its subject or as what it makes, belongs to a feature off does nothing (`store::types_off`, `Rules::running`, `engine::presets_from`); it stays written, its switch kept, and runs again once the feature is on. Its section's head on the Rules page says so with « Activer » (`wiring::mark_features_off`, `RulesSection.qml`), which saves the feature's switch.
- **Agents**: a tool of a feature off is left out of `tools/list` and a call is refused with one sentence naming Settings ▸ Features (`mcp::reach::feature_off`); its things leave `find` and `links` as kept from agents (`Consent::keep_features`, `of_address`). AI agents off (Settings ▸ AI agents' general switch, `features.ai`): no tool is listed, every call is refused (`Access::on`). The server reads the configuration at each call: a feature turned on reaches an agent already connected. `[features]` is read and written through `edit_config` like any setting (`features.<id>`), except `features.ai`, the person's own switch for agents.
- **The guards keep running** whatever the state: the agents' consent, the plan's areas, the sharing's guards, the invoices' series.

## Adding a feature

1. An entry in `features::LIST` and a variant of `Feature` (in the column's order), its id never to change; its words `feature-<id>` and `feature-<id>-about` in both languages.
2. Its "holds data" in `holds`, with a test in `features_tests.rs`.
3. Its parts named in the entry; each gate reads the list, never a second copy.
4. Its switch is its row in Settings ▸ Features, made from the list; no other place carries it.

## What must never happen

- Delete, move, rename or stop sharing a feature's data because it is off.
- Delete, renumber or stop keeping an issued invoice, or lose a series' last number.
- Loosen a guard: an off feature opens nothing to an agent.
- Read the person's mail for health to offer Health, or send anything anywhere to decide an offer.
- Ask a list of switches at the first run.
- Give a feature's switch a second place, or split features into sub-kinds.
- Use the words of a shop ("unlock", "upgrade", "pro", "premium").
- Give the backbone, Notes, Sites or Bookmarks a key, an offer or a switch.
