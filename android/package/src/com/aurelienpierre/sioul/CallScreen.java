// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.telecom.Call;
import android.telecom.CallScreeningService;
import android.util.Log;

/**
 * Android's question about each call, to Sioul as the "Caller ID &amp; spam app"
 * (docs/android.md, "Calls"): answered from the table Rust wrote ahead
 * ({@link Calls#decide}), in a process of its own (":calls") that never loads
 * Sioul's library or Qt, so that Telecom, which holds the ringing until it
 * hears back (five seconds at most), waits milliseconds. A call is let ring,
 * or refused plainly: declined as by hand, so the network sends it to your
 * voicemail; no missed-call notification for it; still in the phone's call
 * history, with Sioul's name. The decision is made on a thread of the call's
 * own, never on Android's main thread ({@link CallAnswer}). Every incoming
 * call, declined or let ring, is
 * then listed for Sioul ({@link Calls#held}), once Android has its answer: the Porch
 * of each of your devices lists the declined ones. Sioul never answers a
 * call, never records one, never listens.
 *
 * Outgoing calls come here too (to name who is called, which Sioul does
 * not): one to an emergency number lets every call ring for a day.
 */
public final class CallScreen extends CallScreeningService
{
    /**
     * Android's question, on its main thread, which delivers the screen's
     * touches: answered from a thread of the call's own ({@link CallAnswer}),
     * within Android's limit; this returns at once.
     */
    @Override
    public void onScreenCall(final Call.Details details)
    {
        final Context app = getApplicationContext();
        final Handler main = new Handler(Looper.getMainLooper());
        CallAnswer.start(new CallAnswer.Screened() {
            @Override
            public Calls.Decision decide()
            {
                return Calls.decide(CallScreen.this, details, System.currentTimeMillis());
            }

            @Override
            public boolean respond(Calls.Decision decision)
            {
                CallResponse.Builder response = new CallResponse.Builder();
                if (decision.refuse) {
                    response.setDisallowCall(true)
                        .setRejectCall(true)
                        .setSkipNotification(true);
                }
                try {
                    respondToCall(details, response.build());
                } catch (RuntimeException e) {
                    Log.e(Calls.TAG, "Calls: the answer did not reach Android; the call rings.", e);
                    return false;
                }
                if (!"outgoing".equals(decision.why))
                    Log.i(Calls.TAG, "Calls: " + (decision.refuse ? "refused" : "rings") + " (" + decision.why + (decision.who.isEmpty() ? "" : ", " + decision.who) + (decision.column.isEmpty() ? "" : ", " + decision.column) + ").");
                return true;
            }

            @Override
            public void listed(Calls.Decision decision)
            {
                // Declined or let ring, listed (never an outgoing call, nor one Sioul could not decide),
                // and carried to your computers by a step soon, as a message for them is: the
                // background service's looks may be a quarter of an hour apart while nothing happens.
                try {
                    Calls.held(app, decision);
                    if (!"outgoing".equals(decision.why))
                        StepService.soon(app);
                } catch (RuntimeException e) {
                    Log.w(Calls.TAG, "Calls: a call screened not listed: " + e);
                }
            }

            @Override
            public void said(String line, Throwable failure)
            {
                if (failure == null)
                    Log.w(Calls.TAG, line);
                else
                    Log.e(Calls.TAG, line, failure);
            }
        }, (ms, run) -> main.postDelayed(run, ms), CallAnswer.WAIT_MS);
    }
}
