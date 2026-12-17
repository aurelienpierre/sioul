// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The cards' buttons reach Sioul at once (CardPress; docs/android.md, "The
 * cards' buttons"), on the JVM (android/jvm-checks/run.sh). On 15 December
 * 2026 the alarm's Stop, pressed five times from 09:00:30, came at 09:00:51:
 * it was a broadcast to Sioul's own process, which Android hands its
 * broadcasts one at a time, and the ring's own was held open there while
 * Rust answered. Checked: what a press asks, by its action (CardPress.kind);
 * the service ends after its last press only (CardPress.Working); read from
 * the sources, every button that acts in Sioul's own process starts
 * CardPress, no intent sends one of their actions to a receiver any more,
 * the manifest's service (not exported, in Sioul's own process, read before
 * the first unlock), and a press of the calls' buttons shown on the card at
 * once, without waiting for a step. A dose reminder's Taken is left as it
 * is, to the doses' own redesign.
 */
public final class CardPressCheck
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
    static String body(String source, String head)
    {
        int at = source.indexOf(head);
        if (at < 0)
            return "";
        int end = source.indexOf("\n    }\n", at);
        return end < 0 ? "" : source.substring(at, end);
    }

    public static void main(String[] args) throws IOException
    {
        // What a press asks, by its action.
        expect("the alarm's Stop", CardPress.WAKE.equals(CardPress.kind(WakeAlarms.STOP)));
        expect("the alarm's 10 min later", CardPress.WAKE.equals(CardPress.kind(WakeAlarms.LATER)));
        expect("Let everything through", CardPress.THROUGH.equals(CardPress.kind(DndReceiver.THROUGH)));
        expect("the time's Pause", CardPress.TIME.equals(CardPress.kind(TimeNote.PAUSE)));
        expect("the time's Go on", CardPress.TIME.equals(CardPress.kind(TimeNote.RESUME)));
        expect("the time's Stop", CardPress.TIME.equals(CardPress.kind(TimeNote.STOP)));
        expect("a code's Copy", CardPress.COPY.equals(CardPress.kind(NoticeReceiver.COPY)));
        expect("an alarm's ring is no press", CardPress.kind(WakeAlarms.RING).isEmpty());
        expect("do-not-disturb applied is no press", CardPress.kind(DndReceiver.APPLY).isEmpty());
        expect("a notice swiped away is no press", CardPress.kind(NoticeReceiver.DELETED).isEmpty());
        expect("no action", CardPress.kind(null).isEmpty());

        // The service ends after its last press only, by the latest start.
        CardPress.Working working = new CardPress.Working();
        working.begin(1);
        working.begin(2);
        expect("a press still at work keeps the service", working.end() == -1);
        expect("the last press done ends it by the latest start", working.end() == 2);
        working.begin(3);
        working.begin(4);
        expect("presses that finish out of order keep it", working.end() == -1);
        expect("then end it by the latest start, 4", working.end() == 4);
        expect("one done too many changes nothing", working.end() == 4);

        Path root = Paths.get(System.getProperty("sioul.root"));
        Path sources = root.resolve(Paths.get("android", "package", "src", "com", "aurelienpierre", "sioul"));

        // Every button that acts in Sioul's own process starts CardPress.
        String ringer = code(read(sources.resolve("WakeRinger.java")));
        String ringerButton = body(ringer, "private static PendingIntent button(");
        expect("the alarm's buttons start CardPress", ringerButton.contains("PendingIntent.getService(") && ringerButton.contains("new Intent(context, CardPress.class)"));
        String steps = code(read(sources.resolve("StepService.java")));
        String through = body(steps, "private static Notification.Action throughAction(");
        expect("Let everything through starts CardPress", through.contains("PendingIntent.getService(") && through.contains("new Intent(context, CardPress.class)"));
        String time = code(read(sources.resolve("TimeNote.java")));
        String timeButton = body(time, "private static Notification.Action button(");
        expect("the time's buttons start CardPress", timeButton.contains("PendingIntent.getService(") && timeButton.contains("new Intent(context, CardPress.class)"));
        String notice = code(read(sources.resolve("NoticeReceiver.java")));
        String copying = body(notice, "static PendingIntent copying(");
        expect("Copy starts CardPress", copying.contains("PendingIntent.getService(") && copying.contains("new Intent(context, CardPress.class)"));

        // No intent sends a press's action to a receiver any more, in any of Sioul's Java.
        Set<String> presses = new HashSet<>(Arrays.asList("WakeAlarms.STOP", "WakeAlarms.LATER", "DndReceiver.THROUGH", "TimeNote.PAUSE", "TimeNote.RESUME",
                                                          "TimeNote.STOP", "NoticeReceiver.COPY", "COPY", "THROUGH", "PAUSE", "RESUME"));
        Pattern intent = Pattern.compile("new Intent\\(\\w+, ([\\w.]+)\\.class\\)\\.setAction\\(([\\w.]+)\\)");
        int intents = 0;
        int toPress = 0;
        try (DirectoryStream<Path> files = Files.newDirectoryStream(sources, "*.java")) {
            for (Path file : files) {
                String source = code(read(file));
                Matcher found = intent.matcher(source);
                while (found.find()) {
                    intents++;
                    String target = found.group(1);
                    String action = found.group(2);
                    if (target.equals("CardPress")) {
                        toPress++;
                        continue;
                    }
                    boolean press = presses.contains(action) || (target.equals("WakeReceiver") && (action.endsWith("STOP") || action.endsWith("LATER")))
                                    || (target.equals("TimeReceiver"));
                    expect(file.getFileName() + ": a press's action (" + action + ") sent to " + target + ", not to CardPress", !press);
                }
                // CardPress is started, never sent a broadcast nor bound.
                expect(file.getFileName() + ": CardPress only started", !source.matches("(?s).*getBroadcast\\([^;]*CardPress\\.class.*"));
            }
        }
        expect("Sioul's intents read (" + intents + ")", intents > 20);
        expect("the four buttons' intents to CardPress (" + toPress + ")", toPress == 4);

        // The manifest's service: in Sioul's own process, where the ringer and do-not-disturb are; not exported; read before the first unlock.
        String manifest = read(root.resolve(Paths.get("android", "package", "AndroidManifest.xml")));
        int at = manifest.indexOf("android:name=\"com.aurelienpierre.sioul.CardPress\"");
        String entry = at < 0 ? "" : manifest.substring(manifest.lastIndexOf("<service", at), manifest.indexOf("/>", at));
        expect("the manifest declares CardPress as a service", entry.startsWith("<service"));
        expect("CardPress is not exported", entry.contains("android:exported=\"false\""));
        expect("CardPress runs in Sioul's own process", !entry.contains("android:process"));
        expect("CardPress answers before the first unlock, as the ringer does", entry.contains("android:directBootAware=\"true\""));
        String press = code(read(sources.resolve("CardPress.java")));
        expect("CardPress is never started again by Android", press.contains("return START_NOT_STICKY;"));
        expect("CardPress ends by the latest start's id", press.matches("(?s).*int last = working\\.end\\(\\);\\s*if \\(last >= 0\\)\\s*stopSelf\\(last\\);.*"));

        // A press of the calls' buttons shown at once: the card's words asked of Rust before the step.
        String pressed = body(steps, "static void callsPressed(");
        int said = pressed.indexOf("service.sayNow();");
        int stepped = pressed.indexOf("service.step(\"calls\", 0);");
        expect("the calls' press is said on the card before its step", said > 0 && stepped > said);
        String sayNow = body(steps, "private void sayNow()");
        expect("the card's words come from Rust without a step", sayNow.contains("nativeNote(SioulApp.hours(app))") && sayNow.contains("words(json)"));
        expect("they are asked on a thread of their own", sayNow.contains("new Thread("));
        String bridge = read(root.resolve(Paths.get("android", "main.cpp")));
        expect("main.cpp binds nativeNote to Rust's note", bridge.contains("Java_com_aurelienpierre_sioul_StepService_nativeNote") && bridge.contains("sioul_steps_note(handle(hours))"));

        System.out.println("CardPressCheck: " + (checked - failed) + " of " + checked + " held");
        if (failed > 0)
            System.exit(1);
    }
}
