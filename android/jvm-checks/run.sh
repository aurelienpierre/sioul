#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright © 2026 Aurélien Pierre
#
# The phone's Java, checked on a computer's JVM against what Rust decides: no
# phone, no emulator, nothing built by Gradle.
#
#     android/jvm-checks/run.sh [--no-javadoc]
#
# Sioul's Java (android/package/src) is compiled against android-36 with a
# stand-in R, the resources' ids the Java names (made here from its sources:
# javac needs them, the checks never read them); then each check runs with
# org.json's own jar first on the class path, since android.jar's org.json is
# a stub that throws. The checks hold the pure parts, as Rust's tests do:
# - HoursCheck: the hours' handle of each process (SioulApp), read from the
#   sources: every call into Rust that reads the hours takes it first, every
#   Java call hands it, main.cpp passes it on, and no static holds it;
# - DecideCheck: Calls.decideFor, on the cases of calls.rs's
#   who_rings_when_and_what_always_rings;
# - TableCheck: the calls' table as Rust writes it (the matrix of what reaches
#   you), read by Calls.Table.of, then decided;
# - KeyCheck: Calls.key against phones::key, on the Rust test's own numbers;
# - LogCheck: the log of calls screened (Calls.line, Calls.append), as Rust
#   reads it; with SIOUL_CALLS_SAMPLE, its lines are written there for
#   calls::tests::java_s_lines_read_here (tools/final-pass.sh does both); the
#   numbers you called, kept 14 days at most and only while the call
#   screening counts them (Calls.rememberCalled, Calls.calledAt); a row of
#   the phone's call history as Rust reads it (Calls.historyRow); this
#   phone's own numbers, one per SIM, as Rust reads them (Calls.ownNumbersLine);
# - ModeCheck: Sioul's modes (PauseMode's policy from Rust's ask, which modes
#   let a channel through), a conversation's key against Rust's
#   (AppNotes.talkKey), the conversations forgotten, Android's pages for a
#   conversation, what the phone's address book is asked of who wrote
#   (AppNotes.lookup: a contact's link, a tel: number, a mailto: address, a
#   name) and, read from the sources, that the listener says it was asked;
# - HeardCheck: the phone's own do-not-disturb heard both ways
#   (DndHeard.decide), a mode's kind, a mode the phone holds;
# - CardCheck: the full card on the home screen (HomeCardToday.Lines.of):
#   today's date and weather at a time, the Porch's lines, Now's, when it
#   draws again, a card of version 2, an older Java meeting version 3; with
#   SIOUL_CARD_SAMPLE, the card Rust's homecard::tests::the_file_java_reads
#   wrote there.
# - MainThreadCheck: Android's main thread in Sioul's own process reads and
#   writes no file for the home screen's cards: the drawings' thread runs
#   each work in its order, off the caller's thread (HomeCard.inOrder); read
#   from the sources, every broadcast of the cards handed to it, held open
#   (goAsync) and let go within ten seconds, nothing else drawing or reading
#   the card there; a tap or a press that opens Sioul (HomeCardOpener,
#   ReminderOpener, PauseOpener): Kept's « soon » (read at once, written
#   sealed later, never once removed or handed over again), the notices'
#   taps and the pause's presses handed over as those kept are; from the
#   sources, Sioul started first, the writing on a thread of its own, the
#   takers taking what waits.
# - AgendaCheck: the agenda's list (HomeCardRows.rows): from version 4 each
#   day's dates asked at its head, their words as they hold then and their
#   taps, a date gone with its day, when the list draws again; a card of
#   version 3 listing its events as before and no date; with
#   SIOUL_CARD_SAMPLE, the dates of Rust's card.
# - MessagesCheck: what the listener says for your computers
#   (PhoneMessages.notice, PhoneMessages.message), under the names
#   phonemsgs.rs's `Extra` reads: visibility, times, pictures by their type.
# - TextsCheck (texts): the texts read from the provider, a part's result and
#   a long text's parts still on their way (Texts.sms, Texts.mms, TextSend.line,
#   Texts.segment) on stand-in rows, as texts.rs reads them.
# - AttachmentsCheck: a mail attachment handed to another app (Attachments:
#   its content:// address and the way back, its type, ACTION_VIEW read
#   only, the question where to save), and the provider's folders and the
#   manifest, read from the repository (its root as the property sioul.root).
# - EventNotesCheck: every notice Notices posts is private, its public
#   version saying only what Rust gives for it (a count, a code's title) or
#   that Sioul has a reminder (composed tasks §7.3);
# - SignInCheck: an extension's sign-in screen (SignIn.decide, host, said):
#   which navigations load (https), which is given back (the address
#   watched for), which are refused, and the site named above the page.
# - RecentsCheck: Recents' picture of Sioul off while a health card is open,
#   read from the sources (android.jar's Activity is a stub): the bridge's
#   Activity.setRecentsScreenshotEnabled on Android 13 and later only, on
#   Android's main thread, never FLAG_SECURE (the security key's and the
#   recovery code's), the
#   doses' alarms untouched, and main.qml's guard of the Health page, a
#   dose's question and a prescription's date.
# - ChannelsCheck: no badge on Sioul's icon: every notification channel is
#   made by Channels.quiet, its badge off, and none elsewhere (read from the
#   sources, as android.jar's NotificationChannel cannot be made here).
# - AlarmCardCheck: the system's next-alarm card opens the phone's alarms
#   (AlarmClock.ACTION_SHOW_ALARMS), Sioul only when no app shows them, and
#   the manifest lets Sioul see the clock apps; a waking that comes while
#   something rings rings its own ten minutes (read from the sources).
# - StepsCheck: the background service's steps asked for later
#   (StepService.Later.of: a folder's never in place of a message's), the
#   files that bring a step (StepService.othersFile), whether the texts'
#   import asks Android (Texts.changedSince), whether a message received
#   brings a step soon (Texts.grew), and how an inbox's newest id is asked
#   for (Texts.newestBy: the limit in the sort, else the plain sort).
# - DayNotesCheck: the end of work's notice, the night's and a meal's
#   (Notices.Said.of: each notice's thing and buttons and what each opens,
#   from the words Rust gives, which eventalarms.rs's own test reads in this
#   check), the presses kept apart (Notices.requestCode), what a press may
#   open (ReminderOpener.opens), and no words kept for them (EventAlarms.isDay).
# - RepliesCheck: a reply from your computers (Replies.choose, refusal, live):
#   each app's Reply and Mark as read found by what they mean, on stand-ins
#   shaped as Signal, WhatsApp, Telegram (a bot's buttons), Element X, /e/OS's
#   Message (Delete, Block filed as Mute, Call) and K-9 Mail make theirs; a
#   Reply that cannot be filled, one that opens the app, one that asks for an
#   unlocked phone; swapped titles, another order, the car extender's and the
#   watch's; the notification by its name (Rust's `replies::notice`), gone, or
#   another profile's.
# - SecurityKeyCheck: your security key held against the phone, read from the
#   sources (android.jar's NFC classes are stubs): no tag filter in the
#   manifest, NFC not required; reader mode only in SecurityKeyLink, on while
#   a band asks, the key let go (ignored until it leaves the field) before it
#   ends; the screen kept from captures meanwhile; nothing of an APDU logged
#   in Java or in main.cpp's bridge, each command and answer wiped; plugged
#   in: no USB filter, the smart card interface claimed alone, Android asked
#   once for each plugging, the key powered off and given back.
# - DoseAlarmsCheck: what Android holds of the doses' alarms (DoseAlarms.Plan):
#   two processes handing in either order from one record, a dose asked again
#   at waking kept, a past one never armed left alone, a first hand arming again;
#   and the repeats: a dose reminded and still listed keeps its alarm at its
#   next repeat, one no longer listed is cancelled, a repeat of a dose long
#   past is armed, and a repeat's reminder sounds again over the one shown;
#   the notices that sound come one after the other, the first at once; a dose
#   Android refused rings once its notices are allowed.
# - CcidCheck: Ccid.java (the key plugged in) against a stand-in reader: the
#   messages' bytes and sequence numbers, packets and the zero-length one,
#   answers across transfers, a key waiting for a touch (time extensions),
#   an answer to another message, a reader's failure, a key unplugged, the
#   messages wiped once sent.
# - MailOpenCheck: a message opened from the phone by its address (the
#   unified mailbox's part 2): ReminderOpener.opens takes "mail" with mid: or
#   sioul:mail/ and refuses a path; the home card's rows (HomeCardRows.opens)
#   and codes by their address, an older card's row by its file, else the
#   Porch; new mail's notice (MailNotes.said): a button per message Rust
#   names (`opens`), a tap the first, else `open`'s message or the mailbox
#   (part 5); read from the sources, no intent naming a file (no file:
#   address, no Uri.fromFile), a notice's taps made from a checked address
#   alone (Notices.opening), and no notification's text, code nor key logged.
# - EventOpenCheck: an event opened from its reminder by its address
#   (ReminderOpener.isEventAddress: sioul:event/ and its UID, with the time
#   it reminds of or without; a path refused), a notice an older Sioul
#   posted with its file still opened; every thing a notice is about
#   (ReminderOpener.isNoticeAddress, which eventalarms.rs's test reads
#   alike), the words said when Rust is silent with the event's address
#   (EventAlarms.fallen); read from the sources, no intent of EventAlarms'
#   own.
# - ShareCheck: a calendar file opened (ShareActivity.insideOwn): a file:
#   path into Sioul's own folders refused as the system resolves it (written
#   inside, "..", a link to a file or a folder of Sioul's, a root named by a
#   link), one elsewhere taken; the manifest's VIEW of calendar files.
# - ChosenCheck: a file chosen in one of Sioul's dialogs (Chosen): the bound
#   and the room before a byte is read, only content:// addresses copied or
#   written to, the names a provider gives cleaned as a shared file's
#   (ShareActivity.cleaned); read from the sources, its reading the share
#   sheet's and its writing the attachments', the verbs routed, no
#   permission to read the phone's media added to the manifest.
# - QuietCheck: the quiet window over what Sioul gathered (QuietWindow): the
#   hint set before anything is held again, each released key held again for
#   a second (Android 11 and later) or left to its own time (9 and 10), the
#   hint off once each came back or at the window's end, a stranger that
#   would have rung held again for a second after it, never one held
#   meanwhile, an update alerting once or a dose; the window forgotten when
#   the listener is unbound; where a window opens, off Sioul's own
#   reminders; the plan of what comes back quiet; read from the sources, the
#   hint asked in one place, the alarm's receiver in the listener's process,
#   never exported, the safety net within Rust's LATE.
# - HeldCheck: what Sioul says in the phone's shade of what it holds (held
#   apps phase 1, part B; HeldNotices, AppNotes): the standing line as Rust
#   words it, posted again only when it changes, its one door (this phone's
#   card), its group and summary; read from the sources, its channel at the
#   minimum importance, never ongoing, Show now the listener's own broadcast,
#   a release then a review, the line written at each review and after a hold
#   or a return, gone when the listener is unbound; nothing of it logged. The
#   notice of people's messages that waited (B2): kept by app, told once, its
#   channel with a sound, posted anew, gone after ten minutes or at a tap,
#   told only for what would have rung and came back silent. After a restart
#   (B3): Android's count of the phone's starts read at a binding, what it
#   lost looked for a minute on, said once among Sioul's notices.
# - SilenceCheck: the channels Sioul makes silent itself (ChannelSilence),
#   against a stand-in phone and Rust's record: each one's importance written
#   down before it changes; one silent already or gone left; Rust or Android
#   refusing, nothing kept wrongly; given back only while still as Sioul left
#   it; the link gone, everything stops; read from the sources, the
#   association asks no profile nor permission, the feature not required,
#   the activity never exported, a Bluetooth filter, channels changed in one
#   place, the link let go only as Rust says.
# - NoticesCheck: Sioul's own notices (Notices): the two classes and their
#   groups, a code's notice (Copy, Open the message, its lock screen its
#   title alone) as Rust's code_note gives it, the lifetime rule (five
#   minutes from when the phone could show it, never past its relevance),
#   the groups' summaries (Android 16), the channels (the twin that passes
#   for something to do alone), the taps (kept apart, five minutes at most);
#   read from the sources, the old channels deleted, never the doses', a
#   group on every notification, the background service's card, a code
#   withdrawn, a tap taken at the window's start.
# - SiteScreenCheck: a site's screen (SiteScreen, SiteWeb): what its one
#   extra may carry, which addresses load (a link tapped to another site in
#   the browser, a sign-in's redirects and pop-ups kept, http, files and
#   other schemes refused), the host shown (the committed page's, in ASCII),
#   the domain as Rust's, the address kept, the user agent, a file's name,
#   what a site asked for, the features and words as Rust names them; read
#   from the sources, the manifest's screen (not exported, no filter, kept
#   through rotations, above the keyboard), the web view's diagnostics off
#   and its folder out of a transfer, no JavaScript interface, no file
#   access, no console nor address in the log, the camera, the microphone
#   and the location refused, a drawing process that ends handled; a login
#   from Bitwarden: the menu's two lines only with an account set, the
#   same-origin rule (scheme, host, port) before the fill runs, one
#   evaluateJavascript in all of Sioul's Java and no bridge from a page, no
#   log line that could carry the call, the window and the site reordered.
#   androidx.webkit is stood in for (androidx/: its WebViewFeature's names,
#   no web view), never part of Sioul's program.
# - UsbFilesCheck: Sioul's files read over USB, for a diagnosis (UsbFiles):
#   the shell's uid alone answered (in every user); an address resolved inside
#   one of the four roots (config, data, state, Sioul's own cache) as the
#   system resolves it, refused when it climbs out, decodes a "/" or a NUL or
#   follows a link out of its root; never, however named, an OpenPGP key's
#   secret part, the home card's codes, the doses other devices said, the
#   sharing's memory nor a health record (their names read from share.rs and
#   sioul-app's health.rs); a folder listed, the one asked first as ".", what
#   is never given left out; read from the manifest, the one exported
#   provider, off until turned on, DUMP required, in a process of its own, no
#   grants; read from the sources, the shell and the switch checked first,
#   "r" alone opened, nothing logged by Sioul.
# - DoorCheck: Java's readers of Sioul's own files against a sealed profile,
#   with a stand-in for Rust's door (Door.use): the texts' answer kept and
#   read back through the door alone, nothing in clear under the files
#   folder, a refusal read as none; read from the sources, no Java file of
#   Sioul's reached by its path, main.cpp's natives calling Rust's door.
# - KeptCheck: Java's own sealed files (Kept), with a stand-in for the
#   KeyStore's key: whole files and files of lines sealed, nothing in clear
#   but the call screening's table (B49), content bound to its name, Rust's
#   verbs and the names refused, the version before's files taken in once;
#   the calls' list and numbers called sealed; read from the sources, Calls,
#   HomeCard and TextSend reach no file by its path.
# - CardPressCheck: the cards' buttons that act in Sioul's own process (the
#   alarm's Stop and 10 min later, Let everything through, the time's
#   buttons, Copy) start CardPress, never a broadcast, which waited behind
#   those the process holds open (CardPress.kind, CardPress.Working); read
#   from the sources, no press's action sent to a receiver, the manifest's
#   service, and the calls' press said on the card before its step.
# - ListCardCheck: the list card on the home screen (HomeCardList): its rows
#   and their boxes, one flipped while Rust writes it, where a tap opens
#   Sioul, what its chooser finds;
# - TimeCardCheck: the time running's card (TimeNote.Card.of): running, its
#   task, a chronometer, Pause then Stop; paused, Go on then Stop, no
#   chronometer; gone on "", left on a note that does not read; each button a
#   CardPress press under a word Rust's timelog::Press reads; read from the
#   sources, the card ongoing, a press shown on its card before the exchange,
#   and Start shown at once (work.rs's focus_said).
# - WhereCheck: the person's own places recognised (WhereRead): a network's
#   name hidden or unknown said as none, a position read anew only when none
#   is recent, every five minutes at most, or at a press; read from the
#   sources, no name nor coordinate logged, the location asked from one
#   press and never in the background.
# - NeedCardCheck: the needs' card (NeedNote.Card.of, health in the plan H5):
#   each state's card and buttons as Rust words them, a word not known left
#   out, a press as Rust is handed it; from the sources, its buttons start
#   CardPress, a waking before the first unlock is kept, Rust's SAID is Java's;
# - MmsCheck, compiled and run apart: the multimedia messages Rust writes
#   (mms-samples.jsonl, which sioul-core's `mms` tests keep equal to what its
#   encoder writes now) read by Android's own parser, as Android's MMS service
#   reads the message an app hands it: AOSP's PduParser and the classes it
#   needs (aosp/, copied unchanged from platform/frameworks/base at commit
#   99b01a65cc4c104933788b3143285ab6bae65827, android16-release,
#   telephony/common/com/google/android/mms/; Apache-2.0, its NOTICE beside
#   them), with stand-ins for the four Android classes they name (stand-ins/:
#   android.jar's would throw). Never part of Sioul's program.
# Then javadoc as the website's strict build runs it (website/build.sh
# --strict --api): the comments' HTML and references, every warning an error.
#
# Needs a JDK 17 or newer, python3, and Android's android.jar (the SDK's
# platforms;android-36: ANDROID_JAR names it, else ANDROID_HOME,
# ANDROID_SDK_ROOT, then ~/Android/Sdk, as website/build.sh looks). The first
# run needs the network: org.json 20240303 is fetched from Maven Central into
# ~/.cache/sioul-jvm-checks/ and used only when its SHA-256 is the one below;
# it is never kept in the repository. Everything else is made in a temporary
# folder, removed at the end. Exits with 1 when a check fails, with 77 when
# the JDK or android.jar is missing (tools/final-pass.sh says "skipped").
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
src="$root/android/package/src"
checks=(HoursCheck DecideCheck TableCheck KeyCheck LogCheck ModeCheck HeardCheck CardCheck MainThreadCheck AgendaCheck MessagesCheck TextsCheck AttachmentsCheck ChannelsCheck StepsCheck DayNotesCheck RepliesCheck SecurityKeyCheck CcidCheck DoseAlarmsCheck EventNotesCheck RecentsCheck ShareCheck ChosenCheck MailOpenCheck EventOpenCheck QuietCheck HeldCheck SilenceCheck NoticesCheck SignInCheck SiteScreenCheck UsbFilesCheck AlarmCardCheck DoorCheck KeptCheck CardPressCheck TimeCardCheck NeedCardCheck ListCardCheck WhereCheck)
json_url=https://repo1.maven.org/maven2/org/json/json/20240303/json-20240303.jar
json_sha256=3cf6cd6892e32e2b4c1c39e0f52f5248a2f5b37646fdfbb79a66b46b618414ed

javadoc=yes
case "${1:-}" in
    "") ;;
    --no-javadoc) javadoc=no ;;
    *) echo "usage: android/jvm-checks/run.sh [--no-javadoc]" >&2; exit 2 ;;
esac

for tool in javac java python3; do
    if ! command -v "$tool" > /dev/null; then
        echo "jvm-checks: no $tool (a JDK 17 or newer, and python3)." >&2
        exit 77
    fi
done

android_jar=${ANDROID_JAR:-}
if [[ -z "$android_jar" ]]; then
    for sdk in "${ANDROID_HOME:-}" "${ANDROID_SDK_ROOT:-}" "$HOME/Android/Sdk"; do
        if [[ -n "$sdk" && -f "$sdk/platforms/android-36/android.jar" ]]; then
            android_jar="$sdk/platforms/android-36/android.jar"
            break
        fi
    done
fi
if [[ -z "$android_jar" || ! -f "$android_jar" ]]; then
    echo "jvm-checks: no android.jar (the Android SDK's platforms;android-36; ANDROID_JAR may name it)." >&2
    exit 77
fi

sha256() {
    python3 -c 'import hashlib, sys; print(hashlib.sha256(open(sys.argv[1], "rb").read()).hexdigest())' "$1"
}

# org.json's own jar: kept between runs, checked at each.
cache="${XDG_CACHE_HOME:-$HOME/.cache}/sioul-jvm-checks"
json_jar="$cache/json-20240303.jar"
if [[ -f "$json_jar" && "$(sha256 "$json_jar")" != "$json_sha256" ]]; then
    echo "jvm-checks: $json_jar is not the jar expected: fetched again." >&2
    rm -f "$json_jar"
fi
if [[ ! -f "$json_jar" ]]; then
    mkdir -p "$cache"
    echo "jvm-checks: fetching org.json 20240303 from Maven Central"
    python3 - "$json_url" "$json_jar.part" <<'PY'
import sys
import urllib.request

with urllib.request.urlopen(sys.argv[1], timeout=60) as answer, open(sys.argv[2], "wb") as out:
    out.write(answer.read())
PY
    if [[ "$(sha256 "$json_jar.part")" != "$json_sha256" ]]; then
        rm -f "$json_jar.part"
        echo "jvm-checks: the jar fetched from $json_url is not the one expected (SHA-256): nothing run." >&2
        exit 1
    fi
    mv "$json_jar.part" "$json_jar"
fi

work=$(mktemp -d "${TMPDIR:-/tmp}/sioul-jvm-checks.XXXXXX")
trap 'rm -rf "$work"' EXIT

# The stand-in R: every R.<kind>.<name> the Java names (not android.R's), numbered.
python3 - "$src/com/aurelienpierre/sioul" "$work/R.java" <<'PY'
import pathlib
import re
import sys

found = {}
for path in sorted(pathlib.Path(sys.argv[1]).glob("*.java")):
    for kind, name in re.findall(r"(?<![\w.])R\.([a-z]+)\.(\w+)", path.read_text(encoding="utf-8")):
        found.setdefault(kind, set()).add(name)
lines = ["package com.aurelienpierre.sioul;", "/** The resources' ids Sioul's Java names, for javac only (android/jvm-checks/run.sh). */", "public final class R {"]
number = 0
for kind in sorted(found):
    names = []
    for name in sorted(found[kind]):
        number += 1
        names.append(f"{name} = {number}")
    lines.append(f"  public static final class {kind} {{ public static final int {', '.join(names)}; }}")
lines.append("}")
pathlib.Path(sys.argv[2]).write_text("\n".join(lines) + "\n", encoding="utf-8")
PY

# The Android libraries Sioul's Java names beside android.jar, stood in for (androidx/): never part of the APK.
androidx_sources=()
while IFS= read -r -d '' file; do
    androidx_sources+=("$file")
done < <(find "$here/androidx" -name '*.java' -print0 | sort -z)
if ! javac --release 17 -Xlint:all,-options -encoding UTF-8 -cp "$android_jar" -d "$work/androidx" "${androidx_sources[@]}" > "$work/javac-androidx.log" 2>&1; then
    sed "s|^|  |" "$work/javac-androidx.log"
    echo "jvm-checks: javac failed on the stand-ins for androidx (above)." >&2
    exit 1
fi

echo "jvm-checks: compiling Sioul's Java and the checks against $(basename "$(dirname "$android_jar")")"
sources=("$work/R.java" "$src"/com/aurelienpierre/sioul/*.java)
for check in "${checks[@]}"; do
    sources+=("$here/$check.java")
done
if ! javac --release 17 -Xlint:all,-options -encoding UTF-8 -cp "$android_jar:$work/androidx" -d "$work/out" "${sources[@]}" > "$work/javac.log" 2>&1; then
    sed "s|^|  |" "$work/javac.log"
    echo "jvm-checks: javac failed (above)." >&2
    exit 1
fi
sed "s|^|  |" "$work/javac.log"

# AOSP's MMS parser apart from Sioul's Java and android.jar, with its stand-ins; MmsCheck against it.
echo "jvm-checks: compiling AOSP's MMS parser apart, with its stand-ins"
aosp_sources=()
while IFS= read -r -d '' file; do
    aosp_sources+=("$file")
done < <(find "$here/aosp" "$here/stand-ins" -name '*.java' -print0 | sort -z)
if ! javac --release 17 -nowarn -Xlint:none -encoding UTF-8 -d "$work/aosp" "${aosp_sources[@]}" > "$work/javac-aosp.log" 2>&1; then
    sed "s|^|  |" "$work/javac-aosp.log"
    echo "jvm-checks: javac failed on AOSP's parser (above)." >&2
    exit 1
fi
if ! javac --release 17 -Xlint:all,-options -encoding UTF-8 -cp "$json_jar:$work/aosp" -d "$work/mms" "$here/MmsCheck.java" > "$work/javac-mms.log" 2>&1; then
    sed "s|^|  |" "$work/javac-mms.log"
    echo "jvm-checks: javac failed on MmsCheck (above)." >&2
    exit 1
fi
sed "s|^|  |" "$work/javac-mms.log"

failed=()
for check in "${checks[@]}"; do
    if ! java -Dsioul.root="$root" -cp "$json_jar:$work/out:$work/androidx:$android_jar" "com.aurelienpierre.sioul.$check" > "$work/$check.log" 2>&1; then
        failed+=("$check")
    fi
    sed -e "s|^$check: ||" -e "s|^|  $check: |" "$work/$check.log"
done
if ! java -Dsioul.root="$root" -cp "$json_jar:$work/aosp:$work/mms" com.aurelienpierre.sioul.MmsCheck > "$work/MmsCheck.log" 2>&1; then
    failed+=(MmsCheck)
fi
sed -e "s|^MmsCheck: ||" -e "s|^|  MmsCheck: |" "$work/MmsCheck.log"

if [[ "$javadoc" == yes ]]; then
    if ! javadoc -private -encoding UTF-8 -docencoding UTF-8 -charset UTF-8 -notimestamp -quiet \
            -sourcepath "$src" -d "$work/javadoc" --class-path "$android_jar:$work/androidx" -Xdoclint:all,-missing -Werror \
            com.aurelienpierre.sioul > "$work/javadoc.log" 2>&1; then
        failed+=(javadoc)
    fi
    echo "  javadoc, strict: $([[ " ${failed[*]} " == *" javadoc "* ]] && echo "failed" || echo "no warning")"
    sed "s|^|  javadoc: |" "$work/javadoc.log"
fi

if [[ ${#failed[@]} -gt 0 ]]; then
    echo "jvm-checks: failed: ${failed[*]}"
    exit 1
fi
echo "jvm-checks: all $((${#checks[@]} + 1)) checks passed$([[ "$javadoc" == yes ]] && echo ", and javadoc")"
