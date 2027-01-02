// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.app.ActivityManager;
import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.graphics.drawable.Icon;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.provider.Settings;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.RandomAccessFile;
import java.nio.channels.FileLock;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/**
 * Doses reminded while Sioul is not on the screen (docs/android.md, "Doses
 * while Sioul is away"). Android freezes an app it does not show: each coming
 * dose is given to Android's alarm clock ahead, and at its time DoseReceiver
 * asks Rust's side what to say (crates/sioul-app/src/alarms.rs), which reads
 * first what your other devices marked. Here: the alarms, their list kept for
 * Android's restarts, the reminders, the dose of a tapped one, and Sioul's
 * library, loaded without its window when Android starts Sioul for an alarm
 * alone (android/main.cpp).
 */
final class DoseAlarms
{
    static final String TAG = "sioul";
    static final String ALARM = "com.aurelienpierre.sioul.action.DOSE_ALARM";
    static final String TAKEN = "com.aurelienpierre.sioul.action.DOSE_TAKEN";
    /** The dose as the list names it: "Levothyroxine · 75 µg". */
    static final String NAME = "name";
    /** The reminder's title and text, as Rust said them. */
    static final String TITLE = "title";
    static final String BODY = "body";
    /** When its dose no longer waits (Unix milliseconds), as Rust said it with the reminder. */
    static final String ENDS = "ends";
    /** On a notification: the reminder to check in Sioul, said without Rust's answer. */
    private static final String FALLBACK = "sioul.fallback";
    /** The group of the lines "Taken at 08:03", which has no summary: silent ({@link #confirm}). */
    private static final String SAID = "sioul.doses-said";

    private static final String SCHEME = "sioul-dose";
    private static final String CHANNEL = "doses";
    private static final String KEPT = "sioul-doses";
    /** The list kept by a Sioul up to 26 October 2026, in its preferences: read once, then the record's. */
    private static final String LIST = "alarms";
    private static final String OPENED = "opened";
    /**
     * What Android holds of the doses' alarms, one record for every process
     * of Sioul (the window's, and :steps', which hands them too after its
     * exchanges): read fresh under a lock of the file system both take, so
     * that none is cancelled, doubled or missed whichever hands them, in
     * whatever order (the check of 1b6795e, H1). Beside it, its lock.
     */
    private static final String RECORD = "dose-alarms.json";
    private static final String RECORD_LOCK = "dose-alarms.lock";
    /** A dose past by more than this, never armed here: not armed now (it rang, or is not this device's to say). As Rust's GRACE_MINUTES. */
    static final long GRACE_MS = 30 * 60 * 1000L;
    /** How late Android may deliver an inexact alarm: an hour (`setAndAllowWhileIdle`). */
    static final long LATE_MS = 60 * 60 * 1000L;
    /** An entry asked again later by its receiver (sleep, a pause, news awaited): kept at that time while Rust still lists its dose. */
    static final String AGAIN = "again";
    /**
     * When an entry's alarm rang (ms; DoseReceiver notes it at the broadcast,
     * under the record's lock), with the process deciding it (`RANG_BY`, its
     * pid) and the boot it runs in (`RANG_BOOT`): while that process is there,
     * no hand arms it again, however long its decision runs, so that no dose
     * is decided twice (the A4 check, #0 and #22; the A6 check, L2: a minute
     * passed was taken for a dead decision). Still listed once that process
     * is gone (a crash, a kill, a restart), its decision died with it: any
     * hand arms it again within the half hour, the mark dropped, so that it
     * still rings (the A5 check, L1).
     */
    static final String RANG = "rang";
    static final String RANG_BY = "rangBy";
    static final String RANG_BOOT = "rangBoot";
    /**
     * On an entry that rang: its decision ended, its process there still. No
     * hand arms it again for that (as `RANG` says), and nothing is to replace
     * its reminder to check in Sioul any more: gone from the list, that goes.
     */
    static final String DECIDED = "decided";

    /** Whether the process that decides a dose, by its pid and the boot it ran in, is there still. */
    interface Deciders
    {
        boolean alive(int pid, int boot);
    }
    /**
     * Rust's tag on the dose that replaced one whose reminder was taken away
     * as gone (its key): armed once, at once if its time is past, even past
     * GRACE_MS, and kept at that time (the A4 check, #1).
     */
    static final String REPLACES = "replaces";
    /**
     * Rust's tag on a dose no longer in the schedule for one reason, the
     * phone's zone that changed since its time came: nothing to arm, and its
     * reminder to check in Sioul stays, since no other alarm asks for it
     * (Rust tags none whose take comes again in the new zone: that one rings).
     */
    static final String ZONED = "zoned";
    /**
     * On an entry asked again because Android refuses the doses' notices
     * (Rust's `"refused"`, noted reminded nowhere): looked at at that time,
     * or as soon as they are allowed ({@link #allowed}, {@link #set}).
     */
    static final String REFUSED = "refused";
    /** Rust's tag on a dose reminded already, listed at its next repeat. */
    static final String REPEAT = "repeat";
    /** A reminder is known by its dose's key (its tag) and this number. */
    private static final int REMINDER = 1;
    /** How long a dose's notice stays once shown, when Rust says no end; and how long after its time Rust lists its dose (dose_repeats::CEILING). */
    static final long WAITS_MS = 12 * 60 * 60 * 1000L;
    /** "Taken at 08:03" stays half a day in the shade. */
    private static final long CONFIRMED_MS = 12 * 60 * 60 * 1000L;

    private static boolean loaded;
    /** Sioul's library loaded in this process, started or not ({@link #library}). */
    private static boolean libraryLoaded;
    /** Whether this process armed the alarms since it began: its first hand arms them all again (a stop by force forgets them). */
    private static boolean armedHere;

    private DoseAlarms() {}

    // ---------------------------------------------------------------- Sioul's library

    static native void nativeInit(Context context);
    static native String nativeDecide(long hours, String key);
    static native String nativeTaken(long hours, String key);
    static native void nativeZone(long hours, String zone);

    /**
     * The phone's zone changed, or its clock was set (WakeReceiver, on its
     * thread, the broadcast held open, the phone unlocked): the doses handed
     * again at once, their keys made in the zone Java has (Rust's own reading
     * of it lags minutes).
     */
    static void zoneChanged(Context context)
    {
        try {
            load(context);
            nativeZone(SioulApp.hours(context), java.time.ZoneId.systemDefault().getId());
        } catch (Throwable e) {
            Log.e(TAG, "Doses: not handed again after a change of zone. " + Plain.kind(e));
        }
    }

    /**
     * Sioul's library, loaded and started once per process. Android may start
     * Sioul for an alarm alone, without its window: then without Qt's Java
     * side, which Qt's loader starts when the window opens. The library alone
     * is loaded (Qt's libraries come as its own), by its name in the manifest
     * and the processor, as Qt names it: libsioul_arm64-v8a.so.
     */
    static synchronized void load(Context context)
    {
        if (loaded)
            return;
        library(context);
        nativeInit(context.getApplicationContext());
        loaded = true;
    }

    /** Whether Sioul's library was started in this process ({@link #load}). */
    static synchronized boolean started()
    {
        return loaded;
    }

    /**
     * Sioul's library loaded in this process, and nothing of it started: the
     * USB provider's read through the store ({@link Door#readAlone}, review 17
     * R17-2) needs Rust without Sioul's start (no security key listened for,
     * no putting back in clear finished, no store kept).
     */
    static synchronized void library(Context context)
    {
        if (libraryLoaded)
            return;
        String name = "sioul";
        try {
            PackageManager packages = context.getPackageManager();
            Intent launcher = packages.getLaunchIntentForPackage(context.getPackageName());
            ComponentName window = launcher == null ? null : launcher.getComponent();
            ActivityInfo info = window == null ? null : packages.getActivityInfo(window, PackageManager.GET_META_DATA);
            if (info != null && info.metaData != null)
                name = info.metaData.getString("android.app.lib_name", name);
        } catch (PackageManager.NameNotFoundException e) {
            Log.w(TAG, "Doses: the library's name is not in the manifest, \"sioul\" taken.");
        }
        UnsatisfiedLinkError first = null;
        for (String abi : Build.SUPPORTED_ABIS) {
            try {
                System.loadLibrary(name + "_" + abi);
                libraryLoaded = true;
                return;
            } catch (UnsatisfiedLinkError e) {
                if (first == null)
                    first = e;
            }
        }
        throw first != null ? first : new UnsatisfiedLinkError("Doses: no library " + name);
    }

    // ---------------------------------------------------------------- the alarms

    /**
     * Rust's coming doses (android/main.cpp): JSON [{key, at (Unix
     * milliseconds), title}], from half a day back (each dose not marked) to
     * two days ahead; one reminded already and still not answered is listed
     * with the time of its next repeat as its `at` (`"repeat": true`), so that
     * its alarm is kept there. What Android is to hold is decided from
     * the record every process reads fresh (`Plan`), under its lock: those
     * no longer listed cancelled, those new or moved armed, a dose asked
     * again later kept at that time, nothing else touched. Any thread, any
     * process.
     */
    static synchronized void set(Context context, String json)
    {
        final JSONArray doses;
        try {
            doses = new JSONArray(json);
        } catch (JSONException e) {
            Log.e(TAG, "Doses: the list of alarms does not read; those given before stay. " + Plain.kind(e));
            return;
        }
        FileLock held = null;
        final Plan plan;
        try {
            held = lockRecord(context);
            final JSONArray kept = record(context);
            final long now = System.currentTimeMillis();
            // Those Android refused to show, its notices allowed since: they ring now.
            final Set<String> freed = notificationsAllowed(context) ? Plan.allowedIn(kept, now) : Set.of();
            plan = Plan.of(kept, doses, now, armedHere, (pid, boot) -> alive(context, pid, boot));
            plan.armAlso(freed);
            for (String key : plan.cancel)
                cancel(context, key);
            // Never noted reminded, so that Rust takes none away of a dose gone: said for nothing now.
            for (String key : plan.gone)
                if (fallbackShowing(context, key))
                    dismiss(context, key);
            for (JSONObject dose : plan.arm)
                alarm(context, key(dose), dose.optLong("at"), dose.optString("title"));
            // Armed: never a first hand again in this process, the record written or not (a full disk:
            // until 27 October 2026 each hand then armed the last half hour's doses again, the A4 check, #5).
            armedHere = true;
            keepRecord(context, plan.record);
        } catch (IOException e) {
            Log.e(TAG, "Doses: the alarms' record could not be held; those given before stay. " + Plain.kind(e));
            return;
        } finally {
            release(held);
        }
        channel(context);
        if (!plan.arm.isEmpty() || !plan.cancel.isEmpty())
            Log.i(TAG, "Doses: " + plan.arm.size() + " alarms given, " + plan.cancel.size() + " taken back, " + plan.record.length() + " held, "
                           + (exact(context) ? "on time." : "inexact (no \"Alarms & reminders\")."));
    }

    /**
     * The alarms given again from the record: Android forgets them when it
     * restarts (DoseBootReceiver). A dose whose time went by rings at once:
     * Rust says whether it is still to remind.
     */
    static synchronized void restore(Context context, String why)
    {
        FileLock held = null;
        try {
            held = lockRecord(context);
            JSONArray doses = record(context);
            schedule(context, doses);
            Log.i(TAG, "Doses: " + doses.length() + " alarms given again (" + why + ").");
        } catch (IOException e) {
            Log.e(TAG, "Doses: the alarms' record could not be held; none given again. " + Plain.kind(e));
        } finally {
            release(held);
        }
    }

    /**
     * Android shows the doses' notices again (DoseBootReceiver, and Android's
     * question answered: android/main.cpp): the doses it refused ring now,
     * once each, and Rust decides them anew. None refused: nothing.
     */
    static synchronized void allowed(Context context)
    {
        if (!notificationsAllowed(context))
            return;
        FileLock held = null;
        try {
            held = lockRecord(context);
            JSONArray doses = record(context);
            Set<String> freed = Plan.allowedIn(doses, System.currentTimeMillis());
            if (freed.isEmpty())
                return;
            for (int i = 0; i < doses.length(); i++) {
                JSONObject dose = doses.optJSONObject(i);
                if (freed.contains(key(dose)))
                    alarm(context, key(dose), dose.optLong("at"), dose.optString("title"));
            }
            keepRecord(context, doses);
            Log.i(TAG, "Doses: notices allowed again, " + freed.size() + " asked about now.");
        } catch (IOException e) {
            Log.e(TAG, "Doses: the alarms' record could not be held; those refused wait for their next look. " + Plain.kind(e));
        } finally {
            release(held);
        }
    }

    /**
     * A dose asked about again at `at`, Rust waiting for news from your other
     * devices, or for your waking; `refused`, for Android to show its notices:
     * allowed since Rust looked, at once.
     */
    static synchronized void again(Context context, String key, long at, String name, boolean refused)
    {
        if (refused && notificationsAllowed(context)) {
            at = System.currentTimeMillis();
            refused = false;
        }
        alarm(context, key, at, name);
        FileLock held = null;
        try {
            held = lockRecord(context);
            JSONArray kept = Plan.againIn(record(context), key, at, name);
            keepRecord(context, refused ? Plan.refusedIn(kept, key) : kept);
        } catch (IOException e) {
            Log.e(TAG, "Doses: the alarms' record could not be held; the alarm is given all the same. " + Plain.kind(e));
        } finally {
            release(held);
        }
    }

    /** A dose's alarm rang (DoseReceiver, at its broadcast): noted in the record, under its lock (`RANG`). */
    static synchronized void rang(Context context, String key)
    {
        FileLock held = null;
        try {
            held = lockRecord(context);
            keepRecord(context, Plan.rangIn(record(context), key, System.currentTimeMillis(), android.os.Process.myPid(), boot(context)));
        } catch (IOException e) {
            Log.e(TAG, "Doses: the alarms' record could not be held; its ring not noted. " + Plain.kind(e));
        } finally {
            release(held);
        }
    }

    /** A dose's decision ended without a reminder shown (DoseReceiver): noted in the record, under its lock (`DECIDED`). */
    static synchronized void ended(Context context, String key)
    {
        FileLock held = null;
        try {
            held = lockRecord(context);
            keepRecord(context, Plan.decidedIn(record(context), key));
        } catch (IOException e) {
            Log.e(TAG, "Doses: the alarms' record could not be held; the end of a decision not noted. " + Plain.kind(e));
        } finally {
            release(held);
        }
    }

    /** This boot of the phone (Android's own count of them; -1 when it gives none). */
    static int boot(Context context)
    {
        return Settings.Global.getInt(context.getContentResolver(), Settings.Global.BOOT_COUNT, -1);
    }

    /**
     * Whether a process of Sioul's that decides a dose is there still: in this
     * boot, this process or one Android lists as Sioul's running. Not known
     * (no list): this process alone, so that a dose whose decider may be gone
     * rings again rather than never.
     */
    static boolean alive(Context context, int pid, int boot)
    {
        if (boot != boot(context) || pid <= 0)
            return false;
        if (pid == android.os.Process.myPid())
            return true;
        try {
            java.util.List<ActivityManager.RunningAppProcessInfo> running = context.getSystemService(ActivityManager.class).getRunningAppProcesses();
            if (running != null)
                for (ActivityManager.RunningAppProcessInfo process : running)
                    if (process.pid == pid)
                        return true;
        } catch (RuntimeException e) {
            Log.w(TAG, "Doses: Sioul's processes could not be listed. " + Plain.kind(e));
        }
        return false;
    }

    /** Whether a dose's reminder (or its fallback) is in the shade now. */
    static boolean showing(Context context, String key)
    {
        return shown(context, key) != null;
    }

    /** Whether what the shade shows of a dose is the reminder to check in Sioul ({@link #fallback}). */
    private static boolean fallbackShowing(Context context, String key)
    {
        Notification shown = shown(context, key);
        return shown != null && shown.extras != null && shown.extras.getBoolean(FALLBACK);
    }

    /** A dose's notification in the shade now; null when none, or when the shade does not read. */
    private static Notification shown(Context context, String key)
    {
        try {
            for (android.service.notification.StatusBarNotification shown : context.getSystemService(NotificationManager.class).getActiveNotifications())
                if (key.equals(shown.getTag()) && shown.getId() == REMINDER)
                    return shown.getNotification();
        } catch (RuntimeException e) {
            Log.w(TAG, "Doses: the shade could not be read. " + Plain.kind(e));
        }
        return null;
    }

    /** A dose reminded: out of the record, not to ring again after a restart. */
    static synchronized void reminded(Context context, String key)
    {
        FileLock held = null;
        try {
            held = lockRecord(context);
            keepRecord(context, Plan.remindedIn(record(context), key));
        } catch (IOException e) {
            Log.e(TAG, "Doses: the alarms' record could not be held. " + Plain.kind(e));
        } finally {
            release(held);
        }
    }

    /**
     * What Android is to hold of the doses' alarms, decided without Android
     * (checked on the JVM, android/jvm-checks/DoseAlarmsCheck.java): from
     * what it holds (`kept`, the record), what Rust lists (`doses`), `now`,
     * and whether this process armed them since it began. Each listed dose:
     * kept as it is when the record holds it at that time; at a later time
     * its receiver asked (`AGAIN`: sleep, a pause), kept at that time, never
     * cancelled by a list made from its dose's own time (the check of
     * 1b6795e, M6); new or moved, armed; past by more than `GRACE_MS` and
     * never armed, left alone, unless Rust tags it as the dose that replaced
     * one whose reminder was taken away as gone (`REPLACES`): armed once, at
     * once, and kept at that time. A dose no longer listed (marked, gone,
     * half a day past, reminded and not to remind again): cancelled; its
     * reminder to check in Sioul said for nothing (`gone`), unless its
     * decision still runs (reminded a moment before its reminder shows: the
     * decision replaces that notice or takes it away), it is only half a
     * day past, not answered (that notice ends by itself), or it went with the
     * phone's earlier zone (`ZONED`). A dose reminded
     * that Rust still lists, to remind again until it is answered,
     * comes with the time of its next repeat as its time (`"repeat": true`),
     * its key still its dose's own time: by the rules above it is armed
     * there, never armed before or more than `GRACE_MS` past its own time,
     * since the time judged is the repeat's; kept later where its receiver
     * asked (waking). One rule reads the tag: a repeat's alarm whose time
     * passed and that has not rung yet (Android delivers an inexact one up
     * to an hour late) keeps its time when Rust lists the slot after it,
     * for that hour (`LATE_MS`; this process's first hand, `GRACE_MS`):
     * moved on at each slot, it might never ring. This process's first hand arms again
     * every one still to come or due within `GRACE_MS` (a force stop forgets
     * Android's alarms), but one whose alarm rang (`RANG`), whose decision may
     * still be running (the A4 check, #0 and #22). One Android refused to show
     * (`REFUSED`) is asked again later like any other, until Android shows
     * the doses' notices again: then at once (`allowedIn`, `armAlso`).
     */
    static final class Plan
    {
        final JSONArray record = new JSONArray();
        final List<JSONObject> arm = new ArrayList<>();
        final List<String> cancel = new ArrayList<>();
        final List<String> gone = new ArrayList<>();

        static Plan of(JSONArray kept, JSONArray doses, long now, boolean armedHere, Deciders deciders)
        {
            Plan plan = new Plan();
            Map<String, JSONObject> before = new HashMap<>();
            for (int i = 0; i < kept.length(); i++) {
                JSONObject dose = kept.optJSONObject(i);
                if (!key(dose).isEmpty())
                    before.put(key(dose), dose);
            }
            Set<String> listed = new HashSet<>();
            Set<String> zoned = new HashSet<>();
            for (int i = 0; i < doses.length(); i++) {
                JSONObject dose = doses.optJSONObject(i);
                String key = key(dose);
                long at = dose == null ? 0 : dose.optLong("at");
                if (dose != null && dose.optBoolean(ZONED)) {
                    zoned.add(key);
                    continue;
                }
                if (key.isEmpty() || at <= 0 || !listed.add(key))
                    continue;
                JSONObject was = before.get(key);
                long when = at;
                boolean again = false;
                boolean replaces = !dose.optString(REPLACES).isEmpty();
                if (was != null && was.optBoolean(AGAIN) && was.optLong("at") > at) {
                    when = was.optLong("at");
                    again = true;
                } else if (replaces && at < now - GRACE_MS) {
                    // Past the half hour, replacing a dose whose reminder went: once, at once.
                    when = was != null && was.optBoolean(REPLACES) ? was.optLong("at") : now;
                } else if (was != null && dose.optBoolean(REPEAT) && was.optLong(RANG) == 0 && was.optLong("at") < at && was.optLong("at") <= now
                    && was.optLong("at") >= now - (armedHere ? LATE_MS : GRACE_MS)) {
                    // Armed and not rung yet: Android is late with it, and rings it before another.
                    when = was.optLong("at");
                    again = was.optBoolean(AGAIN);
                }
                if (was == null && when < now - GRACE_MS)
                    continue;
                long rangAt = was != null && was.optLong("at") == when ? was.optLong(RANG) : 0;
                // Rung, its deciding process there still: decided still, however long; gone: its decision died.
                boolean deciding = rangAt > 0 && deciders.alive(was.optInt(RANG_BY, -1), was.optInt(RANG_BOOT, -1));
                boolean died = rangAt > 0 && !deciding;
                JSONObject entry = new JSONObject();
                put(entry, "key", key);
                put(entry, "at", when);
                put(entry, "title", dose.optString("title"));
                if (again)
                    put(entry, AGAIN, true);
                if (again && was.optBoolean(REFUSED))
                    put(entry, REFUSED, true);
                if (replaces && when != at)
                    put(entry, REPLACES, true);
                if (deciding) {
                    put(entry, RANG, rangAt);
                    put(entry, RANG_BY, was.optInt(RANG_BY, -1));
                    put(entry, RANG_BOOT, was.optInt(RANG_BOOT, -1));
                    if (was.optBoolean(DECIDED))
                        put(entry, DECIDED, true);
                }
                plan.record.put(entry);
                // A process's first hand arms again what is to come and what
                // is due within GRACE_MS, which Rust decides when it rings: a
                // force stop at 07:55, a dose at 08:00, Sioul opened at 08:10
                // rings it at once (the chain check of e3505f7, low 24); never
                // one that rang while its deciding process is there, its
                // decision running still; one whose decider is gone, at any hand.
                if (was == null || was.optLong("at") != when || (when >= now - GRACE_MS && (died || (!armedHere && !deciding))))
                    plan.arm.add(entry);
            }
            for (Map.Entry<String, JSONObject> held : before.entrySet()) {
                String key = held.getKey();
                JSONObject was = held.getValue();
                if (listed.contains(key))
                    continue;
                plan.cancel.add(key);
                boolean deciding = was.optLong(RANG) > 0 && !was.optBoolean(DECIDED) && deciders.alive(was.optInt(RANG_BY, -1), was.optInt(RANG_BOOT, -1));
                if (!deciding && !zoned.contains(key) && now - due(key, now) < WAITS_MS)
                    plan.gone.add(key);
            }
            return plan;
        }

        /** The doses `freed` (`allowedIn`) still listed armed too, at the time the record now gives them. */
        void armAlso(Set<String> freed)
        {
            for (int i = 0; i < record.length(); i++) {
                JSONObject dose = record.optJSONObject(i);
                if (freed.contains(key(dose)) && !arm.contains(dose))
                    arm.add(dose);
            }
        }

        /**
         * The doses of `kept` that Android refused to show, its notices
         * allowed at `now`: set to ring now, and given, by their keys. Of several
         * doses of one medicine the latest alone; the others a minute on, once it
         * is told: Rust then leaves them, so that two notices of one medicine
         * never stand side by side.
         */
        static Set<String> allowedIn(JSONArray kept, long now)
        {
            Map<String, Long> latest = new HashMap<>();
            for (int i = 0; i < kept.length(); i++) {
                JSONObject dose = kept.optJSONObject(i);
                if (dose != null && dose.optBoolean(REFUSED))
                    latest.merge(medicine(key(dose)), due(key(dose), 0), Math::max);
            }
            Set<String> freed = new HashSet<>();
            for (int i = 0; i < kept.length(); i++) {
                JSONObject dose = kept.optJSONObject(i);
                if (dose == null || !dose.optBoolean(REFUSED))
                    continue;
                boolean last = due(key(dose), 0) == latest.get(medicine(key(dose)));
                put(dose, "at", last ? now : now + 60_000L);
                dose.remove(REFUSED);
                freed.add(key(dose));
            }
            return freed;
        }

        /** The record with a dose asked again noted as refused by Android (`REFUSED`). */
        static JSONArray refusedIn(JSONArray kept, String key)
        {
            for (int i = 0; i < kept.length(); i++)
                if (key.equals(key(kept.optJSONObject(i))))
                    put(kept.optJSONObject(i), REFUSED, true);
            return kept;
        }

        /** The record without a dose whose reminder was shown: not to ring again after a restart, unless asked again (`againIn`). */
        static JSONArray remindedIn(JSONArray kept, String key)
        {
            JSONArray out = new JSONArray();
            for (int i = 0; i < kept.length(); i++)
                if (!key.equals(key(kept.optJSONObject(i))))
                    out.put(kept.opt(i));
            return out;
        }

        /** The record with a dose's alarm noted as rung at `now`, decided by the process `pid` in the boot `boot` (`RANG`). */
        static JSONArray rangIn(JSONArray kept, String key, long now, int pid, int boot)
        {
            JSONArray out = new JSONArray();
            for (int i = 0; i < kept.length(); i++) {
                JSONObject dose = kept.optJSONObject(i);
                if (dose != null && key.equals(key(dose))) {
                    put(dose, RANG, now);
                    put(dose, RANG_BY, pid);
                    put(dose, RANG_BOOT, boot);
                    dose.remove(DECIDED);
                    dose.remove(REFUSED);
                }
                if (dose != null)
                    out.put(dose);
            }
            return out;
        }

        /** The record with the decision of a dose that rang noted as ended (`DECIDED`). */
        static JSONArray decidedIn(JSONArray kept, String key)
        {
            JSONArray out = new JSONArray();
            for (int i = 0; i < kept.length(); i++) {
                JSONObject dose = kept.optJSONObject(i);
                if (dose != null && key.equals(key(dose)) && dose.optLong(RANG) > 0)
                    put(dose, DECIDED, true);
                if (dose != null)
                    out.put(dose);
            }
            return out;
        }

        /** The record with a dose asked again at `at` (`AGAIN`), its entry made when it had none. */
        static JSONArray againIn(JSONArray kept, String key, long at, String name)
        {
            JSONArray out = new JSONArray();
            boolean found = false;
            for (int i = 0; i < kept.length(); i++) {
                JSONObject dose = kept.optJSONObject(i);
                if (dose != null && key.equals(key(dose))) {
                    put(dose, "at", at);
                    put(dose, AGAIN, true);
                    dose.remove(RANG);
                    dose.remove(RANG_BY);
                    dose.remove(RANG_BOOT);
                    dose.remove(DECIDED);
                    dose.remove(REFUSED);
                    found = true;
                }
                if (dose != null)
                    out.put(dose);
            }
            if (!found) {
                JSONObject dose = new JSONObject();
                put(dose, "key", key);
                put(dose, "at", at);
                put(dose, "title", name);
                put(dose, AGAIN, true);
                out.put(dose);
            }
            return out;
        }
    }

    /**
     * Whether the alarms ring on time: "Alarms &amp; reminders" allowed, which
     * Android 12 lets you take back and gives from Android 13 (USE_EXACT_ALARM).
     */
    static boolean exact(Context context)
    {
        return Build.VERSION.SDK_INT < Build.VERSION_CODES.S || context.getSystemService(AlarmManager.class).canScheduleExactAlarms();
    }

    private static void schedule(Context context, JSONArray doses)
    {
        for (int i = 0; i < doses.length(); i++) {
            JSONObject dose = doses.optJSONObject(i);
            String key = key(dose);
            long at = dose == null ? 0 : dose.optLong("at");
            if (!key.isEmpty() && at > 0)
                alarm(context, key, at, dose.optString("title"));
        }
    }

    /**
     * A dose's alarm, at its time even while the phone sleeps (Doze). Not
     * Android's alarm clock (setAlarmClock): it would show an alarm in the
     * status bar for good, a dose always coming within two days, and put the
     * doses before your own alarm on the lock screen. Without "Alarms &amp;
     * reminders", as close as Android allows: up to an hour late.
     */
    private static void alarm(Context context, String key, long at, String name)
    {
        AlarmManager alarms = context.getSystemService(AlarmManager.class);
        PendingIntent ring = PendingIntent.getBroadcast(context, key.hashCode(), alarmIntent(context, key).putExtra(NAME, name),
                                                        PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        try {
            if (exact(context)) {
                alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, ring);
                return;
            }
        } catch (SecurityException e) {
            // Taken back between the question and the alarm.
        }
        alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, ring);
    }

    private static void cancel(Context context, String key)
    {
        PendingIntent ring = PendingIntent.getBroadcast(context, key.hashCode(), alarmIntent(context, key),
                                                        PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_NO_CREATE);
        if (ring != null) {
            context.getSystemService(AlarmManager.class).cancel(ring);
            ring.cancel();
        }
    }

    private static Intent alarmIntent(Context context, String key)
    {
        return new Intent(context, DoseReceiver.class).setAction(ALARM).setData(address(key));
    }

    /** A dose's intents differ by their address, its key: one alarm per dose, whatever the keys' hashes. */
    static Uri address(String key)
    {
        return Uri.fromParts(SCHEME, key, null);
    }

    /** The dose an intent is about; "" when none. */
    static String key(Intent intent)
    {
        Uri address = intent == null ? null : intent.getData();
        if (address == null || !SCHEME.equals(address.getScheme()))
            return "";
        String key = address.getSchemeSpecificPart();
        return key == null ? "" : key;
    }

    private static String key(JSONObject dose)
    {
        return dose == null ? "" : dose.optString("key");
    }

    /** The medicine of a dose: its key's first part. */
    private static String medicine(String key)
    {
        return key.substring(0, Math.max(0, key.lastIndexOf('@')));
    }

    /** When a dose fell due (Unix milliseconds): the last part of its key, in seconds; `unsaid` when it says none. */
    private static long due(String key, long unsaid)
    {
        try {
            return Long.parseLong(key.substring(key.lastIndexOf('@') + 1)) * 1000L;
        } catch (NumberFormatException e) {
            return unsaid;
        }
    }

    private static void put(JSONObject dose, String name, Object value)
    {
        try {
            dose.put(name, value);
        } catch (JSONException e) {
            // Only for a name that is null or a number that is not one.
        }
    }

    // ---------------------------------------------------------------- the list kept

    private static SharedPreferences kept(Context context)
    {
        return context.getSharedPreferences(KEPT, Context.MODE_PRIVATE);
    }

    /** The record's lock, taken by every process of Sioul before it reads or writes the record. */
    private static FileLock lockRecord(Context context) throws IOException
    {
        RandomAccessFile file = new RandomAccessFile(new File(context.getFilesDir(), RECORD_LOCK), "rw");
        try {
            return file.getChannel().lock();
        } catch (IOException | RuntimeException e) {
            file.close();
            throw e;
        }
    }

    private static void release(FileLock held)
    {
        if (held == null)
            return;
        try {
            held.release();
            held.channel().close();
        } catch (IOException e) {
            // Closed with its process at the latest.
        }
    }

    /**
     * The record, read fresh (its lock held); none yet: the list a Sioul up
     * to 26 October 2026 kept in its preferences, once.
     */
    private static JSONArray record(Context context)
    {
        File file = new File(context.getFilesDir(), RECORD);
        try {
            if (file.exists())
                return new JSONArray(new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8));
            return new JSONArray(kept(context).getString(LIST, "[]"));
        } catch (IOException | JSONException e) {
            Log.w(TAG, "Doses: the alarms' record does not read; taken as none, every dose armed again. " + Plain.kind(e));
            return new JSONArray();
        }
    }

    /** The record written whole beside its place, then moved in (its lock held); the old list let go. */
    private static void keepRecord(Context context, JSONArray doses) throws IOException
    {
        File file = new File(context.getFilesDir(), RECORD);
        File beside = new File(context.getFilesDir(), RECORD + ".new");
        try (FileOutputStream out = new FileOutputStream(beside)) {
            out.write(doses.toString().getBytes(StandardCharsets.UTF_8));
            out.getFD().sync();
        }
        if (!beside.renameTo(file))
            throw new IOException("the alarms' record could not take its place");
        if (kept(context).contains(LIST))
            kept(context).edit().remove(LIST).apply();
    }

    /** A tapped reminder's dose, kept until Sioul takes it (DoseOpener). */
    static synchronized void opened(Context context, String key)
    {
        kept(context).edit().putString(OPENED, key).apply();
    }

    /** The dose of a tapped reminder, once; null when there is none (android/main.cpp, for Rust). */
    static synchronized String takeOpened(Context context)
    {
        SharedPreferences kept = kept(context);
        String key = kept.getString(OPENED, null);
        if (key != null) {
            kept.edit().remove(OPENED).apply();
            Log.i(TAG, "Doses: a tapped reminder's dose handed to Sioul.");
        }
        return key;
    }

    // ---------------------------------------------------------------- the reminders

    /**
     * The "Doses" channel: Android's default importance (its sound, no banner
     * over what you do), yours to change in Android's settings.
     */
    static void channel(Context context)
    {
        context.getSystemService(NotificationManager.class).createNotificationChannel(
            Channels.quiet(CHANNEL, "Doses", NotificationManager.IMPORTANCE_DEFAULT));
    }

    /**
     * Whether reminders can show: Sioul's notifications on (from Android 13,
     * your yes), and the channel a dose goes to now ("Doses", or the pauses' own).
     */
    static boolean notificationsAllowed(Context context)
    {
        NotificationManager notifications = context.getSystemService(NotificationManager.class);
        if (!notifications.areNotificationsEnabled())
            return false;
        NotificationChannel doses = notifications.getNotificationChannel(PauseMode.dosesChannelNow(context));
        return doses == null || doses.getImportance() != NotificationManager.IMPORTANCE_NONE;
    }

    /** Whether Android refuses the doses' notices while a dose still waits: one Rust says nothing of is then asked about again. */
    static boolean refusedWhileWaiting(Context context, String key)
    {
        long now = System.currentTimeMillis();
        return now - due(key, 0) < WAITS_MS && !notificationsAllowed(context);
    }

    /**
     * Whether a reminder sounds again over the one its dose shows: a repeat
     * (Rust's `"repeat"`, a dose reminded and still not answered), never the
     * first reminder, and not a repeat that replaces the reminder to check in
     * Sioul its own broadcast put up a moment before, which sounded.
     */
    static boolean soundsAgain(boolean repeat, boolean fellBack)
    {
        return repeat && !fellBack;
    }

    /**
     * Rust's reminder, as Rust said it, with "Taken"; a tap opens Sioul on the
     * dose's question. `again`: it sounds even over the dose's reminder still
     * shown ({@link #soundsAgain}), which it replaces, as every reminder of a
     * dose does: one tag and one number per dose, never two in the shade.
     * `ends`: when the dose no longer waits (Unix milliseconds; 0, not said).
     * `most`: how long its sound may wait (ms). Gives the sound still to make,
     * its notice shown meanwhile; null when there is none ({@link #sounding}).
     */
    static Sound remind(Context context, String key, String title, String body, String name, String taken, boolean again, long ends, long most)
    {
        // A notice of the dose that waits for its turn to sound: this one sounds in its place.
        again = again || settled(key);
        Intent press = new Intent(context, DoseReceiver.class).setAction(TAKEN).setData(address(key))
                           .putExtra(NAME, name).putExtra(TITLE, title).putExtra(BODY, body).putExtra(ENDS, ends);
        PendingIntent button = PendingIntent.getBroadcast(context, key.hashCode(), press,
                                                          PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        Notification.Action action = new Notification.Action.Builder(
            Icon.createWithResource(context, R.drawable.sioul_notification),
            taken == null || taken.isEmpty() ? words(TAKEN_WORD) : taken, button).build();
        return sounding(context, key, reminder(context, key, title, body).setOnlyAlertOnce(!again).setTimeoutAfter(lasts(ends, System.currentTimeMillis())).addAction(action),
                        again || !showing(context, key), most);
    }

    /**
     * "Taken" recorded: the reminder becomes a quiet line, "Taken at 08:03",
     * for half a day. Nothing waits for it: the one notice of a dose a tap takes away.
     * Silent, whatever its channel, posted over the reminder or anew once that
     * was taken away: a child of a group whose summary alone may alert (what
     * androidx's setSilent does). A reminder has no group: each one alerts.
     */
    static void confirm(Context context, String key, String title, String line)
    {
        show(context, key, silent(reminder(context, key, title, line).setAutoCancel(true).setTimeoutAfter(CONFIRMED_MS)));
    }

    /**
     * "Taken" more than half an hour late: when, asked in Sioul, which a tap
     * opens. Android opens no window from a button's broadcast (Android 12).
     * It stays until that is said, or the dose no longer waits (`ends`).
     */
    static void askWhen(Context context, String key, String title, String line, long ends)
    {
        show(context, key, reminder(context, key, title, line == null || line.isEmpty() ? words(LATE_WORDS) : line)
                               .setTimeoutAfter(lasts(ends, System.currentTimeMillis())));
    }

    /**
     * No answer from Rust, or none in time: never silence, never a claim. A
     * dose to check in Sioul, as Rust says it then ("dose-alarm-fallback").
     * Gives the sound still to make within `most` ms, as {@link #remind}.
     */
    static Sound fallback(Context context, String key, long most)
    {
        Bundle said = new Bundle();
        said.putBoolean(FALLBACK, true);
        return sounding(context, key, reminder(context, key, "Sioul", words(FALLBACK_WORDS)).addExtras(said).setTimeoutAfter(lasts(0, System.currentTimeMillis())),
                        !showing(context, key), most);
    }

    /**
     * How long a dose's notice shown at `now` may stay: until its dose no
     * longer waits, `ends` as Rust says it, else twelve hours from now, never
     * from the dose's time: sleep may have held it that long. Android takes it
     * away then, Sioul running or not. Half an hour at least, for one shown at
     * the very end.
     */
    static long lasts(long ends, long now)
    {
        if (ends <= 0)
            ends = now + WAITS_MS;
        return Math.max(Math.min(ends - now, 4 * WAITS_MS), GRACE_MS);
    }

    /** A dose's reminder taken away: marked meanwhile, or said for nothing. */
    static void dismiss(Context context, String key)
    {
        synchronized (WAITING) {
            WAITING.remove(key);
            context.getSystemService(NotificationManager.class).cancel(key, REMINDER);
        }
    }

    /**
     * A dose's notice, which stays at a tap: it goes once its dose is
     * answered (Rust, {@link #dismiss}), no longer waits ({@link #lasts}) or
     * is swiped away. Without a group: Android folds several of them under a
     * summary of its own, which a tap takes away, its children with it, only
     * when a tap takes away every one of them; a summary of Sioul's would
     * have to follow each of them for as long as it stays.
     */
    private static Notification.Builder reminder(Context context, String key, String title, String text)
    {
        // Sioul's window opened by DoseOpener, never with the dose in its own intent.
        PendingIntent open = PendingIntent.getActivity(context, key.hashCode(),
                                                       new Intent(context, DoseOpener.class).setData(address(key)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                                                       PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        // During a pause that lets doses through, their own channel, which
        // passes the pause's do-not-disturb (PauseMode); "Doses" otherwise.
        return new Notification.Builder(context, PauseMode.dosesChannelNow(context))
            .setSmallIcon(R.drawable.sioul_notification)
            .setColor(context.getColor(R.color.sioul_green))
            .setContentTitle(title)
            .setContentText(text)
            .setStyle(new Notification.BigTextStyle().bigText(text))
            .setCategory(Notification.CATEGORY_REMINDER)
            .setContentIntent(open)
            .setAutoCancel(false)
            // Replaced (by "Taken", by Rust's answer after the fallback): no second sound; a repeat's alone (`remind`).
            .setOnlyAlertOnce(true);
    }

    private static void show(Context context, String key, Notification.Builder reminder)
    {
        channel(context);
        synchronized (WAITING) {
            WAITING.remove(key);
            context.getSystemService(NotificationManager.class).notify(key, REMINDER, reminder.build());
        }
    }

    /** A notice that makes no sound, whatever its channel: a child of a group whose summary alone may alert, and there is none. */
    private static Notification.Builder silent(Notification.Builder reminder)
    {
        return reminder.setGroup(SAID).setGroupAlertBehavior(Notification.GROUP_ALERT_SUMMARY);
    }

    // ---------------------------------------------------------------- the sounds, one after the other

    /**
     * When the doses' notices sound: Android keeps silent an app's notice
     * that comes within a second of its last one that sounded, so that of two
     * doses due together one alone was heard. The first sounds at once, each other
     * `GAP_MS` after the one before (checked on the JVM).
     */
    static final class Spacing
    {
        static final long GAP_MS = 1_500;
        /** A turn that comes waits this long at least: its notice, shown silently first, is in the shade by then. */
        static final long SETTLE_MS = 300;

        private long last = Long.MIN_VALUE / 2;

        /** How long a notice ready at `now` waits for its turn, `most` at most; 0: it sounds at once. */
        synchronized long turn(long now, long most)
        {
            long wait = last + GAP_MS - now;
            wait = wait <= 0 || most < SETTLE_MS ? 0 : Math.min(Math.max(wait, SETTLE_MS), most);
            last = Math.max(last, now + wait);
            return wait;
        }
    }

    private static final Spacing SPACING = new Spacing();
    /** The notices shown silently that wait for their turn to sound, by their dose's key; the shade is changed under its lock. */
    private static final Map<String, Notification.Builder> WAITING = new HashMap<>();

    /** The sound of a notice shown silently already, still to make. */
    static final class Sound
    {
        private final Context context;
        private final String key;
        private final Notification.Builder reminder;
        private final long wait;

        private Sound(Context context, String key, Notification.Builder reminder, long wait)
        {
            this.context = context;
            this.key = key;
            this.reminder = reminder;
            this.wait = wait;
        }

        /**
         * Waited for, then the notice posted again over itself with its sound;
         * never once its dose was answered, or the notice replaced or swiped
         * away meanwhile. Never on Android's main thread.
         */
        void make()
        {
            try {
                Thread.sleep(wait);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
            synchronized (WAITING) {
                if (WAITING.get(key) == reminder && showing(context, key))
                    show(context, key, reminder.setGroup(null).setGroupAlertBehavior(Notification.GROUP_ALERT_ALL).setOnlyAlertOnce(false));
            }
        }
    }

    /**
     * A notice shown now. One that `sounds` and comes too soon after another
     * is shown silently first, so that nothing is lost if this process ends, and
     * its sound given to make ({@link Sound#make}), within `most` ms.
     */
    private static Sound sounding(Context context, String key, Notification.Builder reminder, boolean sounds, long most)
    {
        long wait = sounds ? SPACING.turn(SystemClock.elapsedRealtime(), most) : 0;
        if (wait == 0) {
            show(context, key, reminder);
            return null;
        }
        synchronized (WAITING) {
            show(context, key, silent(reminder));
            WAITING.put(key, reminder);
        }
        return new Sound(context, key, reminder, wait);
    }

    /** A dose's notice no longer waits to sound (its button pressed, or another takes its place); whether it did. */
    static boolean settled(String key)
    {
        synchronized (WAITING) {
            return WAITING.remove(key) != null;
        }
    }

    // ---------------------------------------------------------------- the words said here

    private static final int TAKEN_WORD = 0;
    private static final int LATE_WORDS = 1;
    private static final int FALLBACK_WORDS = 2;
    private static final String[][] WORDS = {
        { "Taken", "Pris" },
        { "Taken late: tap to say when.", "Pris en retard : touchez pour dire à quelle heure." },
        { "A dose is due: open Sioul to check it.", "Un médicament est prévu : ouvrez Sioul pour vérifier." },
    };

    /**
     * The few words said here, in Sioul's two languages (crates/sioul-core/
     * locales), by the phone's language as Sioul takes it (android/main.cpp);
     * all the others are Rust's.
     */
    private static String words(int which)
    {
        return WORDS[which]["fr".equals(Locale.getDefault().getLanguage()) ? 1 : 0];
    }
}
