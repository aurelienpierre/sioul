# AI providers and agents

Sioul works with AI in two ways today: the agents you connect yourself, through `sioul mcp` and the command line (below), and one reading of its own, the shield's, which asks Anthropic's API, with your key, for the tone of the mail that reaches a shielded address ([porch.md](porch.md)). The companion this page describes next, with remote models (Claude, from Anthropic, and ChatGPT, from OpenAI) through your own keys kept in the system keyring, is not built yet; local models may come later, heavier and less accurate today. **An agent never sends mail or texts, makes a payment or issues an invoice.** When you ask, it can change what you opened to it, and delete an event, a task, a draft, a record of your own money, time noted, a routine, or a message into its trash; each change is said in the window with Undo ([mcp.md](mcp.md)).

## What the companion is to do (not built)
- **"Open with the companion"**: explains a letter in plain language (what it is, what it asks, by when, what happens if nothing is done), line by line if needed.
- **Proposes**: a triage, a project, a deadline found in the text, a task and its first small steps.
- **Drafts replies and letters as Markdown files in the Outbox**, with recipients and attachments named, waiting for your review.
- **Keeps you company** during an admin session (body doubling), in a side panel.

## For agents
- **An MCP server and the `sioul` command line** expose the core to agents (Claude Code, Codex and others). They can:
    - list projects;
    - read a message, bookmarks and their captures;
    - search;
    - propose a triage;
    - create tasks and links;
    - change, move and delete events and tasks, record, change or remove your money movements, and change every field of the other things you opened to it, when you ask it to (never a meeting with others, never a payment), each said in the window with Undo;
    - write drafts;
    - read Sioul's own documentation, offline and by topic: the MCP tool `docs`, or `sioul docs` from a shell ([mcp.md](mcp.md), "The offline website documentation").
- **The drafts an agent writes are ordinary `.md` files** ([design.md](design.md), "Notes and drafts"). Strategy notes written with an agent become emails without copying and pasting.

## The five rules for agents
What an agent connected with `sioul mcp` reaches follows five rules (the owner's, 15 December 2026; [mcp.md](mcp.md), "The five rules"):

1. **Every field**: once you open a type of thing, an agent reads and writes every field of it, health and money included. An agent can be an accessibility layer for a person who cannot act by themselves.
2. **All of the configuration**: an agent may set up Sioul for you. Once Sioul holds your accounts, a setting that belongs to a type of thing (your mail accounts, your invoices' settings, your agenda's) follows that type's row.
3. **Said, and yours alone**: Settings ▸ AI agents says what agents reach; no agent can change it, so none changes its own access. A project's switch and a type's row both must open a thing: turn money off, and no project gives an agent your money.
4. **Special permissions**: turning rules on, turning on an automatic reply, unsubscribing you from mailing lists, setting a reminder that rings, and changing who sees your availability, each closed until you open it.
5. **Kept until opened**: on a new profile nothing reaches agents until you open it. A profile from before 15 December 2026 keeps what its agents reached.

## Limits that do not move
- **No mail or texts sent, no payments made, no invoices issued**, by any agent or model, but what you opened as a special permission (an automatic reply, an unsubscription). You send yourself. At your request, an agent can change or delete an event, a task or one of your financial records, and move a message into its trash; the window says so and lets you undo it. It deletes nothing for good from the trash unless you open that, and never writes a meeting with others.
- **Per-project consent**: you open a project to AI; the others stay closed. Built for the agents connected with `sioul mcp` (below); the companion will keep to it too.
- **Least data**: a request carries the message and the project's summary, not the notes folder.
- **Masking**: one-time codes and passwords, and account, card and social security numbers with sign-in links, are masked for agents unless you open them, each with its own switch in Settings ▸ AI agents ([mcp.md](mcp.md), "What reaches agents"); every other AI keeps the whole mask.
- **A log** shows each request: for `sioul mcp`, the agent, tool and shortened arguments (search words, titles and addresses may appear, up to 200 characters, account and card numbers masked); body and note text is recorded by length alone. It also keeps the addresses and lengths of data handed over, not retrieved message or note text (`$XDG_STATE_HOME/sioul/mcp/`, yours alone). What the agent's provider then does with the data is between you and that provider.
- **Everything an AI proposed is marked as such**, until you accept it: planned with the companion. What an agent adds through `sioul mcp` carries no such mark in its file yet (tasks, events, notes, ties), but each change of an event or a task is said in the window with Undo; a money movement it writes says "Written by an AI agent" with its day, and a text it drafts waits under "Drafted by an AI agent, not sent"; its mail drafts wait in Drafts, and nothing is sent.

## Configuration, planned
Not read yet: the companion's settings would look like this. Today the only key Sioul uses is the shield's, for Anthropic's API, typed in the settings and kept in the keyring.
```toml
[ai]
default = "claude"        # or "chatgpt"

[ai.claude]
model = "claude-sonnet-5-5"

[ai.chatgpt]
model = "…"               # the model you choose
```
The keys are not written here: Sioul asks for them once and keeps them in the keyring.

## The MCP server
`sioul mcp` serves Sioul to agents over the Model Context Protocol, on standard input and output: Claude Code (`claude mcp add sioul -- sioul mcp`), Claude Desktop, any MCP client. Its tools read what came, mail, tasks, the agenda, contacts, budgets, notes, projects, bookmarks and their captures, the phone's messages and calls, papers, contracts and paper letters, time and invoices, reminders and the moment now, and add tasks, events, notes, ties and drafts, on this computer only. Your texts and your phones' calls come only when you allow them (Settings ▸ AI agents, "Texts and calls", off at first): an agent then reads and searches the texts, codes masked, writes drafts that wait in the Texts page until you send them yourself, and reads the calls; a missed call you are to return reaches it as its task either way ([mcp.md](mcp.md), "Texts and calls"). A phone's list of the apps whose messages go to your computers is set through `devices`, behind the rows Settings, hours and devices and Other apps' messages on the phone, both read and written; the phone's switch **Messages from your phone** stays the phone's own, and an agent switches it only on the computer it runs on ([mcp.md](mcp.md), "Hours, agendas and devices").

### Consent per project
**Each project is open to agents as its switch says.** Its row in Settings ▸ AI agents (its one place since 14 December 2026: the project's page says it in words that lead there), or the form that makes it, writes `ai = true` on the project's entry in `sioul-projects.toml` (or `sioul-cases.toml`, the file's first name, until it is renamed); the sharing carries it to your other devices. A connected agent then reads that project's mail, tasks, notes, events, time, invoices, letters and budget, and adds tasks, notes, ties and drafts to it; what it reads goes to its model's provider. Of a closed project it sees nothing: every list leaves its things out and says how many it left out, never which; asked for by name, each is refused; nothing is written into it. A thing in two projects reaches an agent only when both are open. What belongs to a project, and how each tool keeps to it: [mcp.md](mcp.md), "Per-project access".

**Things in no project** (the Porch's other mail, tasks and notes of no project, the agenda, contacts, the phone's messages and calls, papers, contracts, the budgets no project uses) follow one setting, **Things in no project** in Settings ▸ AI agents (`[mcp] outside_projects`); until you set it, as "What you have not set yet" says (kept on a profile made since 15 December 2026, open on an older one, as since 0.5.2). The moment now remains available. The same page sets how far agents reach each type of thing (off, read, or read and write), each person of the household and each client, the protections and the special permissions ([mcp.md](mcp.md), "What reaches agents").

**The AI shield is another thing.** It belongs to one public address ([porch.md](porch.md), "A public address protected"), with its own switch: when you allow it, Anthropic's model reads the tone of each message reaching that address, masked as an agent gets it (codes, sign-in links, account, card and social security numbers hidden: `sioul_core::mask`, the one mask of both, since 26 November 2026), with your key, so that the Porch can set hostile mail aside. It serves no agent and reads no project: opening or closing projects does not change it, and closing every project does not stop it.

What holds already: nothing is sent or paid; drafts wait for you in Drafts; codes, passwords, sign-in and confirmation links, IBANs, card and social security numbers are masked unless you open them in Settings ▸ AI agents, and no agent can change that page; mail and notes come framed as data; each call is logged with shortened arguments and the addresses given. Sioul's consent rules apply to its MCP tools, not to other capabilities of the connected AI application; terminal or filesystem access may reach local data outside those rules. Restrict those permissions in the AI application too. The tools, the rules, and the way to ChatGPT: [mcp.md](mcp.md).
