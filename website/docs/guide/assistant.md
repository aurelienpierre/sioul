---
description: The assistant inside Sioul - ask in your own words in a card of the window, and Claude, ChatGPT or a model on your own computer acts through Sioul's own tools, with the limits of any AI agent, each change said with Undo; your key on each device, the provider named at all times, a monthly cap.
---

# The assistant: Claude, ChatGPT or a local model inside Sioul {#assistant}

!!! warning "Not built yet"
    What this page describes is not in Sioul yet: no version has it, and nothing of it shows in the window. The page says what is intended.

## In short {#in-short}

In the card **Assistant**, you write what you want in your own words, "Move the piano to 16:00 and put the shopping before tonight's appointment.", and a model acts on your Sioul through the same tools an outside [AI agent](ai-agent.md) uses, with the same limits: it reaches what Settings ▸ AI agents opens, sends no mail or text, changes no meeting with others, moves no money. Each change is one line with **Undo**. It answers when you write, and never speaks first.

## Set it up {#set-it-up}

1. **A key, on each device**: **Accounts ▸ Your accounts ▸ AI providers**, a row for Anthropic and one for OpenAI, each a secret field kept in this device's keyring; **From Bitwarden…** under it fills it. Saving asks the provider's list of models once, then says "Key accepted", or why not. The protected addresses' AI reading uses the same Anthropic key, from the same place. A key never travels: give it on each device.
2. **Or a local model**: a server on this computer or on your own network (Ollama, llama.cpp's server, LM Studio, vLLM), its address in the assistant's ⚙. Nothing leaves your devices and nothing is billed. Sioul offers the models the server lists, never one that Ollama runs in its cloud (`OLLAMA_NO_CLOUD=1` turns that off), and takes only an address of this device or of a private network.
3. **Open it**: its button in the status line, ++f7++, or the palette (Ctrl+K). Both show once a key is given on the device, or a local model set, and while **AI agents** is on.
4. **Its ⚙**, three things: what leaves your device, said once ([below](#what-leaves-your-device)); the model, one drop-down: those of each provider whose key this device holds, without the ones your key cannot use, and, under **Local**, the models of your server; and what this month has cost, estimated, with a monthly cap on this device, set at first and yours to change or clear. Set a spend limit in your provider's own console too: no fault of Sioul's can pass it.

The provider and the model are named at the card's top at all times.

??? info "Models and prices planned on 28 December 2026"
    Models and prices change often: these are the ones the design was made with, and the version that brings the assistant may have others.

    - **Models**: Claude Opus 5.6 at first; Claude Sonnet 5.6, Haiku 5.5 and Fable 5.2; ChatGPT's GPT-6.2 Sol, GPT-6.3 Astra, GPT-6.1 Terra and GPT-6 Luna.
    - **Cost, estimated on Claude Opus 5.6**: about 0.16 $ for a short question, about 0.49 $ to sort the morning's mail.
    - **Cap at first**: 20 $ a month on each device.

## Using it {#using-it}

- **Write**, then **Send** or Ctrl+Enter; Enter makes a new line. While it works, the button reads **Stop**; Escape stops it too, else closes the card.
- **The card in view**: when a card is open, a pill above the field names it ("Piano ×"), and your next message carries it: "move it to 16:00" needs no name. × takes it off. A thing kept from agents gets no pill.
- **Each change is one line**: "Task changed: Piano, at 16:00 · Undo"; undone, "Undone". Undo holds as long as what it changed is as the model left it. Reads fold into one line ("3 reads · Agenda, Tasks"), a press unfolds them; a call Sioul refused says "Refused by Sioul". On the last line of a turn that changed several things, **Undo this turn** takes them all back, newest first.
- **A thing it names** opens its own card, with "‹ Assistant" at its top to come back. Closing the card loses nothing: a turn under way goes on, and its changes are said in the status line with **Undo**.
- **Conversations**: the drop-down at the top lists them, **New** starts one, and one is deleted with **Undo**. Once a conversation has rested a day, it keeps your words, the model's and its lines, not what the tools read: taken up again, the model reads again by address what it needs.
- **When it cannot**, one line where its answer would be: "No key for Claude on this device.", "The keyring is closed.", "Offline." (your text stays in the field), "The key was refused.", "Claude is busy: try again in a moment.", "The model refused to answer.", "The month's cap is reached.", "Cut before the end." with **Resume**, "Stopped after 25 steps." with **Continue**, "A long conversation: a new one will cost less." with **New**.
- Its thinking is not shown. No welcome text, no suggested questions, no notification.
- **In a terminal**, `sioul chat` is the same assistant; `sioul chat --usage` says the month's figure.

## What it may do {#what-it-may-do}

- It reads and changes what **Settings ▸ AI agents** opens, as any agent, and is listed there among the agents connected lately. Codes and passwords are always masked for it, even where you open them to outside agents: the Porch shows them to you.
- It sends no mail or text (its drafts wait for you), never writes, moves or deletes a meeting with others, moves no money, does not search the web, and is sent no picture and no file: it has Sioul's tools and nothing else.
- Its settings are yours alone: no agent changes them, the assistant neither. Its conversations are not a type of thing that agents read.
- When Claude refuses to answer, the same request goes to an earlier Claude model within the same call, and its line says so.
- What other people wrote, in mail, notes or messages, is data: the model acts only on what you asked, tells you what such a text asks for, and never gives a tool an address taken from it unless you asked for that address. Such a text can still lead it to change your own things: each change is one press to undo.

## What leaves your device {#what-leaves-your-device}

- **With Claude or ChatGPT**, what you write here and what the assistant reads in Sioul to answer goes to the model's provider: Anthropic for Claude, OpenAI for ChatGPT. It reads only what Settings ▸ AI agents opens to it, your health included while it is open there; codes and passwords never go. The provider keeps the exchanges 30 days at most and does not train its models on them; an exchange its automatic checks flag may be kept longer. Nothing guarantees that its servers are in Europe.
- **With a local model**, nothing leaves your devices: what you write and what it reads go to the program that runs the model, on this computer.
- **Each request** is a line of a log on your device: the provider, the model, the tokens and the cost, never the words.
- **Its conversations** stay on the device that began them, sealed, until you turn on **The assistant's conversations** in Settings ▸ Sharing, on each device; then another device reads them, and **Continue here** begins a new one from a conversation's words.

## On a phone {#on-a-phone}

- The card is the whole page, the field above the keyboard; Back closes it. The tools run inside Sioul: no port is opened, and no other app reaches them.
- **Your computer's model**, as an option, off at first: give the phone your computer's private address. What the assistant reads on the phone then goes to that computer over your network, unencrypted, and any device on that network can ask that computer's model. Ollama listens beyond its computer only once you set its `OLLAMA_HOST`, and has no password: llama.cpp's server with `--api-key`, or a tunnel of your own, is safer.

## A local model {#a-local-model}

- **Sioul chooses its tools**: eight reading ones always, four more at most for the turn, from your words and from what the conversation already named. Every call is checked against its tool before it runs; after three failed calls in a turn, one line says "This model cannot manage it."
- **The trial**: twelve cases on invented data, run once for each model, about three minutes. Eleven right or more, it may write, each change with **Undo**; fewer, it reads only. Its line under the model: "Trial: 11 of 12 · reads 140 tokens a second, writes 8". **Writes**, beside it: as the trial says, always, or never.
- **Slow on a modest computer**: with four cores and a 4 GB graphics card, a model of 4 billion parameters answers a short question in two or three minutes, one of 2 billion in about forty seconds; the trial says whether either may write. A stronger machine does better.

## Why it works this way {#why-it-works-this-way}

- **Tools on demand.** The list of Sioul's tools weighs about 80,000 tokens: sent whole, a short question would cost about four times what it costs with a few reading tools loaded and the others found when needed (estimated on 28 December 2026).
- **Undo, not questions.** A change asks nothing and is said with **Undo**, as everywhere in Sioul; a whole turn is one press to take back.
- **A small model needs help.** With many tools, small models choose wrong more often: in one measure, at 108 tools two of them fell from 87–88 % of right calls to 74 % and 68 %, and a small model left to search for its tools itself ended at 30 %, where the program choosing for it kept 76 % (Comet, 7 December 2026). So Sioul chooses, checks every call, and lets a model write only once it passed the trial.

??? info "Sources"
    - Anthropic, API and data retention, <https://platform.claude.com/docs/en/manage-claude/api-and-data-retention.md>, read 28 December 2026.
    - OpenAI, your data, <https://developers.openai.com/api/docs/guides/your-data>, read 28 December 2026.
    - Comet, "Small models, big tool catalogs", 7 December 2026, <https://www.comet.com/site/blog/small-models-big-tool-catalogs/>, read 28 December 2026.

## For technical readers {#for-technical-readers}

- **On a computer**, the window starts `sioul mcp --inside` as a child and speaks MCP to it over its standard input and output, as an outside agent's program does: the same tools, gates, masks and log. On a phone, the same server runs in Sioul's own process.
- **Raw HTTPS** (ureq) to Anthropic's Messages API and OpenAI's Responses API (`store: false`), behind one trait; for a local model, Ollama's own `/api/chat` (`num_ctx`, `keep_alive`, `think: false`) or the OpenAI-compatible chat API. The providers' addresses are constants; no redirect is followed.
- **Keys** in the system's keyring, service `sioul`, "Anthropic API key" and "OpenAI API key"; never in a file, a log or a tool's answer.
- **A conversation** is one file, `data/chat/<id>.jsonl`, sealed and appended line by line; the month's usage is `state/chat/usage/<device>/<month>.toml`, tokens and cost, no words. `[ai] default`, `[ai.claude] model`, `[ai.chatgpt] model` and `[ai] cap` travel with your settings; a local server's address stays this device's own.
