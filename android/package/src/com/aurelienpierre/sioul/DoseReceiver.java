// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Log;

import org.json.JSONException;
import org.json.JSONObject;

/**
 * A dose's alarm, and the "Taken" of its reminder (DoseAlarms): each asks
 * Rust's side (crates/sioul-app/src/alarms.rs) on a thread of its own, the
 * broadcast held open meanwhile (goAsync). At an alarm, Rust first gives the
 * sync app twenty seconds to bring your other devices' marks; Android gives
 * the alarm's broadcast a minute (it comes from the background), the
 * button's ten seconds (from the foreground). An expedited JobScheduler job
 * would get longer, but waits for its turn, its quota and the phone's sleep,
 * where a broadcast runs at once. Past the deadline the broadcast is let go,
 * before Android takes Sioul for hung and stops it: an alarm's reminder then
 * says to check in Sioul rather than nothing, and Rust's answer, if it comes,
 * replaces it.
 */
public final class DoseReceiver extends BroadcastReceiver
{
    private static final long DEADLINE_MS = 45_000;
    private static final long FOREGROUND_DEADLINE_MS = 8_000;
    /** How long the sound of the reminder to check in Sioul, put up at the deadline, may wait: the broadcast goes within Android's minute. */
    private static final long LATE_SOUND_MS = 8_000;
    /** A dose Rust gives no answer about, while Android refuses its notices, is asked about again this much later. */
    private static final long REFUSED_MS = 15 * 60 * 1000L;

    @Override
    public void onReceive(Context context, Intent intent)
    {
        final String action = intent.getAction();
        final String key = DoseAlarms.key(intent);
        final boolean alarm = DoseAlarms.ALARM.equals(action);
        if (key.isEmpty() || !(alarm || DoseAlarms.TAKEN.equals(action)))
            return;
        final Context app = context.getApplicationContext();
        // Pressed: its notice makes no sound any more.
        if (!alarm)
            DoseAlarms.settled(key);
        final boolean foreground = (intent.getFlags() & Intent.FLAG_RECEIVER_FOREGROUND) != 0;
        final long room = foreground ? FOREGROUND_DEADLINE_MS : DEADLINE_MS;
        final Asked asked = new Asked(goAsync(), SystemClock.elapsedRealtime() + room, !foreground);
        final Handler main = new Handler(Looper.getMainLooper());
        final Runnable deadline = () -> asked.letGo(alarm ? app : null, key);
        main.postDelayed(deadline, room);
        new Thread(() -> {
            String answer = null;
            try {
                // Rung: a first hand in this process never arms it again while it is decided (DoseAlarms.RANG).
                if (alarm)
                    DoseAlarms.rang(app, key);
                DoseAlarms.load(app);
                answer = alarm ? DoseAlarms.nativeDecide(SioulApp.hours(app), key) : DoseAlarms.nativeTaken(SioulApp.hours(app), key);
            } catch (Throwable e) {
                // Sioul's library that does not load, among others: said all the same.
                Log.e(DoseAlarms.TAG, "Doses: no answer about one", Plain.of(e));
            }
            main.removeCallbacks(deadline);
            asked.answer(app, intent, key, alarm, answer);
        }, "sioul-dose").start();
    }

    /** One broadcast: answered in time, or let go at the deadline and answered after. */
    private static final class Asked
    {
        private final PendingResult broadcast;
        /** When the broadcast is let go (SystemClock.elapsedRealtime), and whether Android's minute leaves room past it. */
        private final long until;
        private final boolean background;
        private boolean late;
        /** Whether this broadcast put up the reminder to check in Sioul (over nothing shown for its dose). */
        private boolean fellBack;
        private boolean finished;

        Asked(PendingResult broadcast, long until, boolean background)
        {
            this.broadcast = broadcast;
            this.until = until;
            this.background = background;
        }

        /**
         * The deadline: an alarm not answered yet says to check in Sioul, never over
         * a reminder its dose shows already (a second decision of a dose rung
         * twice: the A4 check, #0); the broadcast goes, its sound made first
         * when it waits for its turn (on a thread of its own: this is Android's main one).
         */
        synchronized void letGo(Context alarm, String key)
        {
            if (finished)
                return;
            late = true;
            if (alarm != null && !DoseAlarms.showing(alarm, key)) {
                DoseAlarms.Sound sound = DoseAlarms.fallback(alarm, key, background ? LATE_SOUND_MS : 0);
                fellBack = true;
                if (sound != null) {
                    new Thread(() -> {
                        sound.make();
                        finish();
                    }, "sioul-dose-sound").start();
                    return;
                }
            }
            finish();
        }

        synchronized void answer(Context context, Intent intent, String key, boolean alarm, String answer)
        {
            try {
                if (alarm) {
                    // Past the deadline the broadcast is gone: nothing may wait.
                    DoseAlarms.Sound sound = decided(context, intent, key, answer, late && fellBack, late ? 0 : until - SystemClock.elapsedRealtime());
                    if (sound != null)
                        sound.make();
                } else
                    taken(context, intent, key, answer);
            } catch (RuntimeException e) {
                Log.e(DoseAlarms.TAG, "Doses: the answer about one" + " could not be shown", Plain.of(e));
            }
            finish();
        }

        private synchronized void finish()
        {
            if (finished)
                return;
            finished = true;
            broadcast.finish();
        }
    }

    /**
     * Rust's decision at a dose's time: the reminder, as Rust says it; or
     * nothing, maybe asked again later (news from another device awaited).
     * A reminder Rust says is a repeat (`"repeat"`: reminded already, still
     * not answered) replaces the one shown and sounds again.
     * `fellBack`: this broadcast put up the reminder to check in Sioul at its
     * deadline, over nothing; a late answer that nothing is to show takes
     * that away, never a reminder shown before it. Android refusing the doses'
     * notices (`"refused"`): nothing shown nor noted, asked again later or
     * as soon as they are allowed. `most`: how long its sound may wait; given
     * back when it does, the reminder shown and noted already.
     */
    private static DoseAlarms.Sound decided(Context context, Intent intent, String key, String answer, boolean fellBack, long most)
    {
        DoseAlarms.Sound sound = null;
        String name = text(intent.getStringExtra(DoseAlarms.NAME));
        JSONObject said = parse(answer);
        if (said == null) {
            if (DoseAlarms.refusedWhileWaiting(context, key)) {
                DoseAlarms.again(context, key, System.currentTimeMillis() + REFUSED_MS, name, true);
                return null;
            }
            if (!DoseAlarms.showing(context, key))
                sound = DoseAlarms.fallback(context, key, most);
            DoseAlarms.ended(context, key);
            return sound;
        }
        if (said.optBoolean("show")) {
            String title = said.optString("title");
            sound = DoseAlarms.remind(context, key, title.isEmpty() ? "Sioul" : title, said.optString("body"), name, said.optString("taken"),
                                      DoseAlarms.soundsAgain(said.optBoolean("repeat"), fellBack), said.optLong("ends"), most);
            DoseAlarms.reminded(context, key);
        } else if (fellBack) {
            // The reminder to check in Sioul, said for nothing.
            DoseAlarms.dismiss(context, key);
        }
        long again = said.optLong("again_at");
        if (again > 0)
            DoseAlarms.again(context, key, again, name, said.optBoolean("refused"));
        return sound;
    }

    /**
     * Rust's answer to "Taken": recorded, said quietly; more than half an hour
     * late, when it was taken is asked in Sioul. Else the reminder stays as it
     * was, its button still there.
     */
    private static void taken(Context context, Intent intent, String key, String answer)
    {
        String title = text(intent.getStringExtra(DoseAlarms.TITLE));
        String name = text(intent.getStringExtra(DoseAlarms.NAME));
        JSONObject said = parse(answer);
        if (said != null && said.optBoolean("done"))
            DoseAlarms.confirm(context, key, name.isEmpty() ? title : name, said.optString("line"));
        else if (said != null && said.optBoolean("open"))
            DoseAlarms.askWhen(context, key, title, said.optString("line"), intent.getLongExtra(DoseAlarms.ENDS, 0));
        else
            Log.w(DoseAlarms.TAG, "Doses: \"Taken\" not recorded");
    }

    private static JSONObject parse(String answer)
    {
        if (answer == null)
            return null;
        try {
            return new JSONObject(answer);
        } catch (JSONException e) {
            Log.e(DoseAlarms.TAG, "Doses: an answer that does not read");
            return null;
        }
    }

    private static String text(String text)
    {
        return text == null ? "" : text;
    }
}
