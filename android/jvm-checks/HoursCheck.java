// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The hours' handle of each process, on the JVM (android/jvm-checks/run.sh,
 * read from the sources: the repository's root comes as the property
 * sioul.root). What the hours keep between two calls into Rust lives in one
 * handle per process (crates/sioul-app/src/hours.rs), held by the
 * application object (SioulApp), never by a static on either side: every
 * call into Rust that reads the hours takes it first ({@code long hours}),
 * every Java call hands {@code SioulApp.hours(...)}, every wrapper of
 * android/main.cpp passes it on, and the manifest names SioulApp.
 */
public final class HoursCheck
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

    /** Java's class, its native method, and Rust's entry it reaches through main.cpp. */
    static final String[][] ENTRIES = {
        { "DoseAlarms", "nativeDecide", "sioul_alarm_decide" },
        { "DoseAlarms", "nativeTaken", "sioul_alarm_taken" },
        { "DoseAlarms", "nativeZone", "sioul_dose_zone" },
        { "TimeNote", "nativeAction", "sioul_time_action" },
        { "NeedNote", "nativeAction", "sioul_need_action" },
        { "HomeCardList", "nativeAsk", "sioul_list_card" },
        { "WakeAlarms", "nativeNext", "sioul_wake_next" },
        { "EventAlarms", "nativeDecide", "sioul_event_decide" },
        { "EventAlarms", "nativeComing", "sioul_event_coming" },
        { "StepService", "nativeStep", "sioul_steps_step" },
        { "StepService", "nativeNote", "sioul_steps_note" },
        { "DndReceiver", "nativeApply", "sioul_dnd_apply" },
        { "DndReceiver", "nativeHeard", "sioul_dnd_heard" },
        { "DndReceiver", "nativeToggle", "sioul_dnd_toggle" },
        { "DndReceiver", "nativeThrough", "sioul_dnd_through" },
        { "AppNotes", "nativeDecide", "sioul_appnotes_decide" },
        { "AppNotes", "nativeReview", "sioul_appnotes_review" },
    };

    static String read(Path path) throws IOException
    {
        return new String(Files.readAllBytes(path), StandardCharsets.UTF_8);
    }

    public static void main(String[] args) throws IOException
    {
        Path root = Paths.get(System.getProperty("sioul.root"));
        Path sources = root.resolve("android/package/src/com/aurelienpierre/sioul");
        String main = read(root.resolve("android/main.cpp"));
        StringBuilder all = new StringBuilder();
        try (DirectoryStream<Path> files = Files.newDirectoryStream(sources, "*.java")) {
            for (Path file : files)
                all.append(read(file)).append('\n');
        }
        String java = all.toString();
        for (String[] entry : ENTRIES) {
            String owner = read(sources.resolve(entry[0] + ".java"));
            String name = entry[0] + "." + entry[1];
            expect(name + " takes the hours' handle first", Pattern.compile("static native \\w+ " + entry[1] + "\\(long hours[,)]").matcher(owner).find());
            // Every call of it (bare in its class, ClassName.method elsewhere) hands SioulApp's.
            Pattern call = Pattern.compile("(?<![\\w])" + entry[1] + "\\(([^)]*)");
            Matcher calls = call.matcher(java);
            int found = 0;
            while (calls.find()) {
                String before = java.substring(Math.max(0, calls.start() - 40), calls.start());
                if (before.contains("native "))
                    continue;
                found++;
                expect(entry[1] + " is handed SioulApp's handle: " + calls.group(), calls.group(1).startsWith("SioulApp.hours("));
            }
            expect(name + " is called", found > 0);
            String jni = "Java_com_aurelienpierre_sioul_" + entry[0] + "_" + entry[1] + "(JNIEnv *env, jclass, jlong hours";
            expect("main.cpp's " + name + " takes the handle", main.contains(jni));
            expect("main.cpp's " + name + " hands it to " + entry[2], main.contains(entry[2] + "(handle(hours)"));
            expect("main.cpp declares " + entry[2] + " with the handle", main.contains(entry[2] + "(const void *hours"));
        }
        String app = read(sources.resolve("SioulApp.java"));
        expect("SioulApp holds no static field", !Pattern.compile("\\bstatic\\s+(?!native\\b|long hours\\(Context)[\\w<>\\[\\], ]+\\s+\\w+\\s*[;=]").matcher(app).find());
        expect("SioulApp keeps the handle in its instance", app.contains("private long hours;"));
        expect("SioulApp makes it through Rust", app.contains("nativeHoursNew()"));
        expect("main.cpp makes it with sioul_hours_new", main.contains("sioul_hours_new()"));
        String manifest = read(root.resolve("android/package/AndroidManifest.xml"));
        expect("the manifest names SioulApp", manifest.contains("android:name=\"com.aurelienpierre.sioul.SioulApp\""));
        System.out.println("HoursCheck: " + (checked - failed) + " of " + checked + " held");
        if (failed > 0)
            System.exit(1);
    }
}
