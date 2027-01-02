// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;

/**
 * Recents' picture of Sioul while a health card is open (the unified agenda's
 * part 8), read from the sources (the repository's root comes as the property
 * sioul.root): android.jar's Activity is a stub that cannot be made here.
 * The bridge (android/main.cpp) turns Recents' picture off and on with
 * Activity.setRecentsScreenshotEnabled, on Android 13 and later only (its API
 * level read first), on Android's main thread, and never with FLAG_SECURE,
 * which would stop the person's own screenshots; FLAG_SECURE stays the
 * security key's and the recovery code's (SecurityKeyLink.java, Secrets.java),
 * each leaving it on while the other needs it. The doses' alarms
 * (DoseAlarms.java) do nothing of it. The window says when (main.qml's
 * RecentsGuard, and for the open card CardHost.qml's healthShown): the Health page,
 * a dose's question, a dose's card, a prescription's date, an errand's task card,
 * and anything of a client's file (ClientsPage.qml's fileShown).
 */
public final class RecentsCheck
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

    static String read(Path path) throws IOException
    {
        return new String(Files.readAllBytes(path), StandardCharsets.UTF_8);
    }

    /** The body of the function that starts at `head`, braces counted. */
    static String body(String text, String head)
    {
        int at = text.indexOf(head);
        if (at < 0)
            return "";
        int open = text.indexOf('{', at);
        int depth = 0;
        for (int i = open; i < text.length(); i++) {
            if (text.charAt(i) == '{')
                depth++;
            else if (text.charAt(i) == '}' && --depth == 0)
                return text.substring(open, i + 1);
        }
        return "";
    }

    public static void main(String[] args) throws IOException
    {
        Path root = Paths.get(System.getProperty("sioul.root"));
        String bridge = body(read(root.resolve("android/main.cpp")), "extern \"C\" void sioul_android_recents_picture(bool shown)");
        expect("the bridge is there", !bridge.isEmpty());
        int guard = bridge.indexOf("android_get_device_api_level() < 33");
        int call = bridge.indexOf("setRecentsScreenshotEnabled");
        expect("Android 13 and later only: the API level read before anything", guard >= 0 && call > guard && bridge.indexOf("return;") > guard && bridge.indexOf("return;") < call);
        expect("on Android's main thread", bridge.indexOf("runOnAndroidMainThread") > guard && bridge.indexOf("runOnAndroidMainThread") < call);
        expect("on an activity alone", bridge.contains("IsInstanceOf(activity.object(), kind)"));
        expect("never FLAG_SECURE nor a window's flags", !bridge.contains("FLAG_SECURE") && !bridge.contains("addFlags") && !bridge.contains("setFlags"));

        // FLAG_SECURE: the security key's and the recovery code's, in all of Sioul's Java; neither
        // takes it away from the other.
        expect("a key let go leaves a code's screen kept", read(root.resolve("android/package/src/com/aurelienpierre/sioul/SecurityKeyLink.java")).contains("if (!Secrets.showing())\n            activity.getWindow().clearFlags("));
        expect("a code gone leaves a key's screen kept", read(root.resolve("android/package/src/com/aurelienpierre/sioul/Secrets.java")).contains("else if (!SecurityKeyLink.wanted())\n                activity.getWindow().clearFlags("));
        try (DirectoryStream<Path> sources = Files.newDirectoryStream(root.resolve("android/package/src/com/aurelienpierre/sioul"), "*.java")) {
            for (Path source : sources) {
                String text = read(source);
                String name = source.getFileName().toString();
                if (!name.equals("SecurityKeyLink.java") && !name.equals("Secrets.java"))
                    expect(name + ": no FLAG_SECURE", !text.contains("FLAG_SECURE"));
                if (name.equals("SiteScreen.java")) {
                    // A site's page, never pictured: its own screen, from Android 13, once (section 10 of the review of 19 November 2026).
                    expect("SiteScreen: Recents' picture off from Android 13, never on", text.contains("if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU)\n            setRecentsScreenshotEnabled(false);") && !text.contains("setRecentsScreenshotEnabled(true)"));
                    continue;
                }
                expect(name + ": Recents' picture is the bridge's alone", !text.contains("setRecentsScreenshotEnabled"));
            }
        }
        String alarms = read(root.resolve("android/package/src/com/aurelienpierre/sioul/DoseAlarms.java"));
        expect("the doses' alarms do nothing of it", !alarms.contains("Recents"));

        // The window says when: the Health page, a dose's question, a prescription's date in the card host.
        String window = read(root.resolve("crates/sioul-app/qml/main.qml"));
        String guarded = body(window, "    RecentsGuard {");
        expect("main.qml's guard", guarded.contains("window.page === 10") && guarded.contains("doseTaken.item.opened") && guarded.contains("|| cardHost.healthShown"));
        // Of a client's file: their page, a record's or a note's form, a search's results, Count's answer and records.
        expect("a client's file", guarded.contains("|| (window.clientsPage !== null && window.clientsPage.fileShown)"));
        String clients = read(root.resolve("crates/sioul-app/qml/ClientsPage.qml"));
        int fileAt = clients.indexOf("readonly property bool fileShown:");
        String fileShown = fileAt < 0 ? "" : clients.substring(fileAt, clients.indexOf('\n', fileAt));
        expect("its forms", fileShown.contains("rowDialog.visible || noteDialog.visible"));
        expect("its page, a search, Count", fileShown.contains("page.openId !== \"\"") && fileShown.contains("page.searching && page.found !== null") && fileShown.contains("countView.answer !== null"));
        // Which open card names health is the card host's word (CardHost.qml's healthShown).
        String host = read(root.resolve("crates/sioul-app/qml/CardHost.qml"));
        int from = host.indexOf("readonly property bool healthShown:");
        int to = from < 0 ? -1 : host.indexOf("\n    // ", from);
        String shown = to < 0 ? "" : host.substring(from, to);
        expect("a dose's card", shown.contains("host.ref.card === \"dose\""));
        expect("a prescription's date", shown.contains("host.ref.card === \"dated\" && [\"prescription-ends\", \"runs-out\"].indexOf(host.ref.datedKind) >= 0"));
        expect("an errand's task card", shown.contains("host.ref.card === \"task\"") && shown.contains("host.sioul.isErrand(host.ref.owner"));
        String said = read(root.resolve("crates/sioul-app/qml/RecentsGuard.qml"));
        expect("the guard says it", said.contains("guard.shown = !guard.health") && said.contains("guard.sioul.recentsPicture(guard.shown)"));

        System.out.println(checked + " checked, " + failed + " failed");
        if (failed > 0)
            System.exit(1);
    }
}
