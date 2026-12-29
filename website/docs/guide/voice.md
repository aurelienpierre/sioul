---
description: Voice in Sioul - a message, a conversation, a mail, a note, a task, an event or the day read aloud by a voice inside Sioul, on a phone with the screen off or in the car; voice messages written down on your own devices, several engines compared and their doubts underlined; no code or password ever said aloud, no sound sent to a service.
---

# Voice: reading aloud and writing down {#voice}

!!! warning "Not built yet"
    What this page describes is not in Sioul yet: no version has it, and nothing of it shows in the window. The page says what is intended.

## In short {#in-short}

Sioul reads aloud what you point at, with a voice that runs inside Sioul, and writes down the voice messages it holds, on your own devices. It never speaks by itself, never says a code, a password, a sign-in link or an account, card or social security number, and no sound goes to an online service.

## Set it up {#set-it-up}

1. **Settings ▸ Voice**, on each device: its voices and engines are its own.
2. **Read aloud**: a line per language you read, with its voice, its size and **Listen**, which says one sentence. **Other engines…** lists the other voices for that language, each with its size and what is published about it, with **Download** or **Remove**. Then the pace, from 0.8 to 1.5 times; on a phone, **The headset's or the wheel's Play button reads what's new**, off at first.
3. **Transcribe**: its switch, off until you turn it on; a line per language with its engines, the first one first, the others as second opinions; and **Settle with the online assistant**, off ([Several engines, one text](#several-engines-one-text)).
4. **Each model is a download you start**: its size is said first, it waits for Wi-Fi unless you say otherwise, and its file is checked before use. On a computer, writing down uses faster-whisper, installed with Python (`pip install faster-whisper`), and the folder of its models, named in Settings ▸ Voice; Sioul never fetches a model by itself.

The voices first offered: Piper's `siwis` for French, a Piper voice for English (63 MB each), any other language's when you first ask to hear it. The engines that write down: on a computer, Whisper `large-v3`, with Whisper tuned for French as a second opinion; on a phone, Whisper `small` at a touch (190 MB) and `large-v3-turbo` while it charges (574 MB). Another voice or engine is a line of **Other engines…**: none is flawless, so none is fixed.

## Reading aloud {#reading-aloud}

- **Read aloud**, in the menu of a message, a conversation, a mail, a note, a task, an event or the day, reads it; on [Conversations](texts.md), it reads every new message. Anything else is read by its card, its title then its fields. On a computer it is also in the palette (Ctrl+K).
- **On a phone**, start it before you drive, or pin the shortcut **Read what's new** to your home screen. The screen may go off. The sound goes where Android sends media: the car's Bluetooth, a headset, the loudspeaker.
- **The buttons**: Play and Pause (a pause resumes at the start of the sentence cut), Next (the next thing), Previous (this thing again; twice, the one before), Stop. The same on a headset, the steering wheel, the lock screen's media notification (which says "Playing", never whose words), a button of the status line that exists only while a reading runs, and a keyboard's media keys.
- **It pauses for good** when the sound would go to the loudspeaker: a headset unplugged, the car left. A call, a navigation instruction or another app's sound pauses it; it resumes after a short one.
- **What it says**: across conversations the newest first, inside one the order it was written in; the author and the time once per run; never a count; in a batch, only what the Porch would show now. A mail is read without its quote, its signature or a link's address ("a link to laposte.fr"). What was heard to its end is marked read; what was cut stays unread.
- **Never said aloud**: a code, a password, a sign-in link, an account, card or social security number, whatever Settings ▸ AI agents opens; a message that is a code is said by its head alone ("A code from your bank. It is on the screen."). A code spoken inside a voice message is sound, and is played as it is.
- **Not aloud**, in the same menu, on a conversation, a person's card or a project: a batch then says only who wrote and when; pointed at directly, it is read.
- **Abbreviations** are said in full, from the list **Reading aloud** in Settings ▸ Words.
- Each thing is read by the voice of its language, else by the interface's. **Read aloud** and **Stop reading** take a key only once you give them one, in Settings ▸ Keys.

## Writing down {#writing-down}

- **Under a voice message**, its words, with one muted line: "transcribed, may contain mistakes". The sound is one touch away, played in place. A voicemail your operator sends by mail, a sound attached to a mail, a sound of a multimedia message, a voice note of Signal or WhatsApp in Conversations, a sound of your notes: each gets its words.
- **When**: once **Transcribe** is on, the computer writes a sound of ten minutes or less down by itself within a minute of its arrival; a longer one, and what came before you turned it on, at a touch: **Transcribe**. On a phone, **Transcribe** under a sound writes it in seconds, and the large model writes it again while the phone charges. A transcript reaches your other devices with its message.
- **From another app**, on a phone: share a voice message to **Transcribe with Sioul**. It is written down at once, on a card with its player; Add ▸ makes a note or a task of it. The phone keeps it thirty days, so the same sound arriving later in a conversation finds its words.
- **A voice memo** of the Notes page becomes a written note beside its sound, the memo under the words ([Notes](notes.md)). A recording you dropped into your notes is written down only at a touch.
- **On a phone, dictation** into any field is your keyboard's own voice input: it writes into Sioul's fields as into any app's.

### Several engines, one text {#several-engines-one-text}

When more than one engine heard a sound, their versions are compared word by word. Where they agree, the word is sure. Where they differ: a name of your cards wins, digits stay as the heaviest model heard them, and with three versions the majority wins. What is still disputed may be settled by a model of the [assistant](assistant.md): a local one, or an online one only once **Settle with the online assistant** is on, which sends the disputed sentences, masked, never the sound, never for a person or a project kept from agents. With several models, each chooses and the majority wins. A model only chooses among what your engines heard: it cannot add a word. With none, the comparison alone decides.

**A doubt is a dotted underline**, and nothing else. A touch shows what each engine heard ("large-v3: Quimper", "small: Campaire"), each with **Keep**, which makes it your correction. The transcript's menu has **Copy**, **Correct…**, **Versions…** (each engine's whole text) and **Transcribe again**, which runs now what would otherwise wait: a heavier model, the second opinions, the model that settles. Second opinions run when the computer has nothing else to do, one model at a time.

**Nothing acts on a transcript.** No link is made of a number or an address heard, no rule reads it, and a code heard is not taken for a code. It is searched like a message's words, sealed like its message, and goes where its message goes; a message its author deletes takes its transcript with it.

## AI agents {#ai-agents}

An agent reads a transcript with its message, masked as the message's words are, and left out with it when its message is kept from agents. When you ask, it writes your correction or asks for a transcript, each said in the window with **Undo**. No tool makes Sioul speak.

## Why it works this way {#why-it-works-this-way}

A voice reaches everyone within earshot, and Sioul cannot know who is there: so it speaks only when you ask, only what you point at, pauses when the sound would move to a louder place, and never says a secret that works by itself.

No engine is flawless: the best published French is about one word wrong in twenty on clean read speech, and a voice note in a street does worse. Voting between recognisers, as ROVER does (Fiscus 1997), often beats each one; but a vote can hurt when the systems are unequal or the sound is bad, and a language model that rewrites freely invents and over-corrects (Kumar and Sachdeva 2026), where one that reads the versions' disagreements can beat the vote (Prakash et al. 2025). So the vote comes first, a name you know wins, digits are never guessed, and a model may only choose among what your engines heard.

??? info "Sources"
    - J. G. Fiscus, "A post-processing system to yield reduced word error rates: Recognizer Output Voting Error Reduction (ROVER)", IEEE workshop on speech recognition, 1997, <https://www.nist.gov/publications/post-processing-system-yield-reduced-word-error-rates-recognizer-output-voting-error>, its abstract read 28 December 2026.
    - Kumar and Sachdeva, "RECOVER", arXiv 2603.16411, <https://arxiv.org/html/2603.16411>, read 28 December 2026.
    - Prakash et al., "Better Pseudo-labeling with Multi-ASR Fusion and Error Correction by SpeechLLM", Interspeech 2025, <https://www.isca-archive.org/interspeech_2025/prakash25_interspeech.pdf>, read 28 December 2026.
    - The Open ASR Leaderboard's paper, table 4 (French), <https://arxiv.org/html/2510.06961>, read 28 December 2026.

## For technical readers {#for-technical-readers}

- **Engines are plug-ins**: a speaker (sentences and a language in, raw sound out) and a transcriber (a sound in; words with their times, the language heard and a confidence per word out). Four adapters: sherpa-onnx (Piper's voices and recognisers exported to ONNX, inside Sioul), whisper.cpp (inside Sioul, a phone first), faster-whisper (a child program on a computer, the sound through its pipe, never a file in clear, `HF_HUB_OFFLINE=1`), and any program that speaks the same lines. The models are a catalogue, each with its files' addresses, sizes and pinned hashes; none is named elsewhere in the code, and none is online.
- **Per device**, in `[device.<id>.voice]`: `speak` per language, `transcribe` per language, the first engine first.
- **A transcript** is a line per engine's version (its words, times, confidences, model) and one for the text made of them (`reconciled`, with its doubts), sealed and padded as the texts are, in the part of the sharing its sound travels in. Sioul plays the sound it makes itself, so the media buttons reach it; nothing spoken is kept.
- **From the command line**: `sioul say <address>` prints what would be said, `sioul voice engines` lists the catalogue and what is installed, `sioul transcribe <file>` writes a sound down.
