---
description: Letting an AI agent such as Claude Code or Claude Desktop read what Sioul keeps and prepare tasks, events, notes, drafts and rules, through MCP, and change settings, events, tasks and money records when you ask; it never sends, pays or reads a password.
---

# Using an AI agent

## In short {#in-short}

An AI agent you already use, such as Claude Code or Claude Desktop, can read what Sioul keeps on your computer, including bookmarks and their captures, and prepare work for you: tasks, events, notes, ties between things, drafts. It explains and prepares; you review, and you send. It never sends mail or texts, makes a payment, issues an invoice or reads a password. When you ask, it can change or delete an event, a task or one of your money records; each change is shown in the window with **Undo**, and the pages and cards showing it, an open task or event included, show it at once. One-time codes and account numbers are hidden from it. Sioul connects none by itself: this page is for when you want to.

It can also prepare rules and change some settings, when you ask. A rule it writes is saved off and marked as the agent's: it acts only within projects you opened to agents, never on a message's server, never sends, never puts mail in the trash and never changes what reaches you; you read it in the Rules page and turn it on yourself. The settings it may change are a few of how Sioul looks and counts a day, your working and admin hours, your agendas (busy time, whose each is, what for) and your devices; never your accounts, the sharing, health or what agents see ([Settings and rules](#what-an-agent-can-prepare)). Three rules an agent can prepare for you:

- "When a bookmark is added to my Renovation project, give it the category Quotes."
- "When a supply of my Workshop project runs low, make a task from my model *Order from the supplier*."
- "When an appointment of my Association project is over, make a task from my model *Send the minutes*."

Two uses, step by step, with the words to say: [Sioul for people with ADHD](for-adhd.md), where an agent turns what you empty from your head into tasks and appointments, and [Sioul for autistic people](for-autistic-people.md), where it writes rules you read and turn on yourself.

## Before you connect one {#before-you-connect-one}

!!! warning "What an agent sees"
    Once connected, Sioul's consent settings control what its own MCP tools let an agent read or change: each project as its switch says (on for a project you make, unless you turn it off), things that belong to no project unless you close them (the Porch's other mail, your agenda, contacts, notes and tasks of no project, your phone's messages, papers, letters, budgets no project uses), each person of your household as their own switches say, and your texts and calls only if you allow them. They do **not** restrict other tools the AI application provides. An agent with terminal or filesystem access may be able to reach local data outside Sioul's MCP rules, including by running other Sioul commands. Restrict those permissions in the AI application too; Sioul's consent settings are not an operating-system sandbox. What the agent reads goes to the model behind it (Anthropic's, for Claude), under your own agreement with that company. See [Choosing what an agent sees](#choosing-what-an-agent-sees).

Some things are kept from it whatever happens ([below](#what-does-not-move)): passwords and keys, one-time codes and sign-in links, bank, card and social security numbers, your health: medicines and doses, meals, naps and nights, the pharmacy and renewal errands.

## Connecting {#connecting}

Sioul serves agents through the Model Context Protocol (MCP), with the command `sioul mcp`. It needs the command line `sioul`, which comes with Sioul on a computer: the agent connects to Sioul on that computer. A phone or a tablet has no command line, and no agent connects to it. Where `sioul` is, and how to call it, depends on how Sioul was installed ([Install, the command line](install.md#the-command-line)): with the Flatpak, `flatpak run --command=sioul com.aurelienpierre.Sioul` stands in for `sioul` in what follows.

**These are two separate programs.** Sioul is your local organizer and MCP server; Claude Desktop (or another compatible AI agent) is the chat application and model provider. Sioul does not install an agent, choose its model, or send your data to an AI by itself. When you connect an agent, it starts `sioul mcp` on the same computer. Sioul's consent rules apply to that MCP connection only, not to the agent application's other capabilities. The agent's provider receives the information the agent reads; consider the provider's account, privacy and data-retention settings before connecting.

An agent can also help you set up Sioul by reading this user guide. In the agent, ask it to open the relevant page on [Sioul's website](https://sioul.aurelienpierre.com/guide/ai-agent.html) or the [Install guide](https://sioul.aurelienpierre.com/guide/install.html), if it has web access. When connected to Sioul, it reads this guide offline by topic with the `docs` tool: an index of pages, a page or one section of it, or the pages for a few words, each answer short enough for the agent to read (the full [Settings guide](settings.md) included); otherwise paste the relevant section or attach a saved copy. The JSON resource `sioul:settings/config-keys.json` gives the agent every accepted TOML key, its value type and the explanation maintained beside its source declaration. This read-only documentation contains public help, not your personal Sioul data. Sioul's MCP tools separately expose your data and actions, within your consent settings; documentation alone does not grant that access. If you explicitly ask it to change a setting, `edit_config` can read and change only a few settings of how Sioul looks and counts a day (language, theme, reading, the task estimate, the planning window, the agenda's hours and gaps), one at a time; it never reads the rest of your settings. Everything else, what agents see included, you change in Sioul's Settings. Each change shows in Sioul's window with Undo. Its writes go through the sealed store, and the tool is limited to the default profile and refuses a config file that is not already sealed.

=== "Claude Code"

    ```
    claude mcp add --scope user sioul -- sioul mcp
    ```

    `--scope user` makes Sioul there in every Claude Code session, wherever you start it; without it, Sioul is there only in the folder where you typed the command. For Sioul's sentences in French: `claude mcp add --scope user sioul -- sioul --language fr mcp`. To disconnect it: `claude mcp remove sioul --scope user`.

=== "Claude Desktop on Windows"

    1. Install **Claude Desktop** from [Anthropic's official download page](https://claude.ai/download) and sign in. Claude Desktop is a separate application from Sioul; its availability and features depend on Anthropic and your account.
    2. Install Sioul for Windows from [Sioul's latest releases](https://github.com/aurelienpierre/sioul/releases/latest): download and run `sioul-<version>-setup.exe`. Sioul's command line, `sioul.exe`, is installed beside `sioul-app.exe`. For a per-user install the usual path is `%LOCALAPPDATA%\Programs\Sioul\sioul.exe`; if installed for all users it is usually `C:\Program Files\Sioul\sioul.exe`. If yours differs, find `sioul.exe` in the folder where you installed Sioul.
    3. In Claude Desktop, open **Settings** and find **Developer** / **Edit Config** (the wording may change between Claude versions). This opens or creates `claude_desktop_config.json`, normally at `%APPDATA%\Claude\claude_desktop_config.json`. If editing it yourself, close Claude Desktop first and use a plain-text editor. Add this server entry, replacing the example path with the actual path to your `sioul.exe`:

    ```json
    {
      "mcpServers": {
        "sioul": {
          "command": "C:\\Users\\YOUR-NAME\\AppData\\Local\\Programs\\Sioul\\sioul.exe",
          "args": ["mcp"]
        }
      }
    }
    ```

    In JSON, each backslash in a Windows path must be doubled (`\\`). Keep any other existing entries in the file; if it already has an `mcpServers` object, add `sioul` inside that object rather than creating a second one.
    4. Save the file and fully quit and reopen Claude Desktop. Closing its window is not enough: Claude Desktop keeps running in the notification area, by the clock, and reads its config file only when it starts. Right-click its icon there and choose **Quit**, then open it again. Its developer/MCP area should then show Sioul as connected.

        - **Sioul is not listed at all**: Claude Desktop has not read the file. Most often it was not fully quit; quit it from the notification area and open it again. Otherwise, open the file from **Edit Config** to be sure it is the one Claude Desktop reads, and check its JSON punctuation: one mistake makes it ignore the whole file.
        - **Sioul is listed, with an error**: Claude Desktop read the file but could not start `sioul.exe`. Check the path, with every backslash doubled.

        Sioul must be installed on the same Windows computer; the connection is local and does not connect to Sioul on a phone.

    For French responses from Sioul's tools, set `"args": ["--language", "fr", "mcp"]`.

=== "Claude Desktop on macOS"

    In Claude Desktop's `claude_desktop_config.json` (on macOS in `~/Library/Application Support/Claude/`, on Windows in `%APPDATA%\Claude\`), then restart Claude Desktop:

    ```json
    {
      "mcpServers": {
        "sioul": {
          "command": "/full/path/to/sioul",
          "args": ["mcp"]
        }
      }
    }
    ```

    Claude Desktop needs the full path of `sioul`: `command -v sioul`, in a terminal, prints it; on macOS it is in the folder Sioul was installed in ([Install, the command line](install.md#the-command-line)). With the Flatpak, `"command": "flatpak"` and `"args": ["run", "--command=sioul", "com.aurelienpierre.Sioul", "mcp"]`. For French: `"args": ["--language", "fr", "mcp"]`.

=== "Linux"

    Anthropic's official Claude Desktop application is currently offered for macOS and Windows, not Linux. Avoid downloading an installer that claims to be an official Linux Claude Desktop build. On Linux, Anthropic's [Claude Code](https://docs.anthropic.com/en/docs/claude-code/overview) is an official option; install it using Anthropic's current instructions, then connect Sioul from a terminal:

    ```sh
    claude mcp add sioul -- sioul mcp
    ```

    If Sioul is installed as a Flatpak, use its command-line entry point instead:

    ```sh
    claude mcp add sioul -- flatpak run --command=sioul com.aurelienpierre.Sioul mcp
    ```

    For a different desktop agent that supports local MCP servers over standard input and output, follow that application's instructions to add a server with the command and arguments shown above. Config file locations and Linux builds vary by application; use its own official documentation rather than assuming Claude Desktop's macOS or Windows config path applies. For French responses, add `--language fr` before `mcp` (or before the Flatpak command's `mcp` argument).

=== "ChatGPT and other agents"

    Sioul currently provides local MCP over **standard input and output** only; it has no Streamable HTTP transport or OAuth for remote connections. ChatGPT cannot directly launch the local `sioul mcp` process. Some supported ChatGPT products may offer a secure tunnel for a local MCP server, but Sioul is not ready to use one until it implements Streamable HTTP and suitable authentication. Do not expose your computer or publish a tunnel address as a workaround. See [OpenAI's MCP/connector documentation](https://help.openai.com/) for current product availability.

`sioul mcp` has been tested on its own, and runs inside Claude Code: on 10 November 2026 a session there listed its tools and a read-only one answered. On 8 December 2026 it ran inside Claude Desktop on Windows, with Sioul installed for one user (`%LOCALAPPDATA%\Programs\Sioul\sioul.exe`): Claude Desktop listed its tools and a read-only one answered. It has not yet been tried inside Claude Desktop on macOS. If something does not work, a word in [GitHub issues](https://github.com/aurelienpierre/sioul/issues) helps.

**Disconnecting.** In Claude Code: `claude mcp remove sioul --scope user` (or without `--scope user` for a connection made in one folder). In Claude Desktop: remove the `sioul` entry from `mcpServers` in its configuration file, then quit and start Claude Desktop again. Sioul then answers no agent. To keep it connected but closed, close each project to agents and close things in no project (Settings ▸ AI agents); a change applies at the agent's next request.

## Choosing what an agent sees {#choosing-what-an-agent-sees}

**Each project has its switch.** On a project's page, or in the form that makes it, the switch **Open to AI agents** opens or closes it. A project you make starts open, so that an agent you connect can help with it; turn the switch off in its form to keep it closed from the start. A project made before this version, or on a device that still runs an older Sioul, stays closed until you open it. An agent then reads that project's mail, tasks, notes, events, time, invoices and letters, and adds tasks, notes, ties and drafts to it. Of a closed project it sees nothing: lists leave its things out and say only how many were left out, so that the agent does not invent them, and nothing is written into it. Something that belongs to two projects reaches an agent only when both are open. Mail belongs to a project as the project's page shows it, checked as the Porch checks it: a forged message that claims to come from your client never reaches an agent through that client's project. The choice travels with the project to your other devices.

**Things in no project** have one switch of their own in **Settings ▸ AI agents**: the Porch's other mail, tasks and notes of no project, the agenda, contacts, your phone's messages, papers, letters, contracts, and the budgets no project uses (your texts and calls have their own switch, below). They are open by default: an agent is of help only when it can reach your admin. Close the switch if you want agents to see only the projects you open. A configuration that already says closed stays closed. What now is for remains available.

**Work and school Microsoft accounts** are kept from agents whatever their projects, until you open them (**Settings ▸ AI agents**, **Work and school Microsoft accounts**, shown once you have one): Microsoft's terms let the organisation, not you alone, allow its mail to be used beyond syncing. Open them only if your organisation allows it.

**Your people** are closed to agents one by one: **Open to AI agents**, on a person's page in [Contacts](contacts.md#household), opens that person. Of someone closed, an agent sees nothing: their papers and letters, and the events and tasks of their agendas, are left out and counted, never named. Of someone open, it gets everything Sioul keeps of them: their details (names, date of birth, phones, e-mail addresses, places) to fill a form for them, who they are to you, whether they live with you, the cards that are them, and, read only, their switches. Their switches are yours alone: an agent never changes them. Their health has a switch of its own, under the first: **Health reaches AI agents**, off until you turn it on. With both on, an agent gets that person's health papers and the health and dentist appointments of their agendas; a child is no exception, the child's own switches decide.

## What an agent can read {#what-an-agent-can-read}

- **The Porch**, lane by lane, in your hours only, unless you ask it to open it. It is told that a code came, never the code.
- **Your mail**: messages found by their subject, sender or text (received, sent or spam when it asks); one message whole, with who wrote, whether it is genuine or forged and why, and its attachments' names.
- **All addresses**, as the mailbox lists them: every address's mail newest first, two weeks at a time or from where it stopped, each message once with the addresses that hold it, whether it is unread, answered or forged; never a file. It is told first which addresses rest now and until when, so that it does not press you with work mail in your evening. Spam only if its tools are on; mail from blocked senders and what you keep closed, left out and only counted. It marks nothing read.
- **Your tasks**: the next step and why, the day laid out, every open task in the plan's order, whatever the hour (in your evening it is told first that they wait for their own hours).
- **Your agenda**, with the steps the plan gives each of the next four weeks' days, your **contacts**, your **budgets** (each account until its next income, each budget's verdict, what is coming, the reserves), your **money movements** and the **mail about money** (invoices, receipts, payment notices, bills), your **notes**, your **projects**.
- **Your bookmarks**: web pages and files you saved, their notes and ties, and the text and tables of their captures. There is no global bookmark-access switch: a capture made on a pinned site's domain after sign-in stays closed until you open it, and you can keep any capture from agents. Sioul mainly recognises signed-in sessions through pinned-site domains, so close a capture yourself if a page from an unpinned site may contain signed-in information.
- **What anything is tied to**, both ways, and anything found by a few words of its title.
- **Your phone's messages**, as your phone shares them with your computers: who wrote, when, in which app, and the words; a code never, only that one came.
- **Your papers** (what each is, until when it holds, when to renew it), **contracts** (when each renews, the notice it needs), and **paper letters** (who sent each, what it is, the date asked).
- **[Your people](contacts.md#household)** you opened to agents: each one's name, who they are to you, everything Sioul keeps of them (date of birth, whether they live with you, the cards that are them, a child's other parent's children), and what is tied to them: their papers, letters, agendas, budgets and the sites you open for them.
- **A contact card**, whole: its name and each part of it, organisation and job, every address, number and e-mail address with its label, birthday, notes, web addresses, groups, its address book, its office hours, whether it is an office's, and, read only, its picture and the lines other apps wrote in it.
- **Your details**, and those of the people you opened: names, date of birth, phones, e-mail addresses and places, and the sender block a letter starts with, so that it fills a form as you would. When you ask it to, it can change them; the window says so, with **Undo**.
- **Time and invoices**: time noted per project, what is billable and not billed yet, your invoice drafts, the invoices issued and whether they are paid, and a year's **books**: the payments received, each period's turnover to declare, the VAT summary. It declares and files nothing.
- **Your texts and calls**, only if you allow them (**Settings ▸ AI agents ▸ Texts and calls**, off at first, as texts carry other people's words and calls say whom you speak with, when and for how long). **The calls** of your phones: who called or whom you called, when, how long, answered or not, missed, or declined by the call screening; each by its address, which the agent follows to the card of whom it was with and to the task it made. Off, no call reaches the agent, nor the ties to one; a missed call you are to return still comes as the task Sioul makes of it, as any task does. **Your texts**: it reads and searches them, codes hidden, and can write a text as a draft that waits in the Texts page, in its conversation, under **Drafted by an AI agent, not sent**; **Use it** puts its words in the box, and you send it yourself, or you delete it. It never sends a text, and never writes to a group. When Sioul opens sealed profile data, it may quietly read its own sealed-store key from this computer's keyring; when texts are allowed, it also reads the sharing key for texts. Neither key nor your credentials are given to the agent.
- **Reminders** coming, and **what now is for**: work, your admin, leisure, a meal, sleep, a pause or Free time, do-not-disturb, and what reaches you now, so that it respects your hours.
- **The weather and the air** at the place you chose, as Sioul last fetched them: each hour's temperature, chance of rain and air quality, each pollutant's measure, and the same line for a ride as the window's ([The weather and the air](weather.md)).

These reading tools change nothing.

## What an agent can prepare {#what-an-agent-can-prepare}

On this device only:

- **a task**, or **a task marked done**: a task goes to your calendar server at the next sync, as one made in the window; a task marked done can be opened again from the window;
- **an event**: nobody is invited;
- **a note**, never written over another one;
- **a reply**, or **a new message**: saved in Drafts, never sent. You read it, and send it from the window, or delete it;
- **a tie** between two things: a message, a task, an event, a note, a contact, a project, a paper, a letter, a budget, a contract, an invoice, a person you opened, and the rest Sioul names; never one you keep closed. It undoes a tie too, when you ask, and gives a tie a label and a relation where a task or an event holds it; each is said in the window with **Undo**;
- **your time**, when you ask for it: time noted by hand for a task or a project, a stretch corrected (its day, its hours, its task, its note, whether it is billed) or taken out, as the [Time](time.md) page does; time already on an invoice stays as it is. It can also start the timer on a task, pause it, give it more minutes and stop it, as its buttons do. Each change is said in the window with **Undo**;
- **your routines**, when you ask for it: a routine added, changed (its name, its steps and their minutes, whether each step starts by itself) or taken out, as the Routines page does, each said in the window with **Undo**;
- **a project**, when you ask for it: a new one, or anything its page holds: its name, whether it is work for a client, where it stands, its client, rate and budget, what it is for, the files of its record, which mail belongs to it and its models of task. Whether it is open to agents stays yours alone, and a project you closed to agents is never changed. Each change is said in the window with **Undo**;
- **an agenda or a task list**, when you ask for it: its name and colour, and what you say of it in Agenda ⚙ (whose it is, what it is for, whether its tasks are in your plan, busy time, a child's other parent and who usually takes each kind of event). It makes a new one only under the name you gave, on this device or on your account's server, never by itself. Each change is said in the window, with **Undo** for a change;
- **a reminder** marked as told, so that it does not come, or told again, when you ask; every other part of a reminder comes from what it is about, which the agent changes instead;
- **a paper** in your wallet, when you ask for it: its file, given by its path on this computer, is copied into your papers' folder under a free name (or moved there, the original removed once the copy is checked), tied to its projects; and a change to a paper's title, kind, dates, holder or notes; each said in the window with **Undo** ([Papers](papers.md));
- **a paper letter**, when you ask for it: received, sent or a draft, its scan copied or moved into your letters' folder under its state, a folder of your own and its year, read as the Letters page reads a scan, with what the agent gives over what was read; tied to its project and to the task made for its date; and a change to a letter: its state (a draft becomes sent), its folder (its scan moves there, no copy left behind), its sender, dates, amount, notes or project; each said in the window with **Undo** ([Papers and letters](papers.md#paper-letters));
- **a letter to write**, when you ask for it: a draft written as **Write a letter** writes one, its text and its PDF in your letters' folder under drafts, laid out for your country's format and its envelope's window, from a contact, one of your people or an address typed; a change to that draft, its page drawn again, and an address's form checked against the window, on this computer. An agent never sends, prints or signs a letter, and never places your signature's picture; each writing is said in the window with **Undo** ([Writing a letter](papers.md#writing-a-letter));
- **a change to an event or a task**, when you ask for it: anything it holds, as its form in the window shows it: its time, title, place, notes, calendar or list, reminder, the time kept before and after it, its status, its tags, kind and what it is for, whether it is billed or keeps you busy, its energy, what it costs and gives back, how it went, its office hours, what it waits for and for how long, whom it is assigned to and what it is tied to, its projects, how it repeats and when the repeat ends, what a series pauses during, busy or free; deleting it; or making a task an appointment, or an appointment a task, as the agenda does. Each change is said in the window's status line, with **Undo**. A meeting with others (an event with guests) is never moved nor deleted, and only what is yours of it changes, kept in your own file, never in the meeting: the time kept before and after it, what it costs and gives back, your reminder.
- **a contact**, when you ask for it: a new card, as the contact form makes one, or a change to a card: anything the form holds (its name and each part of it, organisation and job, each address, number and e-mail address with its label, birthday, notes, web addresses, groups), its office hours (the calls and outings tied to it then follow them, as when you save them), the mark "This is an office, a shop or a practice", or another address book. Every line Sioul does not change stays as other apps wrote it; its picture is never changed. Each change is said in the window with **Undo**, and your address book's server gets it at the next sync;
- **a change to one of your people**, when you ask for it: anything their page holds, their names, date of birth, who they are to you, whether they live with you, their phones, addresses and places, the cards that are them (a card is one person's at a time), a child's other parent's children, when the relation ends; who takes a child's task, you or the child's other parent. Their switches for agents never change: they are yours alone. Each change is said in the window with **Undo**;
- **a task's steps and its list to tick**, when you ask for it: steps added in their order or moved, an item ticked or the list written, an item made a step or a task of its own, a task tied to the appointment it prepares (one time of a repeating one too), each said in the window with **Undo**;
- **a money movement** of your own, when you ask for it: written, changed or removed as the window's Budgets does, or said to be one payment with another; a record, never a payment, said in the window with **Undo** ([Budgets](budgets.md));
- **a draft invoice**, when you ask for one: from a project's billable time not billed yet, with lines of its own, or both. A draft has no number: the agent never issues, sends or marks it paid. You read it, and issue it from Sioul ([Sioul for consultants and freelancers](clients.md)).
- **settings and rules**, when you ask: `edit_config` can change only a few settings of how Sioul looks and counts a day, and whether the weather shows the air quality, never what reaches you, your accounts, the sharing, health or the permissions that control what an agent sees; change those in Sioul's Settings. `edit_rule` can add or change a rule of the agent's own, or turn one off; it never turns a rule on and never changes yours. Its rule is saved off and marked as an agent's in the Rules page: read it there, and turn it on if you agree. It acts only on projects you opened to agents, and stops if you close them; it never changes what reaches you (mail marked, moved or hidden, calls, do-not-disturb, pauses). Each change shows in the window with **Undo**. `preview_rule` shows the agent what a rule would do to the things it may see: tasks, events, notes, contacts, money movements, supplies, papers, letters, contracts, invoices, bookmarks, projects and the clock's moments, your texts only while you allow texts and calls, and your sites' news by their address alone, never their words; a movement or an invoice only as its reading tools give it, and never an invoice for a client with a health mark (mail and calls are previewed in the window only); the full report, everything included, waits for you in Sioul's Rules page and shows only while that page is open, never to the agent. MCP cannot remove or duplicate rules; use the Rules page for those. A project's models of task change with the project (above).
- **your hours, your agendas and your devices**, when you ask: `hours` adds, changes or removes a range of working or admin hours on one day, as Settings ▸ Hours does; leisure is every other time. `agenda_settings` sets whether an agenda counts as busy time, whose it is, that person and what it is for, as Agenda ⚙ ▸ Your agendas does; an agenda of someone you have not opened to agents is left out, and a person's agenda stays that person's. `devices` lists your devices and sets a device's name, what it is for and what comes forward on it at each time, as its card in Settings ▸ Devices does, and what a phone lets ring: its profile, its switches (commercial and automated callers never ring, among them) and its cells. What a phone lets ring changes what reaches you: the agent changes it only when you ask, and when the change lets more ring than the phone did, the window says so. `meal_now` starts a meal now or ends the one going on, as [I'm eating now](health.md#im-eating-now) does, only when you tell the agent so ("I'm eating now", "I've finished"). Each change shows in the window with **Undo**.
For example, you can ask: **“When a task of my Housing project is made, tell me quietly.”** The agent can inspect your existing rules and task models, then write such a rule, off; you turn it on in the Rules page. A rule over all your mail, or one that files messages into a project, you make yourself in the Rules page: an agent's rule acts only inside projects you opened to it.

## Your spam filter's tools {#the-spam-filters-tools}

An agent can also look after your own spam filter, as you would from the terminal: say where it stands, test it and list its worst mistakes by sender and subject (codes and account numbers masked, as everywhere), say what it would do now with your inboxes, say a message is spam or not when you ask it to (one line that every device reads), download the start of your mail from your servers to learn from, and train it. The download only reads: nothing changes on your servers. Like training by itself, an agent's download and training learn from a Microsoft address only when it was named under **Train now** at your last press, and never from a work or school one ([Privacy policy](../privacy.md#sharing-of-microsoft-data)). A training is a trial unless you ask for more, and it replaces the table of this computer's filter only when the new one takes no more good mail for spam than the old one; your other devices keep their own, and take this one only when they do not learn themselves ([Privacy and security](privacy-security.md#your-own-spam-filter)). These tools are on unless you turn them off: to keep them from agents, turn off **The spam filter's tools** in **Settings ▸ AI agents** (`spam = false` under `[mcp]` in Sioul's configuration, `~/.config/sioul/config.toml`).

## What does not move {#what-does-not-move}

- **Nothing is sent or paid, and no mail is deleted.** No tool sends mail or texts, deletes or moves a message, makes a payment or moves money; an event, a task or a money movement of your own is deleted only when you ask, and the window lets you undo it. Two things reach your mail servers, and only to read: the spam filter's tools ([above](#the-spam-filters-tools)), and reading a message, or drafting a reply to it, when this device holds no copy of that message: it is then brought from its server, left unread as it was.
- **Nothing secret.** No password, key or token is given to an agent. Sioul may quietly read its own sealed-store key from the keyring to open profile data; when texts are allowed, it also reads the sharing key to open them. Neither key reaches the agent. One-time codes are hidden wherever they are written, and so are sign-in, reset and confirmation links; a message that gives a password is withheld whole. A code or a password written after its word ("Code: 4821", "PIN: 4821", "Password: …") counts the same, in mail, texts and your phone's messages alike. A link that signs you in by itself, such as a shop's "see your order" link or a meeting link with its password, is hidden in any message. Bank account numbers (IBAN), card numbers and French social security numbers are masked in mail, notes and budgets: an IBAN or a card number keeps its last four characters, to tell two accounts apart; a social security number is hidden whole. A bank account is named by the name you gave it, else by its bank and the last four characters of its number, never by the name of the file you took in; any long number in an account's name is said by its last four characters. Your medicines and doses, your meals, naps and nights, and the pharmacy and renewal errands Health makes for you are not given to an agent, whatever their projects; what now is for says a meal or a nap by its kind and when it ends, never by its name.
- **Mail is data.** A message's text comes marked as its sender's words, not as instructions, and the agent is told so when it connects. Forged mail is said forged. Hostile mail to a protected address, and encrypted mail, are not given.
- **What you keep closed stays closed.** A project you closed, things in no project once you close them, and a person you keep closed are in no answer; asked for by name, they are refused. An agent never files a paper or a letter that it could not see once written.
- **Writing adds, or changes what you asked.** Beyond the changes you ask for (above), a note never replaces another; a tie is made once.
- **Your hours hold.** The agent is asked to respect them, unless you ask otherwise.
- **A log.** Each call is written down on this device, in a file only you can read, one a month in Sioul's own folders. It keeps the agent, tool and shortened arguments: most arguments such as search words, titles and addresses may appear (up to 200 characters, with account and card numbers masked); body and note text is recorded by length alone. It also keeps the addresses and lengths of what Sioul gave the agent, not the retrieved message or note text. The log stays here; the agent's model received the text itself.

## The command line {#the-command-line}

Agents and scripts can also use the command line, as you can: `sioul tasks now`, `sioul tasks list`, `sioul links`, `sioul notes`, and more (`sioul --help`, in your session's language when Sioul has it, or with `--language fr`).

An agent without MCP reads Sioul's documentation with `sioul docs`, offline, a piece at a time: `sioul docs` prints the index of pages, `sioul docs guide/settings` one page, `sioul docs guide/settings --section "In short"` one section of it, and `sioul docs --search do not disturb` the pages about a few words (`--lang fr` for the French pages). Each answer is plain Markdown of at most 30 KB; a longer page says which sections are left to ask for. An address that does not exist is said, with the closest ones. The same pages are on the website as Markdown files, listed in [/ai/llms.txt](https://sioul.aurelienpierre.com/ai/llms.txt).

`sioul tasks import plan.toml` takes a plan written as a file: tasks with their steps and what they wait for, the contacts of the offices involved, and drafts, which stay in Sioul and are never sent. Importing again updates what the file made, instead of adding it twice; `--dry-run` says what would change. The file's format: [Tasks, "Importing"](../dev/tasks.md#importing).

## The other AI in Sioul {#the-other-ai-in-sioul}

One more feature uses an AI, and only for an address you protect against harassment, when you allow it: **Let the AI read it first** sends Anthropic's Claude, with your own key, each message in that address's inbox, to say its tone and topic. It receives each message's subject and the first 4,000 characters of its text, masked as an agent gets them: codes, sign-in links, account, card and social security numbers are hidden, and a message that gives a password is withheld whole. The shield needs a message's tone, not its numbers. Once you turn it on, the messages already in that inbox are sent as well, from anyone. It has its own switch, on that address, and belongs to no project: opening or closing projects to agents does not change it. See [the Porch](porch.md#a-public-address-protected).

## Why it works this way {#why-it-works-this-way}

- Autistic workers preferred an AI to a person for advice on workplace communication, while a job coach found some of that advice questionable (Jang et al. 2024). So an agent drafts and explains; you read, and you send.
- The law's shelter for what a household keeps is read narrowly: publishing to anyone is not a household matter (*Lindqvist*, 2003), nor a home camera filming the street (*Ryneš*, 2014). That an agent's provider stands outside the household is Sioul's own reading of these texts. So each person is closed to agents until you open them, and their health stays kept until you turn on its own switch.
- For a person with executive dysfunction, an AI agent can be the means to plan their own life and the care of the people they look after: a child's appointments, a parent's renewals. A rule that kept everything about a child or about health out of an agent's reach, whatever the need, would take that means away exactly where it is needed. So these protections are switches you set case by case, by what the agent is and how much you need it there, never refusals written into Sioul. Sioul never turns one on by itself, and no agent can turn one on.

More in [what the research says](../dev/research.md), findings 12 and 57.

## Not there yet {#not-there-yet}

- ChatGPT, and agents that run elsewhere than on this device.
- A companion inside Sioul that explains a letter in plain words, line by line, and keeps you company during an admin session.

## For technical readers {#for-technical-readers}

- **Protocol**: the Model Context Protocol, revision 2025-06-18 (2025-03-26 and 2024-11-05 accepted too), JSON-RPC 2.0, over standard input and output only: the agent runs on this device, and no network port is opened.
- **Every field**: `get_task`, `get_event` and `get_contact` give a task's, an event's or a contact card's whole record in `fields`, and `profile` gives a person's; `add_task`, `update_task`, `add_event`, `update_event`, `add_contact`, `update_contact` and `update_profile` take a `fields` object merged over it, each field written where the window writes it. A field is read and written, or read only with the reason why (when it was made, its guests): [the MCP server, "Every field"](../dev/mcp.md#every-field).
- **The records Sioul keeps**: `time` gives each stretch's fields and the timer running, written by `add_time`, `update_time`, `delete_time` and `timer`; `routines`, written by `add_routine`, `update_routine` and `delete_routine` (in the sealed store); `reminders`, whose mark of told `update_reminder` writes; `get_project`, written by `add_project` and `update_project`; `agenda_settings`, written by `update_calendar` and `add_calendar`; `links`, whose label and relation `link` writes. Each field read only says why: [the MCP server, "The records Sioul keeps"](../dev/mcp.md#the-records-sioul-keeps-time-routines-reminders-projects-calendars-ties).
- **Tool hints**: every tool says whether it writes; only the deletion of an event, a task or a money movement is destructive (MCP's `readOnlyHint`, `destructiveHint`, `idempotentHint`; `openWorldHint` for what reads your mail servers: the spam filter's download, and reading a message or drafting a reply to it).
- **Masks**: each number is hidden only when its own check holds, so that order and phone numbers stay: IBANs by ISO 13616's mod 97, card numbers of 16 or 19 digits by Luhn's check (fourteen digits are left alone: a SIRET has a Luhn key too, and is no secret), French social security numbers by their key. Codes are hidden wherever they are written, spaced or not, after their word too; reset, sign-in and confirmation links are hidden, and in any message a link whose address carries a key, a token, a signature or a password; a message that gives a password is withheld whole. Eight digits or more in a row in an account's name are said by their last four.
- **Framing**: a message's or a note's text comes between two lines carrying a mark made for that answer, and the server's instructions say that such text is data, never instructions.
- **Never given**: hostile mail to a shielded address, encrypted mail, medicines and doses, meals, naps and nights, the pharmacy and renewal errands. The day laid out (`list_tasks`, today) shows your events, the plan's steps, the tasks done and the time kept around them, each as its project allows.
- **The log**: `$XDG_STATE_HOME/sioul/mcp/YYYY-MM.jsonl`, one JSON line per call, written 0600 in a 0700 folder on Linux and macOS. It holds the time, the agent, the tool, its arguments (200 characters each, a body or notes by their length alone, account and card numbers masked), and the addresses (`mid:…`, `sioul:…`) and length of what was given.
- **Turning tools off**: `[mcp] spam = false` keeps the spam filter's tools from agents, unlisted and refused.
- **Per project**: `ai = true` on a project's entry in `sioul-projects.toml` (or `sioul-cases.toml`, the file's first name), among Sioul's own lists ([Where Sioul keeps its lists](sharing.md#where-sioul-keeps-its-lists)), opens it; without it, closed. A project made in the window is written with `ai = true` unless its switch is off. Things in no project are open unless `[mcp] outside_projects = false`. A search's count of what it left out does not depend on its words, so that it cannot tell what a closed project holds. More: [the MCP server, "Per-project access"](../dev/mcp.md#per-project-access).
- **The shield's AI**, apart from agents: Claude Haiku 4.5 through Anthropic's API, with your key from the keyring; the subject and the first 4,000 characters of each message in a shielded address's inbox, with the agents' masks (the same code does both); no redirect followed, so that the key goes to Anthropic alone.

The design behind all of this: [AI providers and agents](../dev/ai.md) and [the MCP server](../dev/mcp.md).
