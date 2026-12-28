// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.graphics.drawable.Icon;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * The needs' card in Android's notifications (docs/android.md, "The needs'
 * card"; health in the plan H5): while a meal, a nap or the night is at its
 * time or goes on, its name, its moment's few words, and its statements as
 * buttons, as the card « Maintenant » offers them. Rust says what to show
 * (crates/sioul-app/src/neednote.rs, through android/main.cpp); a button
 * reaches Rust through CardPress (NeedReceiver.act), Sioul's window running
 * or not; a tap opens Sioul. Its own channel, low importance: no sound, no
 * banner. Ongoing only while the night goes on. No foreground service.
 */
final class NeedNote
{
    /** A button's action: this prefix, then the statement's word ("eat", "up"…). */
    static final String PREFIX = "com.aurelienpierre.sioul.action.NEED_";
    /** The waking's card's « Je me lève » (WakeRinger): the ring stopped first, at once, then the waking said. */
    static final String UP = "com.aurelienpierre.sioul.action.WAKE_UP";
    /** The wakings pressed before the first unlock, said once the phone started unlocked (WakeReceiver at boot). */
    static final String KEPT = "com.aurelienpierre.sioul.action.NEED_KEPT";
    /** When a statement was pressed (Unix seconds; the intent's extra): the alarm's screen says its minute. */
    static final String AT = "at";
    /** The block a card's button names (its intent's extra). */
    static final String KEY = "key";

    /** The statements a button may say, as Rust takes them (neednote.rs's SAID). */
    static final String[] WORDS = { "eat", "finished", "to-bed", "up", "nap", "later", "not-today", "take-back" };

    private static final String CHANNEL = "needs";
    /** The one card, by its number alone. */
    private static final int NOTE = 0x4EED;
    /** Its group: its own (Notices). */
    static final String GROUP = "sioul.needs";

    private NeedNote() {}

    /** A statement done by Rust ({@code "eat|meal:1"}, {@code "up"}, {@code "up@<Unix seconds>"}): the card it then showed, "" when none. */
    static native String nativeAction(long hours, String action);

    /** A button's word: the action's word after {@link #PREFIX} when Sioul says it; "" for any other. Pure. */
    static String word(String action)
    {
        if (action == null || !action.startsWith(PREFIX))
            return "";
        String word = action.substring(PREFIX.length());
        for (String known : WORDS)
            if (known.equals(word))
                return word;
        return "";
    }

    /**
     * What the card shows, read from Rust's JSON (neednote.rs's Note): its
     * title, its text, its block, whether it stays, its channel's name, and
     * its buttons in order, each an action CardPress takes and its words;
     * three at most, as Android shows. Plain data, so that the JVM checks it
     * (NeedCardCheck).
     */
    static final class Card
    {
        final String title;
        final String text;
        final String key;
        final boolean ongoing;
        final String channel;
        final String[] actions;
        final String[] labels;

        private Card(JSONObject note)
        {
            title = note.optString("title");
            text = note.optString("text");
            key = note.optString("key");
            ongoing = note.optBoolean("ongoing");
            channel = note.optString("channel", "Meals and rest");
            JSONArray said = note.optJSONArray("actions");
            JSONArray words = note.optJSONArray("labels");
            int count = 0;
            String[] a = new String[3];
            String[] l = new String[3];
            for (int i = 0; said != null && words != null && i < said.length() && i < words.length() && count < 3; i++) {
                String action = PREFIX + said.optString(i);
                // A word this Java does not know (a later Rust's) has no button.
                if (word(action).isEmpty())
                    continue;
                a[count] = action;
                l[count] = words.optString(i);
                count++;
            }
            actions = java.util.Arrays.copyOf(a, count);
            labels = java.util.Arrays.copyOf(l, count);
        }

        /** The card for Rust's JSON; null for "" (nothing now: the card goes) or JSON that does not read. */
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
     * Rust's card, JSON as neednote.rs writes it: put up, or changed in place;
     * "" takes it away. Whether a card shows now: posted, on a channel that
     * shows it, with Sioul's notifications on. When not (a card that does not
     * read, the channel turned off, notifications off), Rust posts the block's
     * notice at its time as before (review 92 R92-12). Any thread.
     */
    static synchronized boolean show(Context context, String json)
    {
        NotificationManager notifications = context.getSystemService(NotificationManager.class);
        if (json == null || json.isEmpty()) {
            notifications.cancel(NOTE);
            Notices.tidy(context, java.util.Collections.emptyList(), java.util.Collections.singleton(Notices.key(NOTE, null)));
            return false;
        }
        final Card card = Card.of(json);
        if (card == null) {
            Log.e(DoseAlarms.TAG, "Needs: a card that does not read; the one shown stays.");
            return false;
        }
        // Low: in the shade and the status bar, without sound or banner.
        notifications.createNotificationChannel(Channels.quiet(CHANNEL, card.channel, NotificationManager.IMPORTANCE_LOW));
        Notification.Builder built = new Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.sioul_notification)
            .setColor(context.getColor(R.color.sioul_green))
            .setContentTitle(card.title)
            .setContentText(card.text)
            .setCategory(Notification.CATEGORY_STATUS)
            // On the lock screen whole: a name and a time, nothing else (criterion 24).
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setOngoing(card.ongoing)
            .setOnlyAlertOnce(true)
            .setShowWhen(false)
            .setGroup(GROUP)
            .setContentIntent(open(context));
        for (int i = 0; i < card.actions.length; i++)
            built.addAction(button(context, card.actions[i], card.labels[i], card.key));
        notifications.notify(NOTE, built.build());
        Notices.tidy(context, java.util.Collections.singletonList(new Notices.Child(NOTE, null, GROUP, 0)), java.util.Collections.emptySet());
        NotificationChannel channel = notifications.getNotificationChannel(CHANNEL);
        return shows(notifications.areNotificationsEnabled(), channel == null ? NotificationManager.IMPORTANCE_NONE : channel.getImportance());
    }

    /** Whether a card posted shows: notifications on, its channel not turned off. Pure (NeedCardCheck). */
    static boolean shows(boolean enabled, int importance)
    {
        return enabled && importance != NotificationManager.IMPORTANCE_NONE;
    }

    /** A button: CardPress started, by no other app, with the block it names. */
    private static Notification.Action button(Context context, String action, String label, String key)
    {
        PendingIntent press = PendingIntent.getService(context, (action + key).hashCode(), new Intent(context, CardPress.class).setAction(action).putExtra(KEY, key),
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
