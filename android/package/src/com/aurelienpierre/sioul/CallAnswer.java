// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import java.util.concurrent.atomic.AtomicBoolean;

/**
 * One call's answer (CallScreen), decided on a thread of its own and never on
 * Android's main thread, which delivers the screen's touches: the decision
 * reads Sioul's files under their lock, seals the call it remembers and asks
 * the phone's contacts (50 to 200 ms). Android's main thread only starts the
 * thread and sets a deadline. The answer reaches Android once: the
 * decision's, or, when none came within {@link #WAIT_MS}, a ring, as Android
 * itself would at its limit. The call is then listed on the same thread
 * ({@link Calls#held}); one decided after the deadline is listed as it went,
 * rung and undecided. The decision is the one made before (`Calls.decide`
 * unchanged); android/jvm-checks/CallAnswerCheck.java checks the rest on the
 * computer's JVM.
 */
final class CallAnswer
{
    /**
     * How long the decision is waited for (ms): Android waits five seconds
     * at most from when it asked, the service's start included.
     */
    static final long WAIT_MS = 3000;

    /** One call as its answer sees it: CallScreen on the phone, a stand-in in the checks. */
    interface Screened
    {
        /** Sioul's decision ({@link Calls#decide}), made on the answer's thread. */
        Calls.Decision decide() throws Exception;

        /** The answer handed to Android; false when it did not reach Android. */
        boolean respond(Calls.Decision decision);

        /** After the answer, on the answer's thread: the call listed, a step asked for. */
        void listed(Calls.Decision answered);

        /** A line for the log, with what failed (or null). */
        void said(String line, Throwable failure);
    }

    /** A run set `ms` from now on another thread than the answer's: a post on Android's main looper, nothing waited for. */
    interface Deadline
    {
        void after(long ms, Runnable run);
    }

    private final Screened call;
    private final long waitMs;
    private final AtomicBoolean given = new AtomicBoolean();

    private CallAnswer(Screened call, long waitMs)
    {
        this.call = call;
        this.waitMs = waitMs;
    }

    /**
     * The call's thread started and its deadline set; returns at once, so
     * that the caller (Android's main thread) waits for nothing.
     */
    static void start(Screened call, Deadline deadline, long waitMs)
    {
        final CallAnswer answer = new CallAnswer(call, waitMs);
        deadline.after(waitMs, answer::ringAtDeadline);
        new Thread(answer::decideAndAnswer, "sioul-call").start();
    }

    /** The deadline: no answer given yet, the call rings; the decision, when it comes, is only listed. */
    void ringAtDeadline()
    {
        if (!given.compareAndSet(false, true))
            return;
        call.said("Calls: no decision within " + waitMs + " ms, the call rings.", null);
        call.respond(Calls.Decision.ring("error"));
    }

    /** The answer's thread: the decision, answered unless the deadline answered first, then the call listed. */
    void decideAndAnswer()
    {
        Calls.Decision decision;
        try {
            decision = call.decide();
            if (decision == null)
                decision = Calls.Decision.ring("error");
        } catch (Throwable e) {
            // Whatever fails, the call rings, as Android would without Sioul.
            call.said("Calls: no decision, the call rings.", e);
            decision = Calls.Decision.ring("error");
        }
        if (given.compareAndSet(false, true)) {
            // Not listed when the answer did not reach Android, as before.
            if (!call.respond(decision))
                return;
        } else {
            call.said("Calls: decided after the deadline; listed as rung.", null);
            rungUndecided(decision);
        }
        call.listed(decision);
    }

    /** A decision the deadline overtook, as the call went: it rang, undecided (an outgoing call stays outgoing). */
    static void rungUndecided(Calls.Decision decision)
    {
        if ("outgoing".equals(decision.why))
            return;
        decision.refuse = false;
        decision.why = "error";
    }
}
