// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Android's main thread in Sioul's own process, which delivers the screen's
 * touches to Qt, reads and writes no file for the home screen's cards (I/O
 * audit J2), on the JVM (android/jvm-checks/run.sh). Until 28 December 2026
 * each drawing of the cards (Rust's or the alarm's, the launcher's update, a
 * card resized) read the card Rust wrote there, which Kept opens with the
 * KeyStore under its file lock. Checked: the drawings' thread runs each work
 * handed to it in its order, on a thread of its own, the caller back at
 * once; read from the sources, every broadcast of the cards goes to it with
 * the broadcast held open (goAsync) and let go within Android's ten seconds,
 * and nothing else draws or reads the card on Android's main thread. And a
 * tap or a press that opens Sioul (J3: the home card's, a notice's, the
 * pause's tile and shortcut), which wrote its file before Sioul started:
 * Kept's « soon » (a tap handed over read at once, then written sealed,
 * never written once removed or handed over again), the notices' taps and
 * the pause's presses handed over as those kept are; read from the
 * sources, each opener starts Sioul first, then hands its tap over, and the
 * writing happens on a thread of its own, the takers taking what waits.
 */
public final class MainThreadCheck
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

    static int count(String text, String part)
    {
        int found = 0;
        for (int at = text.indexOf(part); at >= 0; at = text.indexOf(part, at + 1))
            found++;
        return found;
    }

    public static void main(String[] args) throws Exception
    {
        Path root = Paths.get(System.getProperty("sioul.root", "."));
        Path folder = root.resolve("android/package/src/com/aurelienpierre/sioul");

        // J2. The drawings' thread: in order, off the caller's thread, the caller back at once.
        final List<Integer> ran = new ArrayList<>();
        final List<String> threads = new ArrayList<>();
        final CountDownLatch all = new CountDownLatch(20);
        long before = System.nanoTime();
        for (int i = 0; i < 20; i++) {
            final int which = i;
            HomeCard.inOrder(() -> {
                try {
                    Thread.sleep(which == 0 ? 200 : (which * 7) % 5);
                } catch (InterruptedException e) {
                    return;
                }
                synchronized (ran) {
                    ran.add(which);
                    threads.add(Thread.currentThread().getName());
                }
                all.countDown();
            });
        }
        long tookMs = (System.nanoTime() - before) / 1_000_000;
        expect("the caller (Android's main thread) is back at once (" + tookMs + " ms)", tookMs < 100);
        expect("every drawing ran", all.await(10, TimeUnit.SECONDS));
        synchronized (ran) {
            boolean inOrder = ran.size() == 20;
            for (int i = 0; inOrder && i < 20; i++)
                inOrder = ran.get(i) == i;
            expect("the drawings ran in their order: " + ran, inOrder);
            boolean named = !threads.isEmpty();
            for (String name : threads)
                named &= "sioul-home-card".equals(name);
            expect("the drawings ran on their own thread: " + threads, named && !threads.contains(Thread.currentThread().getName()));
        }

        // J2, from the sources: every broadcast of the cards handed to that thread, held open, let go in time.
        String card = code(read(folder.resolve("HomeCard.java")));
        String receive = body(card, "public void onReceive(");
        int handed = receive.indexOf("inOrder(");
        expect("HomeCard.onReceive holds the broadcast open", receive.contains("goAsync()"));
        expect("HomeCard.onReceive hands it to the drawings' thread", handed > 0);
        expect("HomeCard.onReceive draws only there", handed > 0 && receive.indexOf("drawAll(") > handed && count(receive, "drawAll(") == 1);
        expect("the launcher's update, a card resized or removed: only there", handed > 0 && receive.indexOf("super.onReceive(") > handed && count(receive, "super.onReceive(") == 1);
        expect("the broadcast let go at the end or at the deadline", receive.contains("postDelayed(letGo, LET_GO_MS)") && receive.contains("removeCallbacks(letGo)") && receive.contains("finally"));
        expect("let go within Android's ten seconds", HomeCard.LET_GO_MS > 0 && HomeCard.LET_GO_MS < 10_000);
        expect("the drawings' thread is one, so that none overtakes a later one", card.contains("new ThreadPoolExecutor(0, 1,") && card.contains("\"sioul-home-card\""));
        int drawers = 0;
        int readers = 0;
        try (DirectoryStream<Path> files = Files.newDirectoryStream(folder, "*.java")) {
            for (Path file : files) {
                String name = file.getFileName().toString();
                if (name.equals("HomeCard.java"))
                    continue;
                String text = code(read(file));
                drawers += count(text, "HomeCard.drawAll(") + count(text, "HomeCard.draw(");
                if (!name.equals("HomeCardRows.java"))
                    readers += count(text, "HomeCard.read(");
            }
        }
        expect("no other class draws the cards (" + drawers + ")", drawers == 0);
        expect("the card is read elsewhere by the lists' factory alone, on its binder thread (" + readers + ")", readers == 0);
        String rows = code(read(folder.resolve("HomeCardRows.java")));
        expect("the lists' factory reads the card in onDataSetChanged", body(rows, "public void onDataSetChanged(").contains("HomeCard.read("));

        // J3. Kept's « soon »: a tap handed over is read at once, written later, sealed; never written once removed.
        File top = Files.createTempDirectory("sioul-main-thread-check").toFile();
        File kept = new File(top, Kept.FOLDER);
        kept.mkdirs();
        File tapFile = new File(kept, HomeCard.OPENED);
        try {
            Kept.use(new KeptCheck.Soft());
            String tap = "{\"open\":\"porch\",\"uid\":\"\",\"key\":\"\",\"at\":1766900000000}";
            byte[] given = Kept.handOver(HomeCard.OPENED, tap);
            expect("a tap handed over", given != null);
            expect("read at once, before it is written", tap.equals(Kept.text(tapFile)) && !tapFile.exists());
            expect("written, in place", Kept.written(tapFile, given) && tapFile.isFile());
            expect("written sealed: nothing of it in clear", !KeptCheck.disk(tapFile).contains("porch"));
            expect("read back from the disk", tap.equals(Kept.text(tapFile)));
            tapFile.delete();
            expect("no longer in memory once in place", Kept.text(tapFile) == null);

            byte[] gone = Kept.handOver(HomeCard.OPENED, tap);
            expect("taken and removed before it is written", tap.equals(Kept.text(tapFile)) && Kept.delete(tapFile));
            expect("a tap removed meanwhile is never written", Kept.written(tapFile, gone) && !tapFile.exists() && Kept.text(tapFile) == null);

            byte[] first = Kept.handOver(HomeCard.OPENED, "{\"open\":\"now\"}");
            byte[] second = Kept.handOver(HomeCard.OPENED, "{\"open\":\"agenda\"}");
            expect("the later tap read", "{\"open\":\"agenda\"}".equals(Kept.text(tapFile)));
            expect("an older hand-over never written over a later one", Kept.written(tapFile, first) && !tapFile.exists());
            expect("the later one written", Kept.written(tapFile, second) && "{\"open\":\"agenda\"}".equals(Kept.text(tapFile)));
            Kept.delete(tapFile);
            expect("a name with a folder in it is refused", Kept.handOver("calls/held.jsonl", "x") == null);
            File elsewhere = new File(new File(kept, "calls"), HomeCard.OPENED);
            Kept.handOver(HomeCard.OPENED, tap);
            expect("only the folder's top reads what waits", Kept.text(elsewhere) == null);
            Kept.delete(tapFile);
        } finally {
            Kept.use(null);
            KeptCheck.remove(top);
        }

        // J3. The notices' taps and the pause's presses handed over: kept in their order, the latest press.
        long now = 1_766_900_000_000L;
        JSONArray taps = EventAlarms.tapped(new JSONArray(), "notice", "mid:a@example.org", now);
        List<JSONObject> handedTaps = new ArrayList<>();
        handedTaps.add(new JSONObject().put("kind", "notice").put("key", "sioul:event/yoga#1").put("at", now + 1_000));
        handedTaps.add(new JSONObject().put("kind", "notice").put("key", "mid:a@example.org").put("at", now + 2_000));
        JSONArray merged = EventAlarms.withHanded(taps, handedTaps);
        expect("the taps handed over come after those kept, each thing once: " + merged, merged.length() == 2
               && "sioul:event/yoga#1".equals(merged.getJSONObject(0).getString("key")) && "mid:a@example.org".equals(merged.getJSONObject(1).getString("key"))
               && merged.getJSONObject(1).getLong("at") == now + 2_000);
        expect("the taps handed over open as those kept", EventAlarms.fresh(merged, now + 3_000).length() == 2);
        expect("nothing handed over: those kept", EventAlarms.withHanded(taps, new ArrayList<JSONObject>()).toString().equals(taps.toString()));
        expect("the latest press", PauseMode.latest(List.of(now, now + 5_000, now + 1_000)) == now + 5_000 && PauseMode.latest(new ArrayList<Long>()) == 0);

        // J3, from the sources: Sioul started first, then the tap or the press handed over, written on a thread.
        String[][] openers = {
            { "HomeCardOpener.java", "HomeCard.opened(" },
            { "ReminderOpener.java", "EventAlarms.opened(" },
            { "PauseOpener.java", "PauseMode.pressed(" },
        };
        for (String[] opener : openers) {
            String create = body(code(read(folder.resolve(opener[0]))), "protected void onCreate(");
            int started = create.indexOf("startActivity(");
            int handing = create.indexOf(opener[1]);
            expect(opener[0] + " starts Sioul before it keeps the tap", started > 0 && handing > started);
            expect(opener[0] + " writes nothing itself", !create.contains(".commit()") && !create.contains("Kept."));
        }
        String opened = body(card, "static void opened(");
        expect("HomeCard.opened hands the tap to Kept's « soon »", opened.contains("Kept.writeTextSoon(context, OPENED,") && !opened.contains("Kept.writeText(") && !opened.contains("Kept.folder("));
        String keptCode = code(read(folder.resolve("Kept.java")));
        String soon = body(keptCode, "static boolean writeTextSoon(");
        expect("Kept.writeTextSoon finds the folder and writes on a thread of its own", soon.contains("new Thread(() -> written(new File(folder(context), name), bytes), \"sioul-kept\").start()") && count(soon, "folder(") == 1);
        expect("Kept's reading takes what waits first, its removal drops it", body(keptCode, "static byte[] read(File file)").contains("waiting(file)") && body(keptCode, "static boolean delete(File file)").contains("dropWaiting(file)"));
        String alarms = code(read(folder.resolve("EventAlarms.java")));
        String tapped = body(alarms, "static void opened(");
        expect("EventAlarms.opened holds no lock of the class and writes nothing on its caller's thread", !tapped.isEmpty() && !alarms.contains("static synchronized void opened(") && !tapped.contains("commit()") && !tapped.contains("apply()") && !tapped.contains("kept(context)") && tapped.contains("new Thread(() -> keepTapped(app)"));
        expect("EventAlarms.takeOpened takes the taps handed over", body(alarms, "static synchronized String takeOpened(").contains("handedTaps()"));
        String pause = code(read(folder.resolve("PauseMode.java")));
        String press = body(pause, "static void pressed(");
        expect("PauseMode.pressed writes nothing on its caller's thread", !press.isEmpty() && !press.contains("commit()") && !press.contains("apply()") && !press.contains("kept(context)") && press.contains("new Thread(() -> keepPressed(app)"));
        expect("PauseMode.takePressed takes the press handed over", body(pause, "private static synchronized boolean takePressed(").contains("handedPress()"));

        System.out.println("MainThreadCheck: " + (checked - failed) + " of " + checked + " held");
        System.exit(failed > 0 ? 1 : 0);
    }
}
