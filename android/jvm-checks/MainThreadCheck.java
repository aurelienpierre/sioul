// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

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
 * and nothing else draws or reads the card on Android's main thread.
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

        System.out.println("MainThreadCheck: " + (checked - failed) + " of " + checked + " held");
        System.exit(failed > 0 ? 1 : 0);
    }
}
