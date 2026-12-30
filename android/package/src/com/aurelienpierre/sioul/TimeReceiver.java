// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;

import java.util.concurrent.atomic.AtomicBoolean;

/**
 * A button of the time running (TimeNote) on a note an older Sioul posted
 * (since 0.5.5 its buttons start CardPress, which calls {@link #act}): Pause, Go on or Stop, done by
 * Rust's side (crates/sioul-app/src/timenote.rs) on a thread of its own, the
 * broadcast held open meanwhile (goAsync), Sioul's window running or not.
 * Rust reads first what your other devices did, so that a button a moment
 * behind changes nothing of it, then shows the note as it follows itself:
 * two buttons pressed in a row show in their order. Android gives a button's
 * broadcast ten seconds: past eight it is let go, and Rust's note comes when
 * it is done. The phone started, or Sioul updated: Android took the card
 * away, and Rust puts it back for a session still running ("show"), Sioul's
 * window closed (AndroidManifest.xml's intent filter).
 */
public final class TimeReceiver extends BroadcastReceiver
{
    private static final long DEADLINE_MS = 8_000;

    @Override
    public void onReceive(Context context, Intent intent)
    {
        final String action = word(intent.getAction());
        if (action.isEmpty())
            return;
        final Context app = context.getApplicationContext();
        final PendingResult broadcast = goAsync();
        final AtomicBoolean finished = new AtomicBoolean();
        final Runnable letGo = () -> {
            if (finished.compareAndSet(false, true))
                broadcast.finish();
        };
        final Handler main = new Handler(Looper.getMainLooper());
        main.postDelayed(letGo, DEADLINE_MS);
        new Thread(() -> {
            act(app, action);
            main.removeCallbacks(letGo);
            letGo.run();
        }, "sioul-time").start();
    }

    /**
     * A button done by Rust (`action`: "pause", "resume", "stop", "done"; "show" changes
     * nothing and puts the card up again), which shows the note as it follows. From CardPress since 0.5.5; from this
     * receiver for a note an older Sioul posted. Blocks: never on Android's
     * main thread.
     */
    static void act(Context app, String action)
    {
        try {
            DoseAlarms.load(app);
            String note = TimeNote.nativeAction(SioulApp.hours(app), action);
            Log.i(DoseAlarms.TAG, "Time: " + action + (note == null || note.isEmpty() ? ", no session left." : ", done."));
        } catch (Throwable e) {
            // Sioul's library that does not load, among others: the note stays as it was.
            Log.e(DoseAlarms.TAG, "Time: " + action + " not done", Plain.of(e));
        }
    }

    /**
     * The button's action as Rust reads it: "pause", "resume", "stop", "done", "background", "back", "more";
     * "show" for the phone started or Sioul updated; "" for any other.
     */
    static String word(String action)
    {
        // The card again, for a session still running: Android takes an app's notifications away
        // at an update and at a restart, and nothing else puts it back until the window opens.
        if (Intent.ACTION_BOOT_COMPLETED.equals(action) || Intent.ACTION_MY_PACKAGE_REPLACED.equals(action))
            return "show";
        if (TimeNote.PAUSE.equals(action))
            return "pause";
        if (TimeNote.RESUME.equals(action))
            return "resume";
        if (TimeNote.STOP.equals(action))
            return "stop";
        // « Arrêter et terminer » (timenote.rs's act_done).
        if (TimeNote.DONE.equals(action))
            return "done";
        // The tasks in the background (timenote.rs's act_on_background).
        if (TimeNote.BACKGROUND.equals(action))
            return "background";
        if (TimeNote.BACK.equals(action))
            return "back";
        if (TimeNote.MORE.equals(action))
            return "more";
        return "";
    }
}
