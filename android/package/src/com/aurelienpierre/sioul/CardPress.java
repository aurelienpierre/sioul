// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.app.Service;
import android.appwidget.AppWidgetManager;
import android.content.Context;
import android.content.Intent;
import android.os.IBinder;
import android.util.Log;

/**
 * The buttons of Sioul's cards in the phone's shade that act in Sioul's own
 * process (docs/android.md, "The cards' buttons"): Stop and 10 min later of
 * the alarm at waking (WakeRinger), "Let everything through" of the
 * background service's card (StepService), Pause, Go on and Stop of the time
 * running (TimeNote), Copy of a code (Notices), the needs' card's statements
 * (NeedNote) and the waking's « Je me lève », which stops the ring first; and
 * a row tapped on a list card of the home screen (HomeCardList).
 *
 * Started by the press itself (PendingIntent.getService), never sent as a
 * broadcast. Android hands one process its broadcasts one at a time, each
 * after the one before let go; Sioul's own process holds some open while
 * Rust answers on a thread of its own: an alarm's ring and its look, a
 * dose's alarm, up to fifty seconds. A button sent as a broadcast waited
 * behind them: on 15 December 2026 five presses of the alarm's Stop, from
 * 09:00:30 on, all came at 09:00:51, while its ring held the queue since
 * 09:00:00. A service started is not queued behind broadcasts, and Android
 * lets a notification's button start one from the background (the press
 * allows the app a moment for it). The background service's own buttons
 * (its calls', StepReceiver) and Show now (AppNotes.Asked) stay broadcasts:
 * their processes hold none open.
 *
 * Each press's work runs as its receiver's did: the ringer's Stop on
 * Android's main thread at once, the others on a thread of their own, Rust
 * asked there. The service stays started while one runs, which keeps the
 * process from being frozen meanwhile, and ends with the last. Read before
 * the phone's first unlock too (directBootAware), as the ringer is: its Stop
 * must work then. Not exported: Sioul's own notifications alone start it.
 */
public final class CardPress extends Service
{
    /** What a press does, by its action: {@link #kind}. */
    static final String WAKE = "wake";
    static final String THROUGH = "through";
    static final String TIME = "time";
    static final String COPY = "copy";
    static final String NEED = "need";
    static final String LIST = "list";

    private final Working working = new Working();

    /**
     * What a press asks, by its intent's action: the ringer's Stop or 10 min
     * later ({@link #WAKE}), "Let everything through" ({@link #THROUGH}), the
     * time running's buttons ({@link #TIME}), Copy ({@link #COPY}), a list
     * card's row ({@link #LIST}); "" for
     * any other, which does nothing. Pure: android/jvm-checks/CardPressCheck.java.
     */
    static String kind(String action)
    {
        if (action == null)
            return "";
        // The waking's card's « Je me lève » stops the ring as Stop does, then says the waking.
        if (WakeAlarms.STOP.equals(action) || WakeAlarms.LATER.equals(action) || NeedNote.UP.equals(action))
            return WAKE;
        if (DndReceiver.THROUGH.equals(action))
            return THROUGH;
        if (!TimeReceiver.word(action).isEmpty())
            return TIME;
        if (NoticeReceiver.COPY.equals(action))
            return COPY;
        // The needs' card's statements (NeedNote), and the alarm screen's « Je me lève » after its ring stopped.
        if (!NeedNote.word(action).isEmpty() || NeedNote.KEPT.equals(action))
            return NEED;
        // A list card's rows on the home screen, and one placed from Sioul (HomeCardList).
        if (HomeCardList.TAP.equals(action) || HomeCardList.PINNED.equals(action))
            return LIST;
        return "";
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId)
    {
        final String action = intent == null ? null : intent.getAction();
        final Context app = getApplicationContext();
        working.begin(startId);
        switch (kind(action)) {
        case WAKE: {
            // As the screen's buttons do: on this thread, at once (WakeRinger is in this process).
            final boolean trial = intent.getBooleanExtra(WakeAlarms.TRIAL, false);
            WakeRinger.stop(app, WakeAlarms.LATER.equals(action), trial);
            // « Je me lève »: the ring stopped first, then the waking said at that minute; a try says nothing.
            if (NeedNote.UP.equals(action) && !trial) {
                final long at = System.currentTimeMillis() / 1000;
                later("need", () -> NeedReceiver.act(app, "up", "", at));
            } else {
                done();
            }
            break;
        }
        case THROUGH: {
            final boolean on = intent.getBooleanExtra("on", false);
            final int minutes = Math.max(0, intent.getIntExtra("minutes", 0));
            // Its time heard here, in the order of the presses: each is applied on a thread of its own.
            final long at = System.currentTimeMillis();
            later("let through", () -> DndReceiver.through(app, on, minutes, at));
            break;
        }
        case TIME:
            later("time", () -> TimeReceiver.act(app, TimeReceiver.word(action)));
            break;
        case COPY:
            NoticeReceiver.copy(app, intent);
            done();
            break;
        case NEED: {
            if (NeedNote.KEPT.equals(action)) {
                later("need", () -> NeedReceiver.saidKept(app));
                break;
            }
            final String word = NeedNote.word(action);
            // The needs' card's « Je me lève » while the waking rings: the ring stops first, on this
            // thread, as the ringer's own button does (review 92 R92-9); a try rings on.
            if ("up".equals(word) && WakeRinger.ringing() && !WakeRinger.trying())
                WakeRinger.stop(app, false, false);
            final String key = intent.getStringExtra(NeedNote.KEY);
            final long at = intent.getLongExtra(NeedNote.AT, 0);
            later("need", () -> NeedReceiver.act(app, word, key == null ? "" : key, at));
            break;
        }
        case LIST: {
            if (HomeCardList.TAP.equals(action)) {
                HomeCardList.tapped(app, intent, this::done);
                break;
            }
            // Placed from Sioul: the card's number, filled in by Android, given what it shows.
            final int id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID);
            final String shows = intent.getStringExtra(HomeCardList.KEY);
            later("list card", () -> {
                if (id != AppWidgetManager.INVALID_APPWIDGET_ID && shows != null)
                    HomeCardList.show(app, id, shows);
            });
            break;
        }
        default:
            done();
            break;
        }
        // Never started again by Android: a press lost with the process is pressed again by the person.
        return START_NOT_STICKY;
    }

    /** A press's work on a thread of its own; the service ends after the last. */
    private void later(String what, Runnable work)
    {
        new Thread(() -> {
            try {
                work.run();
            } catch (Throwable e) {
                Log.e(DoseAlarms.TAG, "Card: " + what + " not done", Plain.of(e));
            } finally {
                done();
            }
        }, "sioul-press").start();
    }

    /**
     * One press done: the service ends once none is left, by the latest
     * start's id, so that a press started meanwhile keeps it. Any thread.
     */
    private void done()
    {
        int last = working.end();
        if (last >= 0)
            stopSelf(last);
    }

    @Override
    public IBinder onBind(Intent intent)
    {
        return null;
    }

    /**
     * The presses at work: the service ends when the last of them is done,
     * never while another still runs (their threads finish in any order),
     * and by the latest start's id, which Android refuses when a press came
     * after it. Pure: android/jvm-checks/CardPressCheck.java.
     */
    static final class Working
    {
        private int count = 0;
        private int latest = -1;

        /** A press started, by its start's id. */
        synchronized void begin(int startId)
        {
            count++;
            latest = Math.max(latest, startId);
        }

        /** One done: the latest start's id when none is left, else -1. */
        synchronized int end()
        {
            if (count > 0)
                count--;
            return count == 0 ? latest : -1;
        }
    }
}
