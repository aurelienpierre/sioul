// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.content.Context;
import android.content.SharedPreferences;
import android.util.Log;

/**
 * A statement of the needs' card (NeedNote), or the alarm's « Je me lève »,
 * done by Rust's side (crates/sioul-app/src/neednote.rs) on CardPress's
 * thread, Sioul's window running or not: the day written under its file's
 * lock and the record of sleep after it, the wakings handed again, the card
 * put up as it now is, then an exchange. Not a receiver of broadcasts: its
 * presses start CardPress, which is queued behind none (CardPress).
 *
 * Before the phone's first unlock Sioul's files cannot be read: a waking
 * pressed then is kept with the alarms' own list (device-protected storage,
 * its minute alone) and said at Sioul's next start after the unlock
 * ({@link #saidKept}), at the minute it was pressed.
 */
final class NeedReceiver
{
    /** The wakings pressed before the first unlock, by their minute (Unix seconds), in device-protected storage. */
    private static final String KEPT = "sioul-needs-kept";
    private static final String UPS = "ups";

    private NeedReceiver() {}

    /**
     * A statement done by Rust (`word`: "eat", "up"…; `key`: the block the
     * card named, "" for the one the moment names; `at`: Unix seconds it was
     * pressed, 0 for now). Before the first unlock, a waking is kept (Pure
     * order: {@link #asked}); another statement is let go, said in the log:
     * the card's own buttons need no unlock, but Sioul's files do. Blocks:
     * never on Android's main thread.
     */
    static void act(Context app, String word, String key, long at)
    {
        if (word.isEmpty())
            return;
        if (!WakeAlarms.unlocked(app)) {
            if ("up".equals(word))
                keep(app, at > 0 ? at : System.currentTimeMillis() / 1000);
            else
                Log.i(DoseAlarms.TAG, "Needs: " + word + " before the first unlock: not said.");
            return;
        }
        saidKept(app);
        say(app, asked(word, key, at));
    }

    /** What Rust is handed for a press: {@code "up"}, {@code "up@<Unix seconds>"} for a minute past, then {@code "|<block>"}. Pure. */
    static String asked(String word, String key, long at)
    {
        String said = at > 0 ? word + "@" + at : word;
        return key == null || key.isEmpty() ? said : said + "|" + key;
    }

    private static void say(Context app, String action)
    {
        try {
            DoseAlarms.load(app);
            String card = NeedNote.nativeAction(SioulApp.hours(app), action);
            Log.i(DoseAlarms.TAG, "Needs: " + action + (card == null || card.isEmpty() ? ", no card left." : ", done."));
        } catch (Throwable e) {
            // Sioul's library that does not load, among others: the card stays as it was.
            Log.e(DoseAlarms.TAG, "Needs: " + action + " not done", Plain.of(e));
        }
    }

    /**
     * The wakings kept before the first unlock, said now, each at its own
     * minute, then forgotten. At each press after the unlock and at the
     * alarms' start after it (WakeReceiver). Blocks: never on Android's main
     * thread.
     */
    static synchronized void saidKept(Context app)
    {
        if (!WakeAlarms.unlocked(app))
            return;
        SharedPreferences kept = kept(app);
        String ups = kept.getString(UPS, "");
        if (ups.isEmpty())
            return;
        kept.edit().remove(UPS).commit();
        for (String at : ups.split(",")) {
            try {
                say(app, asked("up", "", Long.parseLong(at.trim())));
            } catch (NumberFormatException e) {
                // A minute that does not read: let go.
            }
        }
    }

    private static synchronized void keep(Context app, long at)
    {
        SharedPreferences kept = kept(app);
        String ups = kept.getString(UPS, "");
        kept.edit().putString(UPS, ups.isEmpty() ? String.valueOf(at) : ups + "," + at).commit();
        Log.i(DoseAlarms.TAG, "Needs: up before the first unlock, kept for the next start.");
    }

    /** Kept where the phone reads it before its first unlock: minutes alone, nothing of what Sioul keeps. */
    private static SharedPreferences kept(Context app)
    {
        return app.createDeviceProtectedStorageContext().getSharedPreferences(KEPT, Context.MODE_PRIVATE);
    }
}
