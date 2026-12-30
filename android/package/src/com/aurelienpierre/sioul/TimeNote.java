// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.app.Notification;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.graphics.drawable.Icon;
import android.os.Build;
import android.util.Log;

import org.json.JSONException;
import org.json.JSONObject;

/**
 * The time running, in Android's notifications while a focus session runs
 * (docs/android.md, "The time running"): its task, a chronometer counting
 * from its start, the time paused left out, and Pause (Go on, while paused),
 * Stop and, for a session on a task, « Arrêter et terminer ». Rust says what to show (crates/sioul-app/src/timenote.rs, through
 * android/main.cpp) whenever the session changes, here or on another
 * device; a button reaches Rust through CardPress (TimeReceiver.act), Sioul's
 * window running or not; a tap opens Sioul. An ongoing notification the app posts stays
 * while Sioul is away, or stopped by Android: no foreground service, which
 * would keep Sioul running all day for a notification that needs nothing
 * running.
 */
final class TimeNote
{
    static final String PAUSE = "com.aurelienpierre.sioul.action.TIME_PAUSE";
    static final String RESUME = "com.aurelienpierre.sioul.action.TIME_RESUME";
    static final String STOP = "com.aurelienpierre.sioul.action.TIME_STOP";
    /** « Arrêter et terminer »: the time kept and its task done in one press (TODO 16l). */
    static final String DONE = "com.aurelienpierre.sioul.action.TIME_DONE";
    /** « En fond »: the task in hand put in the background (docs/tasks.md, "In the background"). */
    static final String BACKGROUND = "com.aurelienpierre.sioul.action.TIME_BACKGROUND";
    /** « Y retourner »: with nothing in hand, the oldest task in the background taken back in hand. */
    static final String BACK = "com.aurelienpierre.sioul.action.TIME_BACK";
    /** « Encore 10 min »: that task called back ten minutes from now. */
    static final String MORE = "com.aurelienpierre.sioul.action.TIME_MORE";

    private static final String CHANNEL = "time";
    /** The one note, by its number alone: the doses' reminders are known by their key and 1. */
    private static final int NOTE = 2;
    /** Its group: its own (Notices). */
    static final String GROUP = "sioul.time";

    private TimeNote() {}

    /** A button's action ("pause", "resume", "stop") done by Rust: the note it then showed, "" when none is left. */
    static native String nativeAction(long hours, String action);

    /**
     * What the card shows, read from Rust's JSON (timenote.rs's Note): its
     * task, its line, running or paused, where the chronometer counts from,
     * and its buttons in their order, each an action CardPress takes and its
     * word: running, Pause, Stop and « En fond »; paused, Go on (« Reprendre »),
     * Stop and « En fond ». A session on a task offers « Arrêter et terminer »
     * (`done`, TODO 16l) too; Android shows three buttons at most, so the card
     * on a task holds Pause, « Arrêter et terminer » and « En fond » in every
     * case (decided on 22 December 2026): plain Stop stays in Sioul's window
     * and on the computer's card, which keep every button. The tasks in the background are on the same card,
     * a line each at the end of its text; with nothing in hand (`hand`
     * false), their lines alone and « Y retourner », with « Encore 10 min » (`more`)
     * when the oldest has a return time. A note of an older Rust
     * says no `hand`: a task in hand, its two buttons. Plain data, so that the
     * JVM checks it (TimeCardCheck).
     */
    static final class Card
    {
        final String title;
        final String text;
        final boolean paused;
        /** Unix milliseconds the chronometer counts from; 0 while paused, no chronometer. */
        final long since;
        final String channel;
        final String[] actions;
        final String[] labels;

        private Card(JSONObject note)
        {
            title = note.optString("title");
            text = note.optString("text");
            paused = note.optBoolean("paused");
            since = paused ? 0 : note.optLong("since");
            channel = note.optString("channel", "Focus timer");
            String background = note.optString("background");
            // An older Rust says no `done`: no such button.
            String done = note.optString("done");
            String pause = note.optString("pause");
            String stop = note.optString("stop");
            // An older Rust says no `more`, nor does one without a return time: no such button.
            String more = note.optString("more");
            if (!note.optBoolean("hand", true) && !more.isEmpty()) {
                actions = new String[] { BACK, MORE };
                labels = new String[] { background, more };
            } else if (!note.optBoolean("hand", true)) {
                actions = new String[] { BACK };
                labels = new String[] { background };
            } else if (done.isEmpty() && background.isEmpty()) {
                actions = new String[] { paused ? RESUME : PAUSE, STOP };
                labels = new String[] { pause, stop };
            } else if (done.isEmpty()) {
                actions = new String[] { paused ? RESUME : PAUSE, STOP, BACKGROUND };
                labels = new String[] { pause, stop, background };
            } else if (background.isEmpty()) {
                actions = new String[] { paused ? RESUME : PAUSE, DONE };
                labels = new String[] { pause, done };
            } else {
                actions = new String[] { paused ? RESUME : PAUSE, DONE, BACKGROUND };
                labels = new String[] { pause, done, background };
            }
        }

        /** Whether its text holds more than one line (the tasks in the background): shown whole when the card opens. */
        boolean lines()
        {
            return text.indexOf('\n') >= 0;
        }

        /** Whether a chronometer counts in it: running, never paused. */
        boolean counts()
        {
            return !paused && since > 0;
        }

        /** The card for Rust's JSON; null for "" (no session: the card goes) or JSON that does not read. */
        static Card of(String json)
        {
            if (json == null || json.isEmpty())
                return null;
            try {
                return new Card(new JSONObject(json));
            } catch (JSONException e) {
                return null;
            }
        }
    }

    /**
     * Rust's note, JSON as timenote.rs writes it: put up, or changed in
     * place; "" takes it away. Any thread.
     */
    static synchronized void show(Context context, String json)
    {
        NotificationManager notifications = context.getSystemService(NotificationManager.class);
        if (json == null || json.isEmpty()) {
            notifications.cancel(NOTE);
            Notices.tidy(context, java.util.Collections.emptyList(), java.util.Collections.singleton(Notices.key(NOTE, null)));
            return;
        }
        final Card card = Card.of(json);
        if (card == null) {
            Log.e(DoseAlarms.TAG, "Time: a note that does not read; the one shown stays.");
            return;
        }
        // Low: in the shade and the status bar, without sound or banner.
        notifications.createNotificationChannel(Channels.quiet(CHANNEL, card.channel, NotificationManager.IMPORTANCE_LOW));
        Notification.Builder built = new Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.sioul_notification)
            .setColor(context.getColor(R.color.sioul_green))
            .setContentTitle(card.title)
            .setContentText(card.text)
            .setCategory(Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ? Notification.CATEGORY_STOPWATCH : Notification.CATEGORY_STATUS)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            // A group of its own: Android groups none of Sioul's notices with it (Notices).
            .setGroup(GROUP)
            .setContentIntent(open(context));
        for (int i = 0; i < card.actions.length; i++)
            built.addAction(button(context, card.actions[i], card.labels[i]));
        // The tasks in the background, a line each under the time running: the whole text when the card opens.
        if (card.lines())
            built.setStyle(new Notification.BigTextStyle().bigText(card.text));
        // Running, a chronometer from the start, the time paused left out; paused, none.
        if (card.counts())
            built.setWhen(card.since).setShowWhen(true).setUsesChronometer(true);
        else
            built.setShowWhen(false).setUsesChronometer(false);
        notifications.notify(NOTE, built.build());
        // Its group's own summary on Android 16: never bundled with another.
        Notices.tidy(context, java.util.Collections.singletonList(new Notices.Child(NOTE, null, GROUP, 0)), java.util.Collections.emptySet());
    }

    /**
     * A button: CardPress started, by no other app; never a broadcast,
     * which would wait behind those Sioul's process holds open (CardPress).
     */
    private static Notification.Action button(Context context, String action, String label)
    {
        PendingIntent press = PendingIntent.getService(context, action.hashCode(), new Intent(context, CardPress.class).setAction(action),
                                                       PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        return new Notification.Action.Builder(Icon.createWithResource(context, R.drawable.sioul_notification), label, press).build();
    }

    /** A tap: Sioul, as by its icon. */
    private static PendingIntent open(Context context)
    {
        Intent sioul = context.getPackageManager().getLaunchIntentForPackage(context.getPackageName());
        if (sioul == null)
            return null;
        return PendingIntent.getActivity(context, NOTE, sioul.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED),
                                         PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }
}
