// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import java.nio.file.Files;
import java.nio.file.Path;

/**
 * The person's own places recognised on a phone (WhereRead): a network's name
 * as Android gives it, hidden or unknown said as none; a position read anew
 * only when none is recent, every five minutes at most, or at the person's
 * press; and, read from the sources, no name nor coordinate in a log, no
 * location asked in the background nor anywhere but by the person's press.
 */
public final class WhereCheck
{
    static int failed = 0;
    static int checked = 0;

    static void expect(String what, Object got, Object wanted)
    {
        checked++;
        if (!String.valueOf(got).equals(String.valueOf(wanted))) {
            failed++;
            System.out.println("FAIL " + what + ": " + got + " (expected " + wanted + ")");
        }
    }

    public static void main(String[] args) throws Exception
    {
        expect("a name", WhereRead.plain("\"Demo Home\""), "Demo Home");
        expect("a quote within", WhereRead.plain("\"Demo \"A\"\""), "Demo \"A\"");
        for (String none : new String[] { null, "", "\"\"", "<unknown ssid>", "00ff12" })
            expect("no name: " + none, WhereRead.plain(none), "");

        long minute = 60_000;
        expect("one recent: none read", WhereRead.due(WhereRead.RECENT, false, 100 * minute), false);
        expect("none yet: one read", WhereRead.due(-1, false, 100 * minute), true);
        expect("a minute later, still none: not again", WhereRead.due(-1, false, 101 * minute), false);
        expect("pressed: read again", WhereRead.due(3, true, 102 * minute), true);
        expect("five minutes after it, an old one", WhereRead.due(600, false, 107 * minute), true);

        Path root = Path.of(System.getProperty("sioul.root"), "android", "package");
        String read = Files.readString(root.resolve("src/com/aurelienpierre/sioul/WhereRead.java"));
        for (String line : read.split("\n"))
            if (line.contains("Log."))
                expect("a log says the kind alone: " + line.trim(), line.contains("Plain.kind(e)") && !line.contains("name") && !line.contains("getL"), true);
        String manifest = Files.readString(root.resolve("AndroidManifest.xml"));
        expect("never in the background", manifest.contains("ACCESS_BACKGROUND_LOCATION"), false);
        int asks = 0;
        try (java.util.stream.Stream<Path> files = Files.list(root.resolve("src/com/aurelienpierre/sioul"))) {
            for (Path file : files.toList())
                if (Files.readString(file).contains("new Intent(context, WhereAsk.class)"))
                    asks++;
        }
        expect("asked from one place", asks, 1);
        expect("by its own verb", read.contains("case \"where-ask\":\n            context.startActivity(new Intent(context, WhereAsk.class)"), true);

        System.out.println("WhereCheck: " + checked + " checked, " + failed + " failed");
        if (failed > 0)
            System.exit(1);
    }
}
