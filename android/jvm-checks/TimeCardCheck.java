// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;

/**
 * The time running's card (TimeNote; docs/android.md, "The time running"),
 * on the JVM (android/jvm-checks/run.sh). On 14 December 2026 Start pressed
 * on a phone showed nothing: the card and the focus panel waited for the
 * plan made again from every store. Checked: what the card shows from Rust's
 * note (TimeNote.Card.of): running, its task, its line, a chronometer from
 * its start and Pause then Stop; paused, no chronometer, Go on then Stop;
 * gone when Rust says "" and left as it was when the note does not read;
 * each button a press CardPress takes, under the word Rust reads
 * (timelog::Press::of). Read from the sources: the card ongoing, its buttons
 * CardPress started (never a broadcast), a press shown on its card before
 * the exchange that follows it (timenote.rs), and Start shown at once in the
 * window and the card (work.rs's focus_said); the card put back once the
 * phone started or Sioul updated (the receiver's intent filter, "show").
 */
public final class TimeCardCheck
{
    static int failed = 0;
    static int checked = 0;

    static void expect(String what, boolean holds)
    {
        checked++;
        if (!holds) {
            failed++;
            System.out.println("FAIL " + what);
        }
    }

    /** The text with its comments taken out, so that only code is searched. */
    static String code(String text)
    {
        return text.replaceAll("(?s)/\\*.*?\\*/", "").replaceAll("(?m)//.*$", "");
    }

    static String read(Path path) throws IOException
    {
        return new String(Files.readAllBytes(path), StandardCharsets.UTF_8);
    }

    /** The body of the method whose signature starts with `head`, "" when not found. */
    static String body(String source, String head, String end)
    {
        int at = source.indexOf(head);
        if (at < 0)
            return "";
        int to = source.indexOf(end, at);
        return to < 0 ? "" : source.substring(at, to);
    }

    public static void main(String[] args) throws IOException
    {
        // Running, as timenote.rs's note_of writes it: a chronometer from the start, Pause then Stop.
        TimeNote.Card running = TimeNote.Card.of("{\"title\":\"Polish the shoes\",\"text\":\"Since 23:04, 2 min chosen\",\"paused\":false,\"since\":1797285869000,\"pause\":\"Pause\",\"stop\":\"Stop\",\"channel\":\"Focus timer\"}");
        expect("a running note reads", running != null);
        if (running != null) {
            expect("its task", "Polish the shoes".equals(running.title));
            expect("its line", "Since 23:04, 2 min chosen".equals(running.text));
            expect("running, a chronometer from its start", running.counts() && running.since == 1797285869000L);
            expect("running: Pause, then Stop", Arrays.equals(running.actions, new String[] { TimeNote.PAUSE, TimeNote.STOP }));
            expect("its buttons' words, Rust's", Arrays.equals(running.labels, new String[] { "Pause", "Stop" }));
            expect("its channel's name, Rust's", "Focus timer".equals(running.channel));
        }
        // Paused: no chronometer (even with a start left in the note), Go on then Stop.
        TimeNote.Card paused = TimeNote.Card.of("{\"title\":\"Polish the shoes\",\"text\":\"Paused, 10 min so far\",\"paused\":true,\"since\":1797285869000,\"pause\":\"Reprendre\",\"stop\":\"Arrêter\",\"channel\":\"Minuteur de concentration\"}");
        expect("a paused note reads", paused != null);
        if (paused != null) {
            expect("paused: no chronometer", !paused.counts() && paused.since == 0);
            expect("paused: Go on, then Stop", Arrays.equals(paused.actions, new String[] { TimeNote.RESUME, TimeNote.STOP }));
            expect("paused: the words in the person's language", Arrays.equals(paused.labels, new String[] { "Reprendre", "Arrêter" }));
        }
        // No session: the card goes; a note that does not read: the one shown stays.
        expect("\"\" takes the card away", TimeNote.Card.of("") == null);
        expect("no note, no card", TimeNote.Card.of(null) == null);
        expect("a note that does not read changes nothing", TimeNote.Card.of("{\"title\":") == null);
        // A note without a channel's name (an older Rust): a name all the same.
        TimeNote.Card older = TimeNote.Card.of("{\"title\":\"A\",\"paused\":false,\"since\":5,\"pause\":\"Pause\",\"stop\":\"Stop\"}");
        expect("a channel's name all the same", older != null && "Focus timer".equals(older.channel));

        // The tasks in the background on the same card (TODO 15p): « En fond » third, their lines in its text, shown whole.
        TimeNote.Card held = TimeNote.Card.of("{\"title\":\"Shine the shoes\",\"text\":\"Since 08:41, 15 min chosen\\nIn the background: Sioul, back in 11 min\",\"paused\":false,\"since\":1797321660000,\"pause\":\"Pause\",\"stop\":\"Stop\",\"channel\":\"Focus timer\",\"lines\":[\"In the background: Sioul, back in 11 min\"],\"hand\":true,\"background\":\"In the background\"}");
        expect("a note with a task in the background reads", held != null);
        if (held != null) {
            expect("in hand: Pause, Stop, then « En fond »", Arrays.equals(held.actions, new String[] { TimeNote.PAUSE, TimeNote.STOP, TimeNote.BACKGROUND }));
            expect("« En fond »'s word, Rust's", "In the background".equals(held.labels[2]));
            expect("its lines in the text, shown whole", held.lines() && held.text.endsWith("back in 11 min"));
        }
        TimeNote.Card alone = TimeNote.Card.of("{\"title\":\"In the background\",\"text\":\"In the background: Sioul, back in 11 min\",\"paused\":false,\"since\":0,\"pause\":\"\",\"stop\":\"\",\"channel\":\"Focus timer\",\"lines\":[\"In the background: Sioul, back in 11 min\"],\"hand\":false,\"background\":\"Go back to it\"}");
        expect("nothing in hand: a card all the same", alone != null);
        if (alone != null) {
            expect("nothing in hand: « Y retourner » alone, no chronometer", Arrays.equals(alone.actions, new String[] { TimeNote.BACK }) && "Go back to it".equals(alone.labels[0]) && !alone.counts());
        }
        TimeNote.Card called = TimeNote.Card.of("{\"title\":\"In the background\",\"text\":\"In the background: Sioul, back in 11 min\",\"paused\":false,\"since\":0,\"channel\":\"Focus timer\",\"hand\":false,\"background\":\"Go back to it\",\"more\":\"10 more minutes\"}");
        expect("a return time: « Encore 10 min » beside « Y retourner »", called != null && Arrays.equals(called.actions, new String[] { TimeNote.BACK, TimeNote.MORE }) && "10 more minutes".equals(called.labels[1]));
        expect("an older Rust's note: its two buttons", older != null && older.actions.length == 2);

        // « Arrêter et terminer » (TODO 16l): on a task, Pause, « Arrêter et terminer » and « En fond »
        // in every case (decided on 22 December 2026: three buttons at most, plain Stop stays in the
        // window), whether a task waits in the background or not.
        TimeNote.Card task = TimeNote.Card.of("{\"title\":\"Shine the shoes\",\"text\":\"Since 08:41, 15 min chosen\",\"paused\":false,\"since\":1797321660000,\"pause\":\"Pause\",\"stop\":\"Arrêter\",\"done\":\"Arrêter et terminer\",\"channel\":\"Focus timer\",\"hand\":true,\"background\":\"En fond\"}");
        expect("a note on a task reads", task != null);
        if (task != null) {
            expect("on a task: Pause, « Arrêter et terminer », « En fond », none waiting there", Arrays.equals(task.actions, new String[] { TimeNote.PAUSE, TimeNote.DONE, TimeNote.BACKGROUND }));
            expect("« Arrêter et terminer »'s word, Rust's", "Arrêter et terminer".equals(task.labels[1]));
            expect("plain Stop left to the window", !Arrays.asList(task.actions).contains(TimeNote.STOP));
        }
        TimeNote.Card both = TimeNote.Card.of("{\"title\":\"Shine the shoes\",\"text\":\"En pause, 3 min jusqu’ici\\nEn fond : Sioul\",\"paused\":true,\"since\":0,\"pause\":\"Reprendre\",\"stop\":\"Arrêter\",\"done\":\"Arrêter et terminer\",\"channel\":\"Focus timer\",\"lines\":[\"En fond : Sioul\"],\"hand\":true,\"background\":\"En fond\"}");
        expect("a note on a task with one in the background reads", both != null);
        if (both != null) {
            expect("three at most: Go on, « Arrêter et terminer », « En fond »", Arrays.equals(both.actions, new String[] { TimeNote.RESUME, TimeNote.DONE, TimeNote.BACKGROUND }));
            expect("their words, Rust's", Arrays.equals(both.labels, new String[] { "Reprendre", "Arrêter et terminer", "En fond" }));
        }
        expect("a note without `done` (an older Rust, a session on no task): no such button", held != null && !Arrays.asList(held.actions).contains(TimeNote.DONE));
        String timenote = code(read(Paths.get(System.getProperty("sioul.root"), "crates/sioul-app/src/timenote.rs")));
        for (String action : new String[] { TimeNote.BACKGROUND, TimeNote.BACK, TimeNote.MORE, TimeNote.DONE }) {
            String word = TimeReceiver.word(action);
            expect(action + ": a press of the time running", CardPress.TIME.equals(CardPress.kind(action)));
            expect(action + ": a word Rust reads (" + word + ")", !word.isEmpty() && timenote.contains("\"" + word + "\""));
        }

        // Each button: a press CardPress takes, under the word Rust's timelog::Press::of reads.
        String timelog = code(read(Paths.get(System.getProperty("sioul.root"), "crates/sioul-core/src/timelog.rs")));
        for (String action : new String[] { TimeNote.PAUSE, TimeNote.RESUME, TimeNote.STOP }) {
            String word = TimeReceiver.word(action);
            expect(action + ": a press of the time running", CardPress.TIME.equals(CardPress.kind(action)));
            expect(action + ": a word Rust reads (" + word + ")", !word.isEmpty() && timelog.contains("\"" + word + "\" => Some(Press::"));
        }

        // The phone started or Sioul updated: Android took the card away; the receiver hears both
        // and asks Rust to put it back ("show", which timelog::Press::of leaves alone).
        for (String system : new String[] { android.content.Intent.ACTION_BOOT_COMPLETED, android.content.Intent.ACTION_MY_PACKAGE_REPLACED }) {
            expect(system + ": the card put back", "show".equals(TimeReceiver.word(system)));
        }
        expect("\"show\" is no press", !timelog.contains("\"show\" => Some(Press::"));
        expect("any other broadcast: nothing", TimeReceiver.word("android.intent.action.TIME_SET").isEmpty() && TimeReceiver.word(null).isEmpty());

        // Read from the sources.
        Path root = Paths.get(System.getProperty("sioul.root"));
        String manifest = read(root.resolve("android/package/AndroidManifest.xml"));
        String timeReceiver = body(manifest, "android:name=\"com.aurelienpierre.sioul.TimeReceiver\"", "</receiver>");
        expect("the manifest: the receiver hears the phone started", timeReceiver.contains("android.intent.action.BOOT_COMPLETED"));
        expect("the manifest: the receiver hears Sioul updated", timeReceiver.contains("android.intent.action.MY_PACKAGE_REPLACED"));
        expect("the manifest: the receiver stays unexported", timeReceiver.contains("android:exported=\"false\""));
        String note = code(read(root.resolve("android/package/src/com/aurelienpierre/sioul/TimeNote.java")));
        String show = body(note, "static synchronized void show(", "\n    }\n");
        expect("the card is ongoing", show.contains(".setOngoing(true)"));
        expect("its buttons are the card's, in their order", show.contains("card.actions[i]") && show.contains("card.labels[i]"));
        expect("a chronometer only while it counts", show.contains("if (card.counts())") && show.contains("setUsesChronometer(true)") && show.contains("setUsesChronometer(false)"));
        String button = body(note, "private static Notification.Action button(", "\n    }\n");
        expect("a button starts CardPress", button.contains("PendingIntent.getService(") && button.contains("CardPress.class"));
        expect("never a broadcast from the card", !note.contains("getBroadcast("));
        String press = code(read(root.resolve("android/package/src/com/aurelienpierre/sioul/CardPress.java")));
        expect("CardPress hands a time press to Rust", press.contains("TimeReceiver.act(app, TimeReceiver.word(action))"));
        String receiver = code(read(root.resolve("android/package/src/com/aurelienpierre/sioul/TimeReceiver.java")));
        expect("the press reaches Rust", body(receiver, "static void act(", "\n    }\n").contains("TimeNote.nativeAction(SioulApp.hours(app), action)"));

        String rust = code(read(root.resolve("crates/sioul-app/src/timenote.rs")));
        String action = body(rust, "pub unsafe extern \"C\" fn sioul_time_action(", "\n}\n");
        expect("a press: acted, shown, then sent", action.contains("pressed_then_sent(|| act(&action, window), || post(&hours, window), exchange,") && action.contains("drop(crate::share::exchange_here_within(&hours, false, show.then_some(SHOW_BUSY_MOST)));"));
        String order = body(rust, "fn pressed_then_sent<", "\n}\n");
        int posted = order.indexOf("post();");
        int exchanged = order.indexOf("exchange();");
        expect("the card changes before the exchange", posted >= 0 && exchanged > posted);
        String work = code(read(root.resolve("crates/sioul-app/src/work.rs")));
        String start = body(work, "pub(crate) fn focus_start(", "\n}\n");
        expect("Start shows the time running at once", start.contains("focus_said(qt, shared)") && start.indexOf("focus_said(qt, shared)") < start.indexOf("show_work(qt, shared)"));
        String said = body(work, "pub(crate) fn focus_said(", "\n}\n");
        expect("the card follows at once, on a thread of its own", said.contains("spawn_named(\"time-note\"") && said.contains("crate::timenote::follow("));

        System.out.println("TimeCardCheck: " + checked + " checks, " + failed + " failed");
        if (failed > 0)
            System.exit(1);
    }
}
