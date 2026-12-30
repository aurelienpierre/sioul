// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.app.Notification;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.graphics.drawable.Icon;
import android.os.Build;
import android.os.IBinder;
import android.os.SystemClock;
import android.util.Log;

import org.json.JSONException;
import org.json.JSONObject;

/**
 * The phone's sealing in the foreground (docs/store.md, "On a phone";
 * crates/sioul-app/src/phonestore.rs): while Sioul seals what it keeps here,
 * or puts it back in clear, this service keeps Sioul's own process in the
 * foreground, so that the work goes on when the screen locks or another app
 * comes forward, with a quiet notification of its progress ("120 of 8000
 * files") and, for a sealing, "Stop for now". It does no work itself: the
 * work runs on a thread of the window's process, which this service keeps
 * running; it ends with the work. In Sioul's own process (no
 * android:process), its foreground type dataSync: files of the app
 * processed on the phone.
 *
 * Rust says what to show (phonestore.rs, through StepService.call's
 * "seal-note"): JSON {title, text, done, of, stop, channel} while the work
 * runs, "" once it ended. "Stop for now" reaches Rust (nativeStop), which
 * stops the sealing between two of its turns: every file sealed or still in
 * clear, nothing lost, and it goes on at the next start.
 */
public final class SealService extends Service
{
    static final String STOP = "com.aurelienpierre.sioul.action.SEAL_STOP";

    private static final String CHANNEL = "store-work";
    /** Its one notification, by number. */
    static final int NOTE = 0x5EA1;
    /** Its group, its own (Notices). */
    static final String GROUP = "sioul.store-work";
    /** Android refused a start a moment ago: not tried again before this long. */
    private static final long RETRY_MS = 5000;

    /** What Rust last said to show; null once the work ended. */
    private static JSONObject shown = null;
    /** The service running in this process, once in the foreground. */
    private static SealService running = null;
    /** A start asked of Android, its onStartCommand not come yet. */
    private static boolean starting = false;
    /** When a start was last asked (SystemClock.elapsedRealtime). */
    private static long tried = -RETRY_MS;

    /** "Stop for now": Rust stops the sealing between two of its turns. */
    static native void nativeStop();

    /**
     * Rust's note: the service started in the foreground with it, or its
     * notification changed in place; "" ends it. Android refuses a start
     * from the background (Android 12 and later): tried again with a later
     * note, the window in view by then. Any thread.
     */
    static synchronized void show(Context context, String json)
    {
        if (json == null || json.isEmpty()) {
            shown = null;
            // Running: it ends itself, in the foreground already. Starting: it ends as it comes.
            if (running != null)
                running.end();
            return;
        }
        try {
            shown = new JSONObject(json);
        } catch (JSONException e) {
            Log.e(DoseAlarms.TAG, "Sealing: a note that does not read; the one shown stays. " + Plain.kind(e));
            return;
        }
        if (running != null) {
            running.post();
            return;
        }
        long now = SystemClock.elapsedRealtime();
        // A start asked and not come after a while is asked again (Android may drop one).
        if (now - tried < (starting ? 3 * RETRY_MS : RETRY_MS))
            return;
        tried = now;
        try {
            context.startForegroundService(new Intent(context, SealService.class));
            starting = true;
        } catch (IllegalStateException | SecurityException e) {
            Log.w(DoseAlarms.TAG, "Sealing: not in the foreground now, tried again with the next note: " + Plain.kind(e));
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId)
    {
        if (intent != null && STOP.equals(intent.getAction())) {
            // Pressed on the notification: Rust stops between two turns, then says "".
            nativeStop();
            synchronized (SealService.class) {
                // Pressed as the work ended: this start alone, ended at once.
                if (running != this)
                    stopSelf(startId);
            }
            return START_NOT_STICKY;
        }
        synchronized (SealService.class) {
            starting = false;
            running = this;
            // Within seconds of a start, always, as Android asks of a foreground service.
            if (!foreground()) {
                running = null;
                stopSelf();
            } else if (shown == null) {
                // Ended before it came: in the foreground a moment, then gone.
                end();
            }
        }
        // Killed with Sioul's process, never started again: the work went with it.
        return START_NOT_STICKY;
    }

    /** In the foreground with the note; false when Android refused. */
    private boolean foreground()
    {
        Notification built = note(this, shown);
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
                startForeground(NOTE, built, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
            else
                startForeground(NOTE, built);
            Notices.tidy(this, java.util.Collections.singletonList(new Notices.Child(NOTE, null, GROUP, 0)), java.util.Collections.emptySet());
            return true;
        } catch (RuntimeException e) {
            Log.w(DoseAlarms.TAG, "Sealing: not in the foreground: " + Plain.kind(e));
            return false;
        }
    }

    /** The note changed in place: its progress, its words. */
    private void post()
    {
        getSystemService(NotificationManager.class).notify(NOTE, note(this, shown));
    }

    /** The work ended: the notification and the service go. */
    private void end()
    {
        running = null;
        stopForeground(STOP_FOREGROUND_REMOVE);
        stopSelf();
        Notices.tidy(this, java.util.Collections.emptyList(), java.util.Collections.singleton(Notices.key(NOTE, null)));
    }

    /**
     * Android 15's limit for a dataSync service (six hours a day), never
     * reached by a sealing: the service goes, the work goes on as before it.
     */
    @Override
    public void onTimeout(int startId, int type)
    {
        synchronized (SealService.class) {
            end();
        }
    }

    @Override
    public void onDestroy()
    {
        synchronized (SealService.class) {
            if (running == this)
                running = null;
        }
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent)
    {
        return null;
    }

    /**
     * The quiet notification of the work: low importance, no sound, its
     * progress as a bar and in words, "Stop for now" for a sealing. It names
     * no file: counts alone, shown on the lock screen as they are.
     */
    static Notification note(Context context, JSONObject note)
    {
        JSONObject words = note == null ? new JSONObject() : note;
        NotificationManager notifications = context.getSystemService(NotificationManager.class);
        notifications.createNotificationChannel(Channels.quiet(CHANNEL, words.optString("channel", "Sealing"), NotificationManager.IMPORTANCE_LOW));
        int of = Math.max(0, words.optInt("of", 0));
        int done = Math.min(Math.max(0, words.optInt("done", 0)), of);
        Notification.Builder built = new Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.sioul_notification)
            .setColor(context.getColor(R.color.sioul_green))
            .setContentTitle(words.optString("title"))
            .setContentText(words.optString("text"))
            .setStyle(new Notification.BigTextStyle().bigText(words.optString("text")))
            .setCategory(Notification.CATEGORY_PROGRESS)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setProgress(of, done, of == 0)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setShowWhen(false)
            // A group of its own: Android groups none of Sioul's notices with it (Notices).
            .setGroup(GROUP)
            .setContentIntent(open(context));
        String stop = words.optString("stop", "");
        if (!stop.isEmpty()) {
            PendingIntent press = PendingIntent.getService(context, NOTE, new Intent(context, SealService.class).setAction(STOP),
                                                           PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
            built.addAction(new Notification.Action.Builder(Icon.createWithResource(context, R.drawable.sioul_notification), stop, press).build());
        }
        // Shown at once, never after Android's ten seconds' wait of a foreground service's notification.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S)
            built.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE);
        return built.build();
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
