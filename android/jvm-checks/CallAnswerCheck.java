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
 * A call's answer off Android's main thread (CallAnswer; I/O audit J1), on
 * the JVM (android/jvm-checks/run.sh). Until 28 December 2026 CallScreen
 * decided on Android's main thread, which delivers the screen's touches:
 * the table and the numbers remembered read under their lock, the call
 * remembered sealed with the KeyStore, the phone's contacts asked. Checked,
 * with a stand-in call: the decision made on a thread of its own while the
 * caller returns at once; the answer given once, the decision's; a decision
 * that fails rings; one that does not come within the wait rings at the
 * deadline and is listed afterwards as rung undecided, never answered twice;
 * an answer that did not reach Android not listed. Read from the sources:
 * CallScreen decides only through CallAnswer, lists only after the answer,
 * and the wait stays within Android's five seconds.
 */
public final class CallAnswerCheck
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

    static int count(String text, String part)
    {
        int found = 0;
        for (int at = text.indexOf(part); at >= 0; at = text.indexOf(part, at + 1))
            found++;
        return found;
    }

    /** A call as the stand-in phone sees it: what was decided where, answered, listed and said. */
    static final class Stand implements CallAnswer.Screened
    {
        final Calls.Decision decision;
        final long takesMs;
        final boolean throwing;
        final boolean reaches;
        volatile Thread decidedOn;
        final List<Calls.Decision> answers = new ArrayList<>();
        final List<String> order = new ArrayList<>();
        final List<Calls.Decision> listedOnes = new ArrayList<>();
        final List<String> lines = new ArrayList<>();
        final CountDownLatch done = new CountDownLatch(1);
        final CountDownLatch answered = new CountDownLatch(1);

        Stand(Calls.Decision decision, long takesMs, boolean throwing, boolean reaches)
        {
            this.decision = decision;
            this.takesMs = takesMs;
            this.throwing = throwing;
            this.reaches = reaches;
        }

        @Override
        public Calls.Decision decide() throws Exception
        {
            decidedOn = Thread.currentThread();
            if (takesMs > 0)
                Thread.sleep(takesMs);
            if (throwing)
                throw new IllegalStateException("the table's lock");
            if (!reaches)
                done.countDown();
            return decision;
        }

        @Override
        public synchronized boolean respond(Calls.Decision answer)
        {
            answers.add(answer);
            order.add("answer");
            answered.countDown();
            return reaches;
        }

        @Override
        public synchronized void listed(Calls.Decision answered)
        {
            listedOnes.add(answered);
            order.add("listed");
            done.countDown();
        }

        @Override
        public synchronized void said(String line, Throwable failure)
        {
            lines.add(line + (failure == null ? "" : " [" + failure.getMessage() + "]"));
        }
    }

    /** The deadline on a thread of its own, as Android's main looper runs a post. */
    static final CallAnswer.Deadline THREADED = (ms, run) -> new Thread(() -> {
        try {
            Thread.sleep(ms);
        } catch (InterruptedException e) {
            return;
        }
        run.run();
    }, "deadline").start();

    static Calls.Decision refused()
    {
        Calls.Decision decision = Calls.Decision.ring("");
        decision.refuse = true;
        decision.why = "matrix";
        decision.at = 1_766_900_000_000L;
        decision.key = "+33199001234";
        decision.who = "stranger";
        decision.column = "sleep";
        return decision;
    }

    public static void main(String[] args) throws Exception
    {
        // A decision in time: made on the call's own thread, the caller back at once, answered once, then listed.
        Stand inTime = new Stand(refused(), 150, false, true);
        long before = System.nanoTime();
        CallAnswer.start(inTime, THREADED, 600);
        long tookMs = (System.nanoTime() - before) / 1_000_000;
        boolean noneYet;
        synchronized (inTime) {
            noneYet = inTime.answers.isEmpty();
        }
        expect("the caller (Android's main thread) is back before the decision (" + tookMs + " ms)", tookMs < 100 && noneYet);
        expect("listed", inTime.done.await(5, TimeUnit.SECONDS));
        Thread.sleep(800);
        expect("decided on a thread of its own", inTime.decidedOn != null && inTime.decidedOn != Thread.currentThread());
        expect("the call's thread is named", inTime.decidedOn != null && "sioul-call".equals(inTime.decidedOn.getName()));
        synchronized (inTime) {
            expect("answered once, after the deadline passed too (" + inTime.answers.size() + ")", inTime.answers.size() == 1);
            expect("the decision's answer", inTime.answers.size() == 1 && inTime.answers.get(0).refuse && "matrix".equals(inTime.answers.get(0).why));
            expect("answered, then listed", List.of("answer", "listed").equals(inTime.order));
            expect("listed as answered", inTime.listedOnes.size() == 1 && inTime.listedOnes.get(0).refuse && "+33199001234".equals(inTime.listedOnes.get(0).key));
            expect("nothing said of a deadline", inTime.lines.isEmpty());
        }

        // A decision that fails: the call rings, as Android would without Sioul; what failed is said.
        Stand failing = new Stand(refused(), 0, true, true);
        CallAnswer.start(failing, THREADED, 600);
        expect("a failure listed", failing.done.await(5, TimeUnit.SECONDS));
        synchronized (failing) {
            expect("a failure rings", failing.answers.size() == 1 && !failing.answers.get(0).refuse && "error".equals(failing.answers.get(0).why));
            expect("a failure said with its cause", failing.lines.size() == 1 && failing.lines.get(0).contains("the table's lock"));
        }

        // A decision past the wait: the call rings at the deadline, never answered twice; listed once decided, rung undecided.
        Stand slow = new Stand(refused(), 500, false, true);
        before = System.nanoTime();
        CallAnswer.start(slow, THREADED, 100);
        tookMs = (System.nanoTime() - before) / 1_000_000;
        expect("the caller is back at once with a slow decision (" + tookMs + " ms)", tookMs < 100);
        expect("answered at the deadline", slow.answered.await(400, TimeUnit.MILLISECONDS));
        synchronized (slow) {
            expect("the deadline's answer rings", slow.answers.size() == 1 && !slow.answers.get(0).refuse && "error".equals(slow.answers.get(0).why));
            expect("not listed before the decision", slow.listedOnes.isEmpty());
        }
        expect("listed once decided", slow.done.await(5, TimeUnit.SECONDS));
        synchronized (slow) {
            expect("never answered twice", slow.answers.size() == 1);
            expect("listed as it went: rang, undecided", slow.listedOnes.size() == 1 && !slow.listedOnes.get(0).refuse && "error".equals(slow.listedOnes.get(0).why));
            expect("listed with its number and time", slow.listedOnes.size() == 1 && "+33199001234".equals(slow.listedOnes.get(0).key) && slow.listedOnes.get(0).at == 1_766_900_000_000L);
            expect("the deadline and the late decision said", slow.lines.size() == 2);
        }

        // An answer that did not reach Android: not listed, as before.
        Stand lost = new Stand(refused(), 0, false, false);
        CallAnswer.start(lost, THREADED, 600);
        expect("decided", lost.done.await(5, TimeUnit.SECONDS));
        expect("answered", lost.answered.await(5, TimeUnit.SECONDS));
        Thread.sleep(100);
        synchronized (lost) {
            expect("an answer that did not reach Android is not listed", lost.listedOnes.isEmpty() && lost.answers.size() == 1);
        }

        // An outgoing call overtaken by the deadline stays outgoing: never listed as a call that rang.
        Calls.Decision outgoing = Calls.Decision.ring("outgoing");
        CallAnswer.rungUndecided(outgoing);
        expect("an outgoing call stays outgoing", "outgoing".equals(outgoing.why) && !outgoing.refuse);

        // Within Android's five seconds, the service's start included.
        expect("the wait leaves room within Android's five seconds", CallAnswer.WAIT_MS > 0 && CallAnswer.WAIT_MS <= 4000);

        // From the sources: CallScreen decides only through CallAnswer, lists only after the answer.
        Path root = Paths.get(System.getProperty("sioul.root", "."));
        Path folder = root.resolve("android/package/src/com/aurelienpierre/sioul");
        String screen = code(read(folder.resolve("CallScreen.java")));
        expect("CallScreen starts CallAnswer", screen.contains("CallAnswer.start("));
        expect("CallScreen decides once, in the answer's decide", count(screen, "Calls.decide(") == 1 && screen.indexOf("Calls.decide(") > screen.indexOf("public Calls.Decision decide()"));
        expect("CallScreen lists once, in listed", count(screen, "Calls.held(") == 1 && screen.indexOf("Calls.held(") > screen.indexOf("public void listed("));
        expect("CallScreen answers once, in respond", count(screen, "respondToCall(") == 1 && screen.indexOf("respondToCall(") > screen.indexOf("public boolean respond("));
        expect("CallScreen's deadline is a post on the main looper, nothing waited for", screen.contains("main.postDelayed(run, ms)") && !screen.contains(".get(") && !screen.contains(".join(") && !screen.contains(".await("));
        String answer = code(read(folder.resolve("CallAnswer.java")));
        expect("CallAnswer decides on a thread of its own", answer.contains("new Thread(answer::decideAndAnswer, \"sioul-call\").start()"));
        int callers = 0;
        try (DirectoryStream<Path> files = Files.newDirectoryStream(folder, "*.java")) {
            for (Path file : files) {
                if (file.getFileName().toString().equals("Calls.java"))
                    continue;
                callers += count(code(read(file)), "Calls.decide(");
            }
        }
        expect("Calls.decide is asked by CallScreen's answer alone (" + callers + ")", callers == 1);

        System.out.println("CallAnswerCheck: " + (checked - failed) + "/" + checked + " held.");
        if (failed > 0)
            System.exit(1);
    }
}
