// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.Manifest;
import android.app.AlarmManager;
import android.app.KeyguardManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Person;
import android.companion.AssociationInfo;
import android.companion.CompanionDeviceManager;
import android.content.ActivityNotFoundException;
import android.content.BroadcastReceiver;
import android.content.ComponentName;
import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.SharedPreferences;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.pm.ShortcutInfo;
import android.content.res.Resources;
import android.database.ContentObserver;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.os.PowerManager;
import android.os.SystemClock;
import android.os.Parcelable;
import android.os.Process;
import android.provider.ContactsContract;
import android.provider.Settings;
import android.provider.Telephony;
import android.service.notification.NotificationListenerService;
import android.service.notification.StatusBarNotification;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.atomic.AtomicReference;

/**
 * Other apps' notifications held until their time (docs/android.md,
 * "Notifications from other apps"; crates/sioul-app/src/appnotes.rs, which
 * decides; crates/sioul-core/src/appnotes.rs, how).
 *
 * Android's notification listener, bound by the system once the person gives
 * Sioul "Notification access", in a process of its own (":listener"): Qt's
 * window ends its whole process as it closes (System.exit in
 * QtActivityBase.onDestroy), which would unbind the listener at each close,
 * and the background service's process (":steps") runs only when its own
 * setting is on and does long work a notification must not wait for. Here,
 * Sioul's library without Qt's window ({@link DoseAlarms#load}), as for the doses.
 *
 * For each notification of another app: what Android says of it, its words
 * included, handed to Rust in memory on a thread of its own; Rust answers how
 * long it waits, and Android holds it that long (snoozeNotification): it
 * comes back whole, with its own tap and actions. Whether its return rings
 * is Android's (docs/research/android-holding.md, 1): as a new notification,
 * ringing as its channel says, on Android 10 and from 13 QPR1 on; silent on
 * 11, 12, 12L and the first release of 13. Android keeps what it holds in
 * memory only: a restart of the phone loses it, unless its app posts it
 * again. On Android 9 and 10 a held notification keeps its first time
 * (holding it again does nothing there). From Android 15, each hold within
 * five seconds of the posting notes OP_RAPID_CLEAR_NOTIFICATIONS_BY_LISTENER
 * against Sioul. Nothing is ever cancelled, kept or logged; of a conversation, only
 * where its page is in Android (its app, shortcut and channel, a week), for
 * the Other apps tab to open it. Nothing is answered or marked as read but
 * what you ask from a computer, once, through the notification's own Reply
 * or Mark as read ({@link #answer}).
 * Never asked about: Sioul's own, ongoing ones (a call, music, a download),
 * those that cannot be cleared.
 *
 * What is held is worked out again (`review`) when something changes that
 * moves its time: a pause ends, the switch of do-not-disturb, the hours, the
 * choices. Sioul's files are watched for that.
 *
 * What comes back without a sound (an automaton's, gathered; one held for
 * good; what a release you asked lets through) is brought back by Sioul
 * itself, in a quiet window ({@link QuietWindow}), where a held
 * notification's return rings (Android 9 and 10, and 13 from its first
 * quarterly release on): held a few minutes past its time, Android's own
 * timer the safety net, then, from Sioul's own exact alarm alone
 * ({@link Asked}), released under Android's hint that silences
 * notifications, a few seconds at most, the phone kept awake meanwhile,
 * moved past any of Sioul's own reminders and doses read again right
 * before. A person's message comes back so on every version (held apps
 * phase 1, B2; on 11 to 13.0, where every return is silent already, in a
 * window without the hint), and Sioul tells the batch once, with a notice
 * of its own that rings once the window closed (HeldNotices).
 *
 * While anything that will come back is held, one line of Sioul's own in
 * the shade says so, with Show now (B1, HeldNotices); at the first binding
 * after the phone started, what Android lost of what Sioul held is said
 * once (B3).
 *
 * Linked to one of your devices (a companion-device association, asked once
 * by {@link Companion}), Sioul also makes the channels of the apps it
 * gathers silent itself, and gives each back ({@link ChannelSilence}; Rust's
 * appnotes::channels_plan decides which): neither their arrival nor their
 * return rings. Without the link, the Settings tab guides you to each
 * channel's page in Android instead.
 *
 * Replies from your computers (Replies.java; crates/sioul-app/src/replies.rs):
 * what each relayed notification offers (a Reply, a Mark as read) is said to
 * Rust with it, and its going when Android takes it away; what the
 * background step hands over in Sioul's private replies folder is sent here,
 * the listener alone holding the notifications, each once ({@link #answer}).
 */
public final class AppNotes extends NotificationListenerService
{
    /** The log's tag, the doses' own: `adb logcat -s sioul` shows both. */
    static final String TAG = DoseAlarms.TAG;
    /** Android's words in a notification it redacted for an untrusted listener (Android 15). */
    private static final String REDACTED = "redacted_notification_message";
    /** A sound or vibration this recent was the notification's own, as it came. */
    private static final long ALERTED_MS = 15_000;
    /** Changes to Sioul's files settle this long before what is held is worked out again. */
    private static final long SETTLE_MS = 2_000;
    /** The files whose change may move what is held: the pause and free time, the
     *  switch of do-not-disturb and its people, a focus session, the hours and
     *  settings (who may reach you when among them), the lists of senders, the
     *  choices, Health's meals and nights, today's slots of time for you (which
     *  the window writes as it lays out the day). */
    private static final String[] WATCHED = {
        "quiet.toml", "do-not-disturb.toml", "dnd-people.toml", "running.toml", "config.toml", "app-notes.toml", "health.toml", "health-days.toml",
        "safe-senders.txt", "neutral-senders.txt", "restricted-senders.txt", "blocked-senders.txt", "slots.toml",
        // A conversation let through now from the card (Rust's appnotes.rs, `release_talk`).
        "app-notes-talks.toml",
    };

    /** Bound by Android, the access given: notifications are decided and held only then. */
    private static volatile boolean connected;
    /** The listener bound now, in this process: the quiet window's alarm and the link just made ({@link Asked}) reach it. */
    private static volatile AppNotes running;
    /** The quiet window's alarm, heard by {@link Asked} in the listener's process. */
    static final String RELEASE = "com.aurelienpierre.sioul.action.QUIET_RELEASE";
    /** A file of Sioul's that moves what is held was written by Rust ({@link #written}): its logical path as the extra "name". */
    static final String FILES = "com.aurelienpierre.sioul.action.FILES_WRITTEN";
    /** The link to one of your devices just made ({@link Companion}): the channels worked out at once. */
    static final String LINKED = "com.aurelienpierre.sioul.action.LINKED";
    /** The quiet window's end, by an alarm that counts sleep: the hint never outlives it. */
    static final String CLOSE = "com.aurelienpierre.sioul.action.QUIET_CLOSE";
    /** Show now, pressed on the line of what Sioul holds (HeldNotices): a release of this phone, then a review. */
    static final String SHOW = "com.aurelienpierre.sioul.action.HELD_SHOW";
    /** Sioul's doses' alarms, as DoseAlarms keeps them (its RECORD, read here, never written): no window on their times. */
    private static final String DOSE_RECORD = "dose-alarms.json";

    /** The quiet window and what it brings back (`QuietWindow`), made in onCreate. */
    private QuietWindow window;
    /** Android's main thread: the window's end never waits behind Rust on the worker. */
    private Handler main;
    /** The window's end on Android's main thread (one runnable, taken away as the window closes). */
    private final Runnable ended = () -> window.close();
    /** The phone kept awake while a window lasts, never longer than its end and a margin. */
    private PowerManager.WakeLock awake;
    /** The alarm's broadcast, held open while its window lasts. */
    private final AtomicReference<BroadcastReceiver.PendingResult> broadcast = new AtomicReference<>();

    /** The listener's own thread, made in onCreate, ended in onDestroy: nothing is decided on Android's main thread. */
    private HandlerThread thread;
    /** That thread's queue: each notification, each review and the files' watch go through it, one at a time. */
    private Handler worker;
    /** Each app's name as the phone shows it, by package, found once a process (`label`). */
    private final Map<String, String> labels = new HashMap<>();
    /**
     * Sioul's own notices of codes another app brought, by that app's
     * notification's key: their tag (taken away with it) and what each said
     * (one sound per code: the same notification posted again with the same
     * code says nothing more). On the worker.
     */
    private final Map<String, String[]> codeNotices = new HashMap<>();
    /** Android's words in a redacted notification, in the phone's language; read once (`redacted`). */
    private String redactedWords;
    /** The phone's default SMS app's package, "" for none (`smsApp`), and when it was last asked. */
    private String smsApp = "";
    private long smsAppAt;
    /** What is held worked out again after Sioul's files changed: one runnable, so that a burst of changes runs it once. */
    private final Runnable review = () -> review("files");
    /** What is due sent after the step wrote it: one runnable, so that a burst of changes runs it once. */
    private final Runnable answer = this::answer;
    /** The SMS app's notifications taken away after the step named them: one runnable for a burst of changes. */
    private final Runnable withdraw = this::withdraw;
    /** The line of what Sioul holds written again after a hold or a return: one runnable for a burst of them. */
    private final Runnable lineSoon = this::lineNow;
    /** A hold or a return settles this long before the line is written again (Android holds what it was asked by then). */
    private static final long LINE_SETTLE_MS = 1_000;
    /** The held texts looked at again at most this often while the phone is in use, but when a text arrives (`look`). */
    static final long LOOK_EVERY_MS = 60_000;
    /** A text written into the phone's store: its app updates its notification within this, then it is looked at (ms). */
    static final long LOOK_SETTLE_MS = 3_000;
    /** When the held texts were last looked at again (Unix ms; 0, never). On the worker. */
    private long lookedAt;
    /** The texting apps Sioul knows (Rust's `appnotes::SMS_APPS`), asked once (`textingApps`); null until then. */
    private Set<String> texting;
    /** The held texts looked at again once a text arrived: one runnable, so that a burst of them runs it once. */
    private final Runnable lookTexted = () -> look("texted", true);
    /** The phone's store of texts watched for a text arriving (`watch`), and the phone unlocked; null when not watched. */
    private ContentObserver textsArriving;
    private BroadcastReceiver unlocked;
    /** The line as last posted (HeldNotices), so that one saying the same is not posted again; null: none known. */
    private HeldNotices.Line shown;
    /** People's messages come back since Sioul last told it (B2), kept on the worker. */
    private final HeldNotices.Waited waited = new HeldNotices.Waited();
    /** Told once: one runnable, so that a window's batch is told once. */
    private final Runnable tell = this::tell;
    /** A window closed, or one came back outside it, told this long after: their decisions made, the hint off. */
    private static final long TELL_SETTLE_MS = 1_500;
    /** The listener's own preferences, this process's: the count of the phone's starts last seen (B3). */
    private static final String LISTENER = "sioul-listener";
    private static final String BOOT = "boot";
    /** After the phone started, what Android lost is looked for this late: the apps that post theirs again at a start have. */
    private static final long LOST_AFTER_MS = 60_000;
    /** The phone started since the last look, what Android lost not said yet: the reviews keep the ledger's marks until then. */
    private volatile boolean lostPending;
    /** What Android lost looked for: one runnable. */
    private final Runnable lost = this::lost;

    /** Rust's answer for one notification: {"hold": milliseconds, 0 to let it come, "why", "line"}. */
    static native String nativeDecide(long hours, String json);

    /** What is held, worked out again: {"snooze": [{"key", "ms"}]}, for the keys Android holds now. */
    static native String nativeReview(long hours, String json);

    /**
     * What Sioul says in the shade of what it holds (crates/sioul-app/src/
     * appnotes.rs, `shade`): "line" ({snoozed}: the standing line's words,
     * {text, public, show, channel}), "show" (Show now: a release of this
     * phone, {released}).
     */
    static native String nativeShade(String verb, String json);

    /**
     * Replies from your computers (crates/sioul-app/src/replies.rs): "due"
     * (what is due now: {due: [{key, verb, notice}]}), "check" ({key, held,
     * posted}: the live notification found for one, {go, crossed} or {go:
     * false, state}), "taken" ({key}: written and flushed first, {go, words}),
     * "result" ({key, state, crossed, held}), "removed" ({package, key,
     * reason}: a notification gone, {shared}), "withdraw" (the SMS app's
     * notifications of conversations read elsewhere: {names}).
     */
    static native String nativeReply(String verb, String json);

    /**
     * The channels Sioul makes silent itself (crates/sioul-app/src/appnotes.rs,
     * `channels`): "plan" ({linked}: {silence, restore, unlink}), "keep"
     * ({package, channel, name, was}: written down first, {go}), "forget"
     * ({package, channel}).
     */
    static native String nativeChannels(String verb, String json);

    /** The file of what is due in Sioul's private folder for replies (state/replies), written whole by the background step. */
    private static final String DUE = "due.jsonl";
    /** The conversations answered from a computer lately, there (Rust's `replies::ANSWERED`): what is held of them comes now. */
    private static final String ANSWERED = "answered.json";
    /** The SMS app's notifications to take away, there (Rust's `phonemsgs::WITHDRAW`): their conversations read elsewhere. */
    private static final String WITHDRAW = "withdraw.json";
    /** Changes to what is due settle this long before it is read. */
    private static final long DUE_SETTLE_MS = 300;

    // ---------------------------------------------------------------- Rust's questions

    /**
     * Rust's question (android/main.cpp), from the window's process: the
     * access, Android's pages for it and for each app's, channel's or
     * conversation's notifications, the contacts' permission, what Android
     * says of the conversations seen lately. Any thread.
     */
    static String call(Context context, String verb, String json)
    {
        try {
            JSONObject asked = json == null || json.isEmpty() ? new JSONObject() : new JSONObject(json);
            switch (verb) {
            case "conversations":
                return conversations(context).toString();
            case "open-conversation":
                return openConversation(context, asked) ? "true" : "false";
            case "access":
                return granted(context) ? "true" : "false";
            case "restricted":
                // Android 13 and later grey the access out for an app installed from a file, until
                // allowed; whether they do for Sioul no app can read (Texts.java), so from Android 13 on.
                return Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU ? "true" : "false";
            case "open-access":
                return openAccess(context) ? "true" : "false";
            case "open-info":
                return open(context, new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + context.getPackageName()))) ? "true" : "false";
            case "open-app":
                return open(context, new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, asked.optString("package", ""))) ? "true" : "false";
            case "open-channel":
                return open(context, new Intent(Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS)
                    .putExtra(Settings.EXTRA_APP_PACKAGE, asked.optString("package", ""))
                    .putExtra(Settings.EXTRA_CHANNEL_ID, asked.optString("channel", ""))) ? "true" : "false";
            case "contacts":
                return context.checkSelfPermission(Manifest.permission.READ_CONTACTS) == PackageManager.PERMISSION_GRANTED ? "true" : "false";
            case "companion":
                return new JSONObject().put("available", context.getPackageManager().hasSystemFeature(PackageManager.FEATURE_COMPANION_DEVICE_SETUP))
                    .put("linked", linked(context)).toString();
            case "associate":
                return open(context, new Intent(context, Companion.class)) ? "true" : "false";
            default:
                return null;
            }
        } catch (JSONException | RuntimeException e) {
            Log.e(TAG, "Notes: " + verb + " failed: " + Plain.kind(e));
            return null;
        }
    }

    /** This listener, as Android's settings and NotificationManager name it. */
    private static ComponentName component(Context context)
    {
        return new ComponentName(context, AppNotes.class);
    }

    /** Whether Android links Sioul to one of your devices (a companion-device association): then the listener may change other apps' channels. */
    @SuppressWarnings("deprecation")
    static boolean linked(Context context)
    {
        CompanionDeviceManager devices = context.getSystemService(CompanionDeviceManager.class);
        if (devices == null)
            return false;
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU)
                return !devices.getMyAssociations().isEmpty();
            return !devices.getAssociations().isEmpty();
        } catch (RuntimeException e) {
            return false;
        }
    }

    /** Sioul's links to your devices let go, every sound it took given back first (`channels`). */
    @SuppressWarnings("deprecation")
    private static void unlink(Context context)
    {
        CompanionDeviceManager devices = context.getSystemService(CompanionDeviceManager.class);
        if (devices == null)
            return;
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                for (AssociationInfo link : devices.getMyAssociations())
                    devices.disassociate(link.getId());
            } else {
                for (String address : devices.getAssociations())
                    devices.disassociate(address);
            }
        } catch (RuntimeException e) {
            Log.w(TAG, "Notes: the link to your computer was not let go: " + e.getClass().getSimpleName());
        }
    }

    /** Whether the person gave Sioul "Notification access". */
    static boolean granted(Context context)
    {
        NotificationManager notifications = context.getSystemService(NotificationManager.class);
        return notifications != null && notifications.isNotificationListenerAccessGranted(component(context));
    }

    /** Android's page for Sioul's notification access: its own switch from Android 11, else the list. */
    private static boolean openAccess(Context context)
    {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Intent detail = new Intent(Settings.ACTION_NOTIFICATION_LISTENER_DETAIL_SETTINGS)
                .putExtra(Settings.EXTRA_NOTIFICATION_LISTENER_COMPONENT_NAME, component(context).flattenToString());
            if (open(context, detail))
                return true;
        }
        return open(context, new Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS));
    }

    /** One of Android's pages opened, in a task of its own; false when this phone has no such page or refuses it. */
    private static boolean open(Context context, Intent page)
    {
        try {
            context.startActivity(page.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            return true;
        } catch (ActivityNotFoundException | SecurityException e) {
            Log.w(TAG, "Notes: no page " + page.getAction() + ": " + Plain.kind(e));
            return false;
        }
    }

    // ---------------------------------------------------------------- conversations marked important

    /**
     * What Android says of each conversation seen lately, by Rust's key for it
     * (crates/sioul-core/src/appnotes.rs, `talk_key` of its app and its
     * shortcut): its app, its shortcut and its channel, so that the Other
     * apps tab can open its page in Android, where a conversation set to
     * Always through is marked important (priority), which Sioul's modes let
     * through (PauseMode). This phone's alone, in Sioul's private storage,
     * never shared; forgotten after a week unseen, as the tab forgets its name.
     */
    private static final String TALKS = "sioul-conversations";
    /** A conversation unseen for eight days is forgotten (`forgotten`). */
    private static final long TALK_KEPT_MS = 8L * 24 * 3600 * 1000;
    /** At most this many conversations kept; past them, the oldest seen go first. */
    private static final int TALKS_AT_MOST = 300;
    /** Written again at most this often when nothing changed: not at each message. */
    private static final long TALK_AGAIN_MS = 24L * 3600 * 1000;
    /** Android's list of conversations (Settings ▸ Notifications ▸ Conversations), Android 11 and later. */
    private static final String CONVERSATIONS_PAGE = "android.settings.CONVERSATION_SETTINGS";

    /** Written by the listener's process, read by the window's. */
    @SuppressWarnings("deprecation")
    private static SharedPreferences talks(Context context)
    {
        return context.getSharedPreferences(TALKS, Context.MODE_PRIVATE | Context.MODE_MULTI_PROCESS);
    }

    /**
     * A conversation's key as Rust's `talk_key` makes it: FNV-1a (64 bits)
     * of its app, U+001F and its id, in hexadecimal. Pure, checked on a JVM
     * against Rust's values (android/jvm-checks/ModeCheck.java).
     */
    static String talkKey(String pkg, String id)
    {
        long hash = 0xcbf29ce484222325L;
        for (byte b : (pkg + "\u001f" + id).getBytes(StandardCharsets.UTF_8)) {
            hash ^= b & 0xff;
            hash *= 0x100000001b3L;
        }
        return String.format(Locale.ROOT, "%016x", hash);
    }

    /**
     * The keys to forget among those kept (each a JSON text with its time
     * "at"): those unseen for a week, then the oldest past the most kept.
     * Pure, checked on a JVM (android/jvm-checks/ModeCheck.java).
     */
    static List<String> forgotten(Map<String, ?> kept, long now)
    {
        List<String> gone = new ArrayList<>();
        List<Map.Entry<String, Long>> left = new ArrayList<>();
        for (Map.Entry<String, ?> entry : kept.entrySet()) {
            long at = 0;
            try {
                at = new JSONObject(String.valueOf(entry.getValue())).optLong("at", 0);
            } catch (JSONException e) {
                // Not one of ours: forgotten.
            }
            if (at <= 0 || now - at > TALK_KEPT_MS)
                gone.add(entry.getKey());
            else
                left.add(new java.util.AbstractMap.SimpleEntry<>(entry.getKey(), at));
        }
        if (left.size() > TALKS_AT_MOST) {
            left.sort((a, b) -> Long.compare(a.getValue(), b.getValue()));
            for (int i = 0; i < left.size() - TALKS_AT_MOST; i++)
                gone.add(left.get(i).getKey());
        }
        return gone;
    }

    /**
     * A conversation seen (the listener, on its worker thread): its app, its
     * shortcut, the channel it was posted on (its parent's when Android gave
     * it a channel of its own), whether Android takes it as a conversation,
     * whether it is marked important there, and whether it has a page of its
     * own there yet (customized once). Written when something changed, or
     * once a day.
     */
    private static void remember(Context context, String pkg, String shortcut, String channel, NotificationChannel given, boolean conversation, long now)
    {
        boolean important = false;
        boolean own = false;
        String parent = channel;
        if (given != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            important = given.isImportantConversation();
            own = given.getConversationId() != null;
            if (given.getParentChannelId() != null)
                parent = given.getParentChannelId();
        }
        String key = talkKey(pkg, shortcut);
        SharedPreferences talks = talks(context);
        try {
            String before = talks.getString(key, null);
            if (before != null) {
                JSONObject was = new JSONObject(before);
                boolean same = pkg.equals(was.optString("package")) && shortcut.equals(was.optString("shortcut")) && parent.equals(was.optString("channel"))
                    && conversation == was.optBoolean("conversation") && important == was.optBoolean("important") && own == was.optBoolean("own");
                if (same && now - was.optLong("at", 0) < TALK_AGAIN_MS)
                    return;
            }
            JSONObject seen = new JSONObject().put("package", pkg).put("shortcut", shortcut).put("channel", parent)
                .put("conversation", conversation).put("important", important).put("own", own).put("at", now);
            SharedPreferences.Editor edit = talks.edit().putString(key, seen.toString());
            if (before == null)
                for (String old : forgotten(talks.getAll(), now))
                    if (!old.equals(key))
                        edit.remove(old);
            edit.apply();
        } catch (JSONException | RuntimeException e) {
            Log.w(TAG, "Notes: a conversation not kept: " + Plain.kind(e));
        }
    }

    /** One conversation as kept, by Rust's key; null when not seen lately. */
    private static JSONObject talk(Context context, String key)
    {
        String kept = key.isEmpty() ? null : talks(context).getString(key, null);
        try {
            return kept == null ? null : new JSONObject(kept);
        } catch (JSONException e) {
            return null;
        }
    }

    /**
     * What Android says of the conversations seen lately, for the Other apps
     * tab: {api, conversations: {key: {important, page}}}: marked important
     * there; `page`, Android takes it as a conversation, whose page Sioul
     * can open (Android 11 and later).
     */
    static JSONObject conversations(Context context) throws JSONException
    {
        JSONObject known = new JSONObject();
        long now = System.currentTimeMillis();
        for (Map.Entry<String, ?> entry : talks(context).getAll().entrySet()) {
            try {
                JSONObject seen = new JSONObject(String.valueOf(entry.getValue()));
                if (now - seen.optLong("at", 0) > TALK_KEPT_MS)
                    continue;
                boolean page = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R && seen.optBoolean("conversation");
                known.put(entry.getKey(), new JSONObject().put("important", seen.optBoolean("important")).put("page", page));
            } catch (JSONException e) {
                // Not one of ours.
            }
        }
        return new JSONObject().put("api", Build.VERSION.SDK_INT).put("conversations", known);
    }

    /**
     * Which of Android's pages a conversation is opened at, in order, the
     * next one when a page does not open: "conversation", its own page
     * (where Priority is), once Android gave it one; "conversations", the
     * list of conversations, where one not changed yet shows among the
     * recent ones; "app", the app's notifications. Pure, checked on a JVM
     * (android/jvm-checks/ModeCheck.java).
     */
    static String[] pages(int api, boolean conversation, boolean own, boolean channel)
    {
        if (api < 30 || !conversation)
            return new String[] { "app" };
        if (own && channel)
            return new String[] { "conversation", "conversations", "app" };
        return channel ? new String[] { "conversations", "conversation", "app" } : new String[] { "conversations", "app" };
    }

    /**
     * A conversation's page in Android: {key} (Rust's key for it), or
     * {package, shortcut, channel}. False when no page opened.
     */
    private static boolean openConversation(Context context, JSONObject asked)
    {
        JSONObject seen = talk(context, asked.optString("key", ""));
        String pkg = seen != null ? seen.optString("package") : asked.optString("package", "");
        String shortcut = seen != null ? seen.optString("shortcut") : asked.optString("shortcut", "");
        String channel = seen != null ? seen.optString("channel") : asked.optString("channel", "");
        boolean conversation = seen == null ? !shortcut.isEmpty() : seen.optBoolean("conversation");
        boolean own = seen != null && seen.optBoolean("own");
        if (pkg.isEmpty())
            return Build.VERSION.SDK_INT >= Build.VERSION_CODES.R && open(context, new Intent(CONVERSATIONS_PAGE));
        for (String page : pages(Build.VERSION.SDK_INT, conversation && !shortcut.isEmpty(), own, !channel.isEmpty())) {
            Intent intent;
            switch (page) {
            case "conversation":
                intent = new Intent(Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, pkg)
                    .putExtra(Settings.EXTRA_CHANNEL_ID, channel).putExtra(Settings.EXTRA_CONVERSATION_ID, shortcut);
                break;
            case "conversations":
                intent = new Intent(CONVERSATIONS_PAGE);
                break;
            default:
                intent = new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, pkg);
            }
            if (open(context, intent))
                return true;
        }
        return false;
    }

    // ---------------------------------------------------------------- the listener

    /** The listener's own thread started, before Android binds it. */
    @Override
    public void onCreate()
    {
        super.onCreate();
        thread = new HandlerThread("sioul-notes", Process.THREAD_PRIORITY_BACKGROUND);
        thread.start();
        worker = new Handler(thread.getLooper());
        main = new Handler(Looper.getMainLooper());
        window = new QuietWindow(new Quiet(), QuietWindow.returnsRing(Build.VERSION.SDK_INT, Build.VERSION.SECURITY_PATCH), fixed());
    }

    /** Ended: nothing held from here on, the watches stopped, the thread let finish what it was doing. */
    @Override
    public void onDestroy()
    {
        connected = false;
        running = null;
        // Android dropped the hint with the listener: nothing more is asked of it.
        window.dropped();
        letGo();
        unwatch();
        // Nothing can be shown again nor kept true from here: the line goes with the listener.
        HeldNotices.cancelLine(this);
        thread.quitSafely();
        super.onDestroy();
    }

    /**
     * Bound, the access given (at the phone's start, when the access is
     * given, after Android restarted the listener): Sioul's files watched,
     * and what Android holds already worked out again.
     */
    @Override
    public void onListenerConnected()
    {
        connected = true;
        running = this;
        worker.post(() -> {
            watch();
            // The first binding after the phone started: what Android lost of what Sioul held, said once, a minute on (B3).
            started();
            review("connected");
            // What became due while Android had not bound the listener yet.
            answer();
            withdraw();
        });
    }

    /**
     * The phone's do-not-disturb changed, whatever changed it: Android tells a
     * bound listener of every change (NotificationManagerService,
     * notifyInterruptionFilterChanged), a word surer than the broadcast to
     * the packages with Do Not Disturb access. Decided in Sioul's own process,
     * where its modes are kept (DndReceiver.HEARD), as the broadcast is.
     */
    @Override
    public void onInterruptionFilterChanged(int interruptionFilter)
    {
        DndReceiver.forward(getApplicationContext());
        // The texts held in the shade without a sound (◑) come once the phone is silenced, and wait otherwise.
        worker.post(() -> review("filter"));
    }

    /** Unbound: the access taken back, or Android stopping the listener. */
    @Override
    public void onListenerDisconnected()
    {
        // The access taken back, or Android unbinding: nothing is held from here until it binds again.
        connected = false;
        running = null;
        // Its hint went with it (NotificationManagerService, onServiceRemovedLocked): the window forgotten.
        window.dropped();
        worker.post(this::unwatch);
        // The line of what Sioul holds goes until Android binds the listener again: none could keep it true.
        worker.post(() -> {
            shown = null;
            HeldNotices.cancelLine(this);
        });
    }

    /**
     * Another app's notification, posted or updated: asked about on the
     * worker thread with the ranking Android gave with it. Never Sioul's own,
     * an ongoing one (a call, music, a download), or one that cannot be cleared.
     */
    @Override
    public void onNotificationPosted(StatusBarNotification sbn, RankingMap rankings)
    {
        if (sbn == null)
            return;
        Notification n = sbn.getNotification();
        // The ranking as Android gave it with this notification: its channel, whether it rang.
        Ranking ranking = new Ranking();
        boolean ranked = rankings != null && rankings.getRanking(sbn.getKey(), ranking);
        Ranking given = ranked ? ranking : null;
        int kept = Notification.FLAG_ONGOING_EVENT | Notification.FLAG_FOREGROUND_SERVICE | Notification.FLAG_NO_CLEAR;
        boolean runs = n == null || (n.flags & kept) != 0 || !sbn.isClearable();
        if (!runs && !getPackageName().equals(sbn.getPackageName()))
            worker.post(() -> decide(sbn, given));
        // Any notification heard while the phone is in use: the held texts looked at again, once a minute at most.
        worker.post(() -> look("heard", false));
        // While a quiet window is open, every notification posted is heard here, at once, on Android's thread;
        // after its decision was queued, so that what the window's close tells counts it (B2).
        heard(sbn, n, given, runs);
    }

    /**
     * A notification posted while a quiet window is open: one it released
     * comes back; any other, Sioul's own included, came silent under the hint
     * and is held again for a second once the window closes, when it would
     * have rung. Never Sioul's doses (their channels "doses" and
     * "doses-pause"): their path is DoseAlarms' alone, and no window opens
     * on their times.
     */
    private void heard(StatusBarNotification sbn, Notification n, Ranking ranking, boolean runs)
    {
        boolean own = getPackageName().equals(sbn.getPackageName());
        String channel = n == null || n.getChannelId() == null ? "" : n.getChannelId();
        boolean dose = own && channel.startsWith("doses");
        boolean summary = n != null && (n.flags & Notification.FLAG_GROUP_SUMMARY) != 0;
        boolean rings = !dose && n != null && ranking != null
            && QuietWindow.rings(ranking.getImportance(), ranking.matchesInterruptionFilter(), n.fullScreenIntent != null, n.category, runs, summary);
        boolean alertOnce = n != null && (n.flags & Notification.FLAG_ONLY_ALERT_ONCE) != 0;
        window.posted(sbn.getKey(), rings, alertOnce, sbn.getPostTime());
    }

    /**
     * A notification gone, as Android says it, with why (Android 8 and
     * later; Sioul needs Android 9): for one relayed to your computers, its
     * going said there (Rust's `replies::went`), so that they no longer
     * offer its Reply; and, when you opened it, swiped it away or its app
     * withdrew it (an SMS app does once the conversation is read), its
     * messages read on every device (Rust's `phonemsgs::read_by_removal`
     * decides by the reason). Never for Sioul's own holding (REASON_SNOOZED),
     * which is no going.
     */
    @Override
    public void onNotificationRemoved(StatusBarNotification sbn, RankingMap rankings, int reason)
    {
        if (sbn == null || reason == REASON_SNOOZED || getPackageName().equals(sbn.getPackageName()))
            return;
        String pkg = sbn.getPackageName();
        String key = sbn.getKey();
        worker.post(() -> removed(pkg, key, reason));
    }

    /** A notification's going said to Rust, with why, and a step soon when your computers have it to read. On the worker thread. */
    private void removed(String pkg, String key, int reason)
    {
        // Its code's notice of Sioul's own, when Sioul posted one (`codeNotice`), goes with it.
        String[] code = codeNotices.remove(key);
        if (code != null)
            Notices.dismiss(getApplicationContext(), code[0]);
        try {
            DoseAlarms.load(getApplicationContext());
            String answer = nativeReply("removed", new JSONObject().put("package", pkg).put("key", key).put("reason", reason).toString());
            if (answer != null && !answer.isEmpty() && !"null".equals(answer) && new JSONObject(answer).optBoolean("shared", false))
                StepService.soon(getApplicationContext());
        } catch (Throwable e) {
            Log.w(TAG, "Replies: a notification's going was not said: " + e.getClass().getSimpleName());
        }
    }

    /** Rust asked, the answer followed: held so long, or left as it came. On the worker thread. */
    private void decide(StatusBarNotification sbn, Ranking ranking)
    {
        if (!connected)
            return;
        try {
            String said = describe(sbn, ranking).toString();
            DoseAlarms.load(getApplicationContext());
            String answer = nativeDecide(SioulApp.hours(getApplicationContext()), said);
            if (answer == null || answer.isEmpty() || "null".equals(answer))
                return;
            JSONObject decided = new JSONObject(answer);
            long hold = decided.optLong("hold", 0);
            if (hold > 0 && decided.optBoolean("quiet", false)) {
                snooze(sbn.getKey(), window.hold(sbn.getKey(), hold, decided.optBoolean("people", false)));
            } else {
                window.forget(sbn.getKey());
                if (hold > 0)
                    snooze(sbn.getKey(), hold);
            }
            // Rust's calm line for the log, kinds, counts and times only: at each hold, with what
            // decided it (`hold_line`); at each one held come back at its time (`log_line`).
            String line = decided.optString("line", "");
            if (!line.isEmpty())
                Log.i(TAG, line);
            // A line written for your computers (crates/sioul-app/src/phonemsgs.rs): shared at a step soon.
            if (decided.optBoolean("shared", false))
                StepService.soon(getApplicationContext());
            // A channel that rang while held, Sioul making the gathered apps silent itself.
            if (decided.optBoolean("channels", false))
                channels();
            // A person's message back at its time, which would have rung: told once, with those of its window (B2).
            if (decided.optBoolean("waited", false))
                waited(sbn, ranking);
            // A code let through that Android's do-not-disturb silences: Sioul's own notice of it (Rust's `code_notice`).
            JSONObject code = decided.optJSONObject("code");
            if (code != null)
                codeNotice(sbn, code);
            // Held now, or back from being held: the line of what Sioul holds written again, once a burst settled.
            if (decided.optBoolean("changed", false)) {
                worker.removeCallbacks(lineSoon);
                worker.postDelayed(lineSoon, LINE_SETTLE_MS);
            }
        } catch (Throwable e) {
            // Sioul's library that does not load, Rust that fails: the notification stays as it came.
            Log.e(TAG, "Notes: a notification was not decided; it comes as sent.", Plain.of(e));
        }
    }

    /**
     * A code another app brought (a text's), let through while Android's
     * do-not-disturb silences that app's notification: Sioul's own notice of
     * it (Rust's words, `appnotes::code_notice` in sioul-app), to do, on the
     * channel that passes Sioul's modes, so that it sounds once; only while
     * one of Sioul's modes is on (under the person's own do-not-disturb alone
     * it would come silent as the app's does, a second copy for nothing). A
     * tap opens what the app's own notification opens; Copy copies the code;
     * on the lock screen its title alone. Taken away with the app's
     * notification ({@link #removed}) or when the code's time is over. On the worker.
     */
    private void codeNotice(StatusBarNotification sbn, JSONObject said)
    {
        Context context = getApplicationContext();
        Notices.Said notice = Notices.Said.of(said);
        // Told already for this notification, the same code: once (an update, a repost, an older message's reading).
        // Its end too, which counts from its message's time: a second approval or redacted code, whose words are the
        // same fixed sentence, is a new message and rings.
        String told = notice.title + "\n" + notice.body + "\n" + notice.endsMs;
        String[] before = codeNotices.get(sbn.getKey());
        if (before != null && before[1].equals(told))
            return;
        if (notice.tag.isEmpty() || PauseMode.actChannelNow(context, Notices.word(context, notice.words, "act-pause")) == null)
            return;
        // The listener reads the reminders' words, never writes them (EventAlarms.keepWords): an older copy could replace them.
        notice.words = null;
        Notification n = sbn.getNotification();
        notice.tap = n == null ? null : n.contentIntent;
        codeNotices.put(sbn.getKey(), new String[] { notice.tag, told });
        Notices.post(context, notice);
    }

    /** A notification held by Android for `ms` (a second at least), then given back whole, as it came. */
    private void snooze(String key, long ms)
    {
        try {
            snoozeNotification(key, Math.max(1000, ms));
        } catch (RuntimeException e) {
            // The access taken back meanwhile: nothing held.
            Log.w(TAG, "Notes: not held: " + Plain.kind(e));
        }
    }

    // ---------------------------------------------------------------- the quiet window

    /** Android 9 and 10: a held notification keeps its first time there (holding it again does nothing). */
    private static boolean fixed()
    {
        return Build.VERSION.SDK_INT < Build.VERSION_CODES.R;
    }

    /**
     * The quiet window's alarm rang ({@link Asked}), on the worker: what is
     * held worked out again, which rebuilds the plan, then the window opened
     * over what is due, or the alarm moved; the alarm's broadcast held open
     * until the window closes.
     */
    private void released(BroadcastReceiver.PendingResult pending)
    {
        letGo();
        broadcast.set(pending);
        review("gathered");
        if (!window.rang())
            letGo();
    }

    /** The alarm's broadcast let end, when one is held open. */
    private void letGo()
    {
        BroadcastReceiver.PendingResult pending = broadcast.getAndSet(null);
        if (pending != null)
            pending.finish();
    }

    /** One of the quiet window's alarms (`code`: the release, the end), its intent to the listener's receiver. */
    private PendingIntent alarmIntent(String action, int code, int flags)
    {
        return PendingIntent.getBroadcast(this, code, new Intent(this, Asked.class).setAction(action), PendingIntent.FLAG_IMMUTABLE | flags);
    }

    /** An exact alarm even while the phone sleeps when Sioul may ("Alarms &amp; reminders", asked for events), else as close as Android allows. */
    private static void exactly(AlarmManager alarms, int clock, long at, PendingIntent ring)
    {
        try {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S || alarms.canScheduleExactAlarms()) {
                alarms.setExactAndAllowWhileIdle(clock, at, ring);
                return;
            }
        } catch (SecurityException e) {
            // Taken back between the question and the alarm.
        }
        alarms.setAndAllowWhileIdle(clock, at, ring);
    }

    /** An alarm of the quiet window taken away. */
    private void unset(String action, int code)
    {
        AlarmManager alarms = getSystemService(AlarmManager.class);
        PendingIntent set = alarmIntent(action, code, PendingIntent.FLAG_NO_CREATE);
        if (alarms != null && set != null) {
            alarms.cancel(set);
            set.cancel();
        }
    }

    /**
     * The times of Sioul's own reminders and doses to come (ms), read now,
     * which a quiet window keeps away from, since under its hint they would
     * come without a sound: the doses' alarms (DoseAlarms' record) and the
     * events' (EventAlarms' list), read here, never written.
     */
    private long[] ownTimes()
    {
        List<Long> times = new ArrayList<>();
        try {
            File record = new File(getFilesDir(), DOSE_RECORD);
            if (record.exists()) {
                JSONArray doses = new JSONArray(new String(Files.readAllBytes(record.toPath()), StandardCharsets.UTF_8));
                for (int i = 0; i < doses.length(); i++) {
                    JSONObject dose = doses.optJSONObject(i);
                    if (dose != null && dose.optLong("at", 0) > 0)
                        times.add(dose.optLong("at"));
                }
            }
        } catch (IOException | JSONException | RuntimeException e) {
            // Being written (it is replaced whole, so this is rare): read at the next window.
        }
        try {
            for (long at : EventAlarms.coming(this))
                times.add(at);
        } catch (RuntimeException e) {
            // Not readable: none.
        }
        long[] out = new long[times.size()];
        for (int i = 0; i < out.length; i++)
            out[i] = times.get(i);
        return out;
    }

    /** The window's side of Android: the listener's hint, its holds, its shade, the alarms, the wake lock. */
    private final class Quiet implements QuietWindow.Host
    {
        @Override
        public void hint(boolean quiet)
        {
            try {
                requestListenerHints(quiet ? HINT_HOST_DISABLE_NOTIFICATION_EFFECTS : 0);
            } catch (RuntimeException e) {
                // Unbound meanwhile: Android dropped the hint with the listener.
                Log.w(TAG, "Notes: quiet window: the hint not " + (quiet ? "set" : "taken off") + ": " + e.getClass().getSimpleName());
            }
        }

        @Override
        public void snooze(String key, long ms)
        {
            AppNotes.this.snooze(key, ms);
        }

        @Override
        public Set<String> shown(Collection<String> keys)
        {
            Set<String> found = new HashSet<>();
            try {
                StatusBarNotification[] active = getActiveNotifications(keys.toArray(new String[0]));
                if (active != null)
                    for (StatusBarNotification sbn : active)
                        if (sbn != null)
                            found.add(sbn.getKey());
            } catch (RuntimeException e) {
                // Unbound meanwhile: none held again.
            }
            return found;
        }

        @Override
        public Set<String> active()
        {
            Set<String> keys = new HashSet<>();
            try {
                StatusBarNotification[] active = getActiveNotifications();
                if (active != null)
                    for (StatusBarNotification sbn : active)
                        keys.add(sbn.getKey());
            } catch (RuntimeException e) {
                // Unbound meanwhile: none.
            }
            return keys;
        }

        @Override
        public Set<String> held()
        {
            try {
                StatusBarNotification[] snoozed = getSnoozedNotifications();
                Set<String> keys = new HashSet<>();
                if (snoozed != null)
                    for (StatusBarNotification sbn : snoozed)
                        keys.add(sbn.getKey());
                return keys;
            } catch (RuntimeException e) {
                return null;
            }
        }

        @Override
        public long[] own()
        {
            return ownTimes();
        }

        @Override
        public long now()
        {
            return System.currentTimeMillis();
        }

        @Override
        public void alarm(long at)
        {
            AlarmManager alarms = getSystemService(AlarmManager.class);
            if (alarms == null)
                return;
            if (at < 0)
                unset(RELEASE, 0);
            else
                exactly(alarms, AlarmManager.RTC_WAKEUP, at, alarmIntent(RELEASE, 0, PendingIntent.FLAG_UPDATE_CURRENT));
        }

        @Override
        public void ending(long ms)
        {
            main.removeCallbacks(ended);
            if (ms < 0) {
                unset(CLOSE, 1);
                return;
            }
            main.postDelayed(ended, ms);
            AlarmManager alarms = getSystemService(AlarmManager.class);
            if (alarms != null)
                exactly(alarms, AlarmManager.ELAPSED_REALTIME_WAKEUP, SystemClock.elapsedRealtime() + ms, alarmIntent(CLOSE, 1, PendingIntent.FLAG_UPDATE_CURRENT));
        }

        @Override
        public void awake(long ms)
        {
            if (awake == null) {
                PowerManager power = getSystemService(PowerManager.class);
                if (power == null)
                    return;
                awake = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "sioul:quiet-window");
                awake.setReferenceCounted(false);
            }
            if (ms > 0)
                awake.acquire(ms);
            else if (awake.isHeld())
                awake.release();
        }

        @Override
        public void later(Runnable task)
        {
            worker.post(task);
        }

        @Override
        public void closed(int left)
        {
            if (left > 0)
                Log.i(TAG, "Notes: quiet window closed; " + left + " not come back within it.");
            letGo();
            // People's messages it brought back, told once the hint is off and their decisions are made (B2).
            tellSoon();
        }
    }

    /**
     * What the listener is asked from outside its thread (the manifest: in
     * the listener's own process, never exported): the quiet window's alarm,
     * which opens the window, the broadcast held open meanwhile; its end, by
     * an alarm that counts sleep; the link to
     * your computer just made ({@link Companion}), which works the channels
     * out at once. No listener bound: nothing; Android's own timer brings
     * what it holds back, with its sound, and the next review works the
     * channels out.
     */
    public static final class Asked extends BroadcastReceiver
    {
        @Override
        public void onReceive(Context context, Intent intent)
        {
            AppNotes listener = running;
            String action = intent == null ? null : intent.getAction();
            if (listener == null || action == null)
                return;
            if (RELEASE.equals(action)) {
                PendingResult pending = goAsync();
                if (!listener.worker.post(() -> listener.released(pending)))
                    pending.finish();
            } else if (CLOSE.equals(action)) {
                listener.window.close();
            } else if (SHOW.equals(action)) {
                listener.worker.post(listener::show);
            } else if (LINKED.equals(action)) {
                listener.worker.post(listener::channels);
            } else if (FILES.equals(action)) {
                String name = intent.getStringExtra("name");
                listener.worker.post(() -> listener.hear(name));
            }
        }
    }

    // ---------------------------------------------------------------- channels made silent

    /**
     * The channels Sioul makes silent itself and gives back, as Rust plans
     * them now (option 2), on the worker: done only while Android links
     * Sioul to one of your devices; a second round once something was given
     * back, which lets the link go when you stopped and nothing is left.
     */
    private void channels()
    {
        if (!connected)
            return;
        try {
            DoseAlarms.load(getApplicationContext());
            ChannelSilence.Link link = new ChannelSilence.Link() {
                @Override
                public boolean linked()
                {
                    return AppNotes.linked(AppNotes.this);
                }

                @Override
                public void unlink()
                {
                    AppNotes.unlink(AppNotes.this);
                }
            };
            int[] done = ChannelSilence.run(linked -> {
                try {
                    return nativeChannels("plan", new JSONObject().put("linked", linked).toString());
                } catch (JSONException e) {
                    return null;
                }
            }, new Lister(), new Kept(), link);
            // Counts only, never an app nor a channel.
            if (done[0] + done[1] > 0)
                Log.i(TAG, "Notes: channels: " + done[0] + " made silent, " + done[1] + " given back.");
            if (done[2] > 0)
                Log.i(TAG, "Notes: every sound given back; the link to your computer let go.");
        } catch (Throwable e) {
            Log.w(TAG, "Notes: channels: nothing changed: " + e.getClass().getSimpleName());
        }
    }

    /** Other apps' channels, read once a plan, this phone's own profile: Android's side of {@link ChannelSilence}. */
    private final class Lister implements ChannelSilence.Channels
    {
        private final Map<String, List<NotificationChannel>> read = new HashMap<>();
        private final Set<String> denied = new HashSet<>();

        /** The app's channels; null when it is not there, or Android refuses (`denied`). */
        private List<NotificationChannel> of(String pkg)
        {
            if (!read.containsKey(pkg)) {
                List<NotificationChannel> found = null;
                try {
                    found = getNotificationChannels(pkg, Process.myUserHandle());
                } catch (SecurityException e) {
                    denied.add(pkg);
                } catch (RuntimeException e) {
                    // Not installed for this profile: gone.
                }
                read.put(pkg, found);
            }
            return read.get(pkg);
        }

        private NotificationChannel find(String pkg, String channel)
        {
            List<NotificationChannel> channels = of(pkg);
            if (channels != null)
                for (NotificationChannel one : channels)
                    if (one != null && channel.equals(one.getId()))
                        return one;
            return null;
        }

        @Override
        public int importance(String pkg, String channel)
        {
            NotificationChannel found = find(pkg, channel);
            if (found != null)
                return found.getImportance();
            return denied.contains(pkg) ? ChannelSilence.DENIED : ChannelSilence.GONE;
        }

        @Override
        public String name(String pkg, String channel)
        {
            NotificationChannel found = find(pkg, channel);
            return found == null || found.getName() == null ? "" : found.getName().toString();
        }

        @Override
        public boolean set(String pkg, String channel, int importance)
        {
            NotificationChannel found = find(pkg, channel);
            if (found == null)
                return false;
            try {
                found.setImportance(importance);
                updateNotificationChannel(pkg, Process.myUserHandle(), found);
                // Read again from Android next time: what it kept is what counts.
                read.remove(pkg);
                return true;
            } catch (RuntimeException e) {
                Log.w(TAG, "Notes: channels: Android refused a change: " + e.getClass().getSimpleName());
                return false;
            }
        }
    }

    /** Rust's record of what Sioul made silent: written down before each change. */
    private static final class Kept implements ChannelSilence.Keeper
    {
        @Override
        public boolean keep(String pkg, String channel, String name, int was)
        {
            try {
                String answer = nativeChannels("keep", new JSONObject().put("package", pkg).put("channel", channel).put("name", name).put("was", was).toString());
                return answer != null && !answer.isEmpty() && !"null".equals(answer) && new JSONObject(answer).optBoolean("go", false);
            } catch (JSONException e) {
                return false;
            }
        }

        @Override
        public void forget(String pkg, String channel)
        {
            try {
                nativeChannels("forget", new JSONObject().put("package", pkg).put("channel", channel).toString());
            } catch (JSONException e) {
                // Only for a name that is null: nothing.
            }
        }
    }

    /**
     * What is held, worked out again; Android told the new times. On the
     * worker thread. One calm line in the log each time (`adb logcat -s
     * sioul`): how many are held and released, by kind, why, and the next
     * release (Rust's `log_line`: kinds, counts and times, never a name, a
     * number, an app or a message's words); or, when Rust could not answer,
     * that in plain words.
     */
    private void review(String reason)
    {
        if (!connected)
            return;
        try {
            StatusBarNotification[] held = getSnoozedNotifications();
            JSONArray keys = new JSONArray();
            if (held != null)
                for (StatusBarNotification sbn : held)
                    keys.put(sbn.getKey());
            DoseAlarms.load(getApplicationContext());
            // Whether the phone's do-not-disturb silences every text now: a text whose cell says ◑ comes then,
            // without a sound. Android ranks no held notification, so the filter and its policy say it.
            boolean silenced = silencesTexts();
            String answer = nativeReview(SioulApp.hours(getApplicationContext()), new JSONObject().put("snoozed", keys).put("reason", reason).put("silenced", silenced).put("keep", lostPending).toString());
            if (answer == null || answer.isEmpty() || "null".equals(answer)) {
                Log.w(TAG, "Notes: review (" + reason + "): what is held could not be worked out again; each notification keeps the time it had.");
                return;
            }
            JSONObject reviewed = new JSONObject(answer);
            JSONArray again = reviewed.optJSONArray("snooze");
            for (int i = 0; again != null && i < again.length(); i++) {
                JSONObject one = again.optJSONObject(i);
                if (one == null || one.optString("key", "").isEmpty())
                    continue;
                // Quiet: a few minutes past its new time, Android's own timer the safety net; due now, nothing
                // here: Sioul's alarm opens the window (never a review).
                long ms = window.moved(one.optLong("ms", 1000), one.optBoolean("quiet", false), one.optBoolean("people", false));
                if (ms > 0)
                    snooze(one.optString("key"), ms);
            }
            String line = reviewed.optString("line", "");
            if (!line.isEmpty())
                Log.i(TAG, line);
            // What comes back quiet, and when, as Rust says it now; an older Rust says nothing, and the plan stays.
            JSONArray quiet = reviewed.optJSONArray("quiet");
            if (quiet != null) {
                Map<String, Long> times = new HashMap<>();
                Set<String> people = new HashSet<>();
                for (int i = 0; i < quiet.length(); i++) {
                    JSONObject one = quiet.optJSONObject(i);
                    if (one != null && !one.optString("key", "").isEmpty()) {
                        times.put(one.optString("key"), one.optLong("at", 0));
                        if (one.optBoolean("people", false))
                            people.add(one.optString("key"));
                    }
                }
                window.follow(times, people);
            }
            // What Sioul holds now, in its line in the shade.
            line(keys);
        } catch (Throwable e) {
            Log.e(TAG, "Notes: review (" + reason + "): what is held could not be worked out again; each notification keeps the time it had.", Plain.of(e));
        }
        // The choices may have changed (an app's sound given back, Stop): the channels worked out again.
        channels();
    }

    // ---------------------------------------------------------------- what Sioul says in the shade

    /**
     * The line of what Sioul holds (HeldNotices), of what Android holds now
     * (`keys`), as Rust says it: posted, updated, or taken away when nothing
     * waits; never posted again when it says the same. On the worker thread.
     */
    private void line(JSONArray keys)
    {
        if (!connected)
            return;
        try {
            DoseAlarms.load(getApplicationContext());
            String answer = nativeShade("line", new JSONObject().put("snoozed", keys).toString());
            if (answer == null || answer.isEmpty() || "null".equals(answer))
                return;
            HeldNotices.Line line = HeldNotices.Line.of(new JSONObject(answer));
            if (line.same(shown))
                return;
            HeldNotices.line(this, line);
            shown = line;
        } catch (Throwable e) {
            // Rust that fails, Android's service gone a moment: the line stays as it was, until the next change.
            Log.w(TAG, "Notes: the line of what Sioul holds not written: " + e.getClass().getSimpleName());
        }
    }

    /** The line written again, of what Android holds now (after a hold or a return settled). On the worker thread. */
    private void lineNow()
    {
        if (!connected)
            return;
        JSONArray keys = new JSONArray();
        try {
            StatusBarNotification[] held = getSnoozedNotifications();
            if (held != null)
                for (StatusBarNotification sbn : held)
                    keys.put(sbn.getKey());
        } catch (RuntimeException e) {
            // Unbound meanwhile: the line goes as the listener does.
            return;
        }
        line(keys);
    }

    /**
     * Show now, on the line of what Sioul holds: a release of this phone, as
     * "Let what your phone holds through" (Rust's `shade`, "show": never
     * during a pause), then a review, which lets through what was held before
     * it, but the blocked and a conversation set to never, and writes the
     * line again. On the worker thread.
     */
    private void show()
    {
        if (!connected)
            return;
        try {
            DoseAlarms.load(getApplicationContext());
            String answer = nativeShade("show", "{}");
            boolean released = answer != null && !answer.isEmpty() && !"null".equals(answer) && new JSONObject(answer).optBoolean("released", false);
            Log.i(TAG, released ? "Notes: Show now: what was held comes now." : "Notes: Show now: nothing released (a pause, or the switch's file not written).");
        } catch (Throwable e) {
            Log.w(TAG, "Notes: Show now: nothing released: " + e.getClass().getSimpleName());
        }
        review("show");
    }

    /**
     * A person's message come back at its time (Rust's `waited`), told once
     * when its channel would have rung (its importance, do-not-disturb's
     * filter: Sioul's notice never rings for what would not have) and it
     * came back without a sound of its own: inside a window, or outside one
     * where returns are silent already ({@link QuietWindow#tells}). Told when
     * the window closes, or soon when none is open. On the worker thread.
     */
    private void waited(StatusBarNotification sbn, Ranking ranking)
    {
        Notification n = sbn.getNotification();
        boolean summary = n != null && (n.flags & Notification.FLAG_GROUP_SUMMARY) != 0;
        boolean rings = n != null && ranking != null
            && QuietWindow.rings(ranking.getImportance(), ranking.matchesInterruptionFilter(), n.fullScreenIntent != null, n.category, false, summary);
        if (!rings || !window.tells(sbn.getPostTime()))
            return;
        Bundle extras = n.extras == null ? new Bundle() : n.extras;
        waited.add(sbn.getPackageName(), label(sbn.getPackageName(), extras));
        if (!window.isOpen())
            tellSoon();
    }

    /** What waited told a moment from now, once: one runnable for a window's batch. Any thread. */
    private void tellSoon()
    {
        worker.removeCallbacks(tell);
        worker.postDelayed(tell, TELL_SETTLE_MS);
    }

    /**
     * People's messages that waited, told once (B2): Rust's words ("Four
     * messages waited: Signal and WhatsApp."), posted with a sound
     * (HeldNotices.waited); counts only in the log. Nothing when none came
     * back. On the worker thread.
     */
    private void tell()
    {
        if (window.isOpen())
            return;
        HeldNotices.Waited batch = waited.take();
        if (batch.count == 0 || !connected)
            return;
        try {
            DoseAlarms.load(getApplicationContext());
            String answer = nativeShade("waited", batch.json().toString());
            if (answer == null || answer.isEmpty() || "null".equals(answer))
                return;
            HeldNotices.Told told = HeldNotices.Told.of(new JSONObject(answer));
            if (told.text.isEmpty())
                return;
            HeldNotices.waited(this, told, batch.onlyApp());
            // How many, never which nor from whom.
            Log.i(TAG, "Notes: " + batch.count + " message(s) that waited told once.");
        } catch (Throwable e) {
            Log.w(TAG, "Notes: the messages that waited were not told: " + e.getClass().getSimpleName());
        }
    }

    /** The count of the phone's starts, as Android keeps it (Settings.Global.BOOT_COUNT, Android 7 and later); -1 when it cannot say. */
    private int bootCount()
    {
        try {
            return Settings.Global.getInt(getContentResolver(), Settings.Global.BOOT_COUNT, -1);
        } catch (RuntimeException e) {
            return -1;
        }
    }

    /** The listener's own preferences, in its process. */
    private SharedPreferences listenerPrefs()
    {
        return getSharedPreferences(LISTENER, Context.MODE_PRIVATE);
    }

    /**
     * At a binding: the phone started since the last one (B3,
     * {@link HeldNotices#afterStart}): what Android lost looked for a minute
     * on, the ledger's marks kept until then; the first binding of this
     * Sioul: the count noted, nothing to compare with. On the worker thread.
     */
    private void started()
    {
        int count = bootCount();
        switch (HeldNotices.afterStart(listenerPrefs().getInt(BOOT, -1), count)) {
        case HeldNotices.NOTE_START:
            listenerPrefs().edit().putInt(BOOT, count).apply();
            break;
        case HeldNotices.LOOK:
            lostPending = true;
            worker.removeCallbacks(lost);
            worker.postDelayed(lost, LOST_AFTER_MS);
            break;
        default:
            break;
        }
    }

    /**
     * What Android lost of what Sioul held, after the phone started (B3):
     * the ledger's marks that Android neither holds nor shows, said once
     * (Rust's `shade`, "lost": how many, from which apps, never a word of a
     * message), then forgotten; the start noted, never looked at again.
     * Unbound meanwhile: looked for at the next binding. On the worker thread.
     */
    private void lost()
    {
        if (!connected)
            return;
        try {
            JSONArray snoozed = new JSONArray();
            JSONArray active = new JSONArray();
            StatusBarNotification[] held = getSnoozedNotifications();
            if (held != null)
                for (StatusBarNotification sbn : held)
                    snoozed.put(sbn.getKey());
            StatusBarNotification[] shown = getActiveNotifications();
            if (shown != null)
                for (StatusBarNotification sbn : shown)
                    active.put(sbn.getKey());
            DoseAlarms.load(getApplicationContext());
            String answer = nativeShade("lost", new JSONObject().put("snoozed", snoozed).put("active", active).toString());
            if (answer == null || answer.isEmpty() || "null".equals(answer))
                return;
            JSONObject said = new JSONObject(answer);
            HeldNotices.Told told = HeldNotices.Told.of(said);
            if (!told.text.isEmpty())
                HeldNotices.lost(this, told, HeldNotices.onlyApp(said.optJSONArray("packages")));
            listenerPrefs().edit().putInt(BOOT, bootCount()).apply();
            lostPending = false;
            // How many, never which nor from whom.
            Log.i(TAG, "Notes: after the phone started, " + said.optInt("count", 0) + " held notification(s) lost, told once.");
            lineNow();
        } catch (Throwable e) {
            // The marks no longer kept for it: the next binding of this start looks again.
            lostPending = false;
            Log.w(TAG, "Notes: what Android lost after the start was not looked for: " + e.getClass().getSimpleName());
        }
    }

    // ---------------------------------------------------------------- Sioul's files, heard from Rust

    /**
     * What a file Rust wrote moves (docs/android.md, "Java's files"), by its
     * logical path ("state/quiet.toml", "state/replies/due.jsonl"): "review"
     * for one of {@link #WATCHED} in the state, configuration, data or time
     * folders, "answer", "withdraw" or "review" for the replies' files; null
     * for any other. Rust asks the same of its own list before it tells
     * (appnotes.rs, `moves_what_is_held`; android/jvm-checks/KeptCheck.java
     * reads both). Names are opaque on a sealed profile's disk, so the files
     * are never watched there: Rust says each write.
     */
    static String heard(String name)
    {
        if (name == null)
            return null;
        int slash = name.lastIndexOf('/');
        String folder = slash < 0 ? "" : name.substring(0, slash);
        String file = name.substring(slash + 1);
        if (folder.equals("state/replies")) {
            if (DUE.equals(file))
                return "answer";
            if (WITHDRAW.equals(file))
                return "withdraw";
            if (ANSWERED.equals(file))
                return "review";
            return null;
        }
        if (!folder.equals("state") && !folder.equals("config") && !folder.equals("data") && !folder.equals("data/time"))
            return null;
        for (String watched : WATCHED)
            if (watched.equals(file))
                return "review";
        return null;
    }

    /**
     * Rust wrote a file that moves what is held (StepService.call "written",
     * in whichever of Sioul's processes wrote it): the listener told, in its
     * own process, by a broadcast to its receiver, never exported.
     */
    static void written(Context context, String name)
    {
        if (heard(name) == null)
            return;
        Intent intent = new Intent(FILES).setClass(context, Asked.class).putExtra("name", name);
        context.sendBroadcast(intent);
    }

    /** A file heard ({@link Asked}, {@link #heard}): what it moves worked out again once the writes settled, on the worker. */
    private void hear(String name)
    {
        String what = heard(name);
        if ("answer".equals(what)) {
            worker.removeCallbacks(answer);
            worker.postDelayed(answer, DUE_SETTLE_MS);
        } else if ("withdraw".equals(what)) {
            worker.removeCallbacks(withdraw);
            worker.postDelayed(withdraw, DUE_SETTLE_MS);
        } else if ("review".equals(what)) {
            worker.removeCallbacks(review);
            worker.postDelayed(review, SETTLE_MS);
        }
    }

    /**
     * The phone's texts watched (`watchTexts`); Sioul's own files are not
     * watched: Rust says each write of one that moves what is held
     * ({@link #written}).
     */
    private void watch()
    {
        unwatch();
        watchTexts();
    }

    /** The watches stopped. */
    private void unwatch()
    {
        try {
            if (textsArriving != null)
                getContentResolver().unregisterContentObserver(textsArriving);
            if (unlocked != null)
                unregisterReceiver(unlocked);
        } catch (RuntimeException e) {
            // Unregistered already.
        }
        textsArriving = null;
        unlocked = null;
    }

    /**
     * The phone's store of texts watched for a text arriving, and the phone
     * unlocked: each time, the held texts looked at again (`look`). A text
     * written into a conversation whose notification Sioul holds updates the
     * held record and posts nothing (AOSP's SnoozeHelper): the store's change,
     * a few seconds before its app updates its notification, is the one word
     * of it the listener gets. Without the texts' permission, only the unlock
     * and the notifications heard. On the worker.
     */
    private void watchTexts()
    {
        try {
            ContentObserver observer = new ContentObserver(worker) {
                @Override
                public void onChange(boolean self)
                {
                    worker.removeCallbacks(lookTexted);
                    worker.postDelayed(lookTexted, LOOK_SETTLE_MS);
                }
            };
            getContentResolver().registerContentObserver(Telephony.Sms.CONTENT_URI, true, observer);
            textsArriving = observer;
        } catch (RuntimeException e) {
            // No access to the texts (refused, or none on this phone): the unlock and the notifications heard still look.
            Log.i(TAG, "Notes: the texts' store is not watched: " + e.getClass().getSimpleName());
        }
        BroadcastReceiver receiver = new BroadcastReceiver() {
            @Override
            public void onReceive(Context context, Intent intent)
            {
                if (Intent.ACTION_USER_PRESENT.equals(intent.getAction()))
                    worker.post(() -> look("unlocked", true));
            }
        };
        IntentFilter filter = new IntentFilter(Intent.ACTION_USER_PRESENT);
        // Exported: SystemUI sends it; a protected broadcast, which no app can send.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU)
            registerReceiver(receiver, filter, Context.RECEIVER_EXPORTED);
        else
            registerReceiver(receiver, filter);
        unlocked = receiver;
    }

    /**
     * Whether the second look reads a held notification of this app: the
     * phone's SMS app, or one of the texting apps Sioul knows, never another
     * app's chats (the design of 25 November 2026, point 2; the review of 28
     * November 2026, F3). Pure (HeldCheck).
     *
     * @param pkg the notification's app
     * @param smsApp the phone's SMS app, "" for none
     * @param texting the texting apps Sioul knows
     * @return whether it is looked at
     */
    static boolean looksAt(String pkg, String smsApp, Set<String> texting)
    {
        return pkg != null && !pkg.isEmpty() && (pkg.equals(smsApp) || texting.contains(pkg));
    }

    /** The texting apps Sioul knows, as Rust lists them ("texting"), asked once; none when Rust does not answer. */
    private Set<String> textingApps()
    {
        if (texting != null)
            return texting;
        Set<String> apps = new HashSet<>();
        try {
            DoseAlarms.load(getApplicationContext());
            String answer = nativeShade("texting", "{}");
            JSONArray listed = answer == null || answer.isEmpty() || "null".equals(answer) ? null : new JSONObject(answer).optJSONArray("apps");
            for (int i = 0; listed != null && i < listed.length(); i++)
                if (!listed.optString(i, "").isEmpty())
                    apps.add(listed.optString(i));
            texting = apps;
        } catch (Throwable e) {
            // Rust that fails: the phone's SMS app alone this time, asked again at the next look.
            Log.w(TAG, "Notes: the texting apps were not said: " + e.getClass().getSimpleName());
        }
        return apps;
    }

    /**
     * The second look at held conversations (docs/android.md, "Never held"):
     * while the phone is in use, a texting app's conversation that Sioul holds
     * and whose newest message became a code comes now, held again for a
     * second as a release is, so that it is decided again as it stands
     * (Rust's `look`, sioul-app appnotes.rs: never the blocked's, never one
     * whose code is over; anything else stays held, its time untouched). When
     * a text arrived (`now`), at the unlock, and at most once a minute
     * otherwise; never with the screen off, when no code is asked, nor on
     * Android 9 and 10 (`fixed`). Only the texting apps' held notifications
     * (`looksAt`) are described to Rust, in memory, as `decide` reads them,
     * their conversations' records left as they are (no ranking, no
     * `remember`). On the worker.
     */
    private void look(String why, boolean now)
    {
        // Android 9 and 10 keep a held notification's first time: holding it again for a second brings
        // nothing back, so there is no second look there (the review of 28 November 2026, F4).
        if (!connected || fixed())
            return;
        long at = System.currentTimeMillis();
        if (!now && at >= lookedAt && at - lookedAt < LOOK_EVERY_MS)
            return;
        if (!Notices.inUse(getApplicationContext()))
            return;
        lookedAt = at;
        try {
            StatusBarNotification[] held = getSnoozedNotifications();
            JSONArray described = new JSONArray();
            Set<String> apps = textingApps();
            for (int i = 0; held != null && i < held.length; i++) {
                StatusBarNotification sbn = held[i];
                if (sbn != null && sbn.getNotification() != null && looksAt(sbn.getPackageName(), smsApp(), apps))
                    described.put(describe(sbn, null));
            }
            if (described.length() == 0)
                return;
            DoseAlarms.load(getApplicationContext());
            String answer = nativeShade("look", new JSONObject().put("held", described).put("why", why).toString());
            if (answer == null || answer.isEmpty() || "null".equals(answer))
                return;
            JSONObject looked = new JSONObject(answer);
            JSONArray release = looked.optJSONArray("release");
            for (int i = 0; release != null && i < release.length(); i++) {
                String key = release.optString(i, "");
                if (!key.isEmpty()) {
                    window.forget(key);
                    snooze(key, 1000);
                }
            }
            String line = looked.optString("line", "");
            if (!line.isEmpty())
                Log.i(TAG, line);
        } catch (Throwable e) {
            // Rust that fails, Android's service gone a moment: what is held stays as it was.
            Log.w(TAG, "Notes: the held texts were not looked at again: " + e.getClass().getSimpleName());
        }
    }

    // ---------------------------------------------------------------- read elsewhere

    /**
     * The SMS app's notifications of conversations read on another device,
     * or in Sioul's Texts, taken away from the phone's shade
     * (cancelNotification): Rust names them by the phone's own name for
     * each (`replies::notice`), and Java finds each among what Android shows
     * by that name (`Replies.live`), this phone's own profile only. The SMS
     * app's own unread mark stays: only the default SMS app may change the
     * SMS provider. Android then says each removed as Sioul's own
     * (REASON_LISTENER_CANCEL), which reads nothing more. On the worker thread.
     */
    private void withdraw()
    {
        if (!connected)
            return;
        try {
            DoseAlarms.load(getApplicationContext());
            String answer = nativeReply("withdraw", "{}");
            if (answer == null || answer.isEmpty() || "null".equals(answer))
                return;
            JSONArray names = new JSONObject(answer).optJSONArray("names");
            StatusBarNotification[] sbns = getActiveNotifications();
            if (names == null || names.length() == 0 || sbns == null)
                return;
            String[] packages = new String[sbns.length];
            String[] keys = new String[sbns.length];
            boolean[] own = new boolean[sbns.length];
            for (int i = 0; i < sbns.length; i++) {
                packages[i] = sbns[i] == null ? null : sbns[i].getPackageName();
                keys[i] = sbns[i] == null ? null : sbns[i].getKey();
                own[i] = sbns[i] != null && Process.myUserHandle().equals(sbns[i].getUser());
            }
            int taken = 0;
            for (int n = 0; n < names.length(); n++) {
                int found = Replies.live(packages, keys, own, names.optString(n, ""));
                if (found >= 0) {
                    cancelNotification(keys[found]);
                    taken++;
                }
            }
            // How many, never which.
            if (taken > 0)
                Log.i(TAG, "Notes: " + taken + " notification(s) of texts read elsewhere taken away.");
        } catch (Throwable e) {
            // Sioul's library that does not load, Rust that fails, the access taken back: the notifications stay.
            Log.w(TAG, "Notes: the notifications of texts read elsewhere stay: " + e.getClass().getSimpleName());
        }
    }

    // ---------------------------------------------------------------- replies from your computers

    /**
     * Each reply or Mark as read due now (handed over by the background
     * step, which decided it once): sent through its notification's own
     * action, or said why not ({@link #answerOne}); a step soon, so that what
     * became of it reaches your computers. On the worker thread.
     */
    private void answer()
    {
        if (!connected || Build.VERSION.SDK_INT < Build.VERSION_CODES.S)
            return;
        try {
            DoseAlarms.load(getApplicationContext());
            String answer = nativeReply("due", "{}");
            if (answer == null || answer.isEmpty() || "null".equals(answer))
                return;
            JSONArray due = new JSONObject(answer).optJSONArray("due");
            boolean said = false;
            for (int i = 0; due != null && i < due.length(); i++) {
                JSONObject one = due.optJSONObject(i);
                if (one != null)
                    said |= answerOne(one);
            }
            if (said)
                StepService.soon(getApplicationContext());
        } catch (Throwable e) {
            // Sioul's library that does not load, Rust that fails: nothing sent; the step says it in time.
            Log.e(TAG, "Replies: what is due could not be read; nothing was sent.", Plain.of(e));
        }
    }

    /**
     * One due: its notification found again live by the name the line gave
     * it, among what Android shows, then what Sioul holds, of this phone's
     * own profile; Rust's check that it is still the conversation answered;
     * its Reply (or Mark as read) chosen by what it means and refused when
     * it may not go; "taken" written and flushed; then sent once, as the
     * shade sends one. Whether anything was said to Rust.
     */
    private boolean answerOne(JSONObject due) throws JSONException
    {
        String key = due.optString("key", "");
        String notice = due.optString("notice", "");
        boolean fill = !"read".equals(due.optString("verb", ""));
        if (key.isEmpty() || notice.isEmpty())
            return false;
        StatusBarNotification live = null;
        boolean held = false;
        StatusBarNotification[][] lists = { getActiveNotifications(), getSnoozedNotifications() };
        for (int list = 0; list < lists.length && live == null; list++) {
            StatusBarNotification[] sbns = lists[list] == null ? new StatusBarNotification[0] : lists[list];
            String[] packages = new String[sbns.length];
            String[] keys = new String[sbns.length];
            boolean[] own = new boolean[sbns.length];
            for (int i = 0; i < sbns.length; i++) {
                packages[i] = sbns[i] == null ? null : sbns[i].getPackageName();
                keys[i] = sbns[i] == null ? null : sbns[i].getKey();
                own[i] = sbns[i] != null && Process.myUserHandle().equals(sbns[i].getUser());
            }
            int found = Replies.live(packages, keys, own, notice);
            if (found >= 0) {
                live = sbns[found];
                held = list == 1;
            }
        }
        if (live == null)
            return result(key, "gone", false, false);
        Ranking ranking = ranking(live.getKey());
        JSONObject checked = new JSONObject(nativeReply("check", new JSONObject().put("key", key).put("held", held).put("posted", describe(live, ranking)).toString()));
        if (!checked.optBoolean("go", false))
            return result(key, checked.optString("state", "gone"), false, held);
        boolean crossed = checked.optBoolean("crossed", false);
        List<Replies.Found> found = Replies.found(live.getNotification());
        boolean conversation = ranking != null && ranking.isConversation();
        Replies.Choice choice = Replies.choose(Replies.acts(found), conversation, live.getPackageName().equals(smsApp()));
        Replies.Act act = fill ? choice.reply : choice.read;
        KeyguardManager keyguard = getSystemService(KeyguardManager.class);
        String refused = Replies.refusal(act, fill, keyguard != null && keyguard.isDeviceLocked());
        if (!refused.isEmpty())
            return result(key, "none".equals(refused) ? (fill ? "no-reply" : "no-read") : refused, crossed, held);
        // "taken" first, flushed: after a crash, the doubt, never a second sending.
        JSONObject taken = new JSONObject(nativeReply("taken", new JSONObject().put("key", key).toString()));
        if (!taken.optBoolean("go", false))
            return taken.optBoolean("said", false);
        try {
            Replies.send(this, Replies.of(found, act), taken.optString("words", ""), fill);
            return result(key, "handed", crossed, held);
        } catch (PendingIntent.CanceledException e) {
            return result(key, "gone", crossed, held);
        } catch (RuntimeException e) {
            Log.w(TAG, "Replies: Android refused the sending: " + e.getClass().getSimpleName());
            return result(key, "failed", crossed, held);
        }
    }

    /** What became of one, said to Rust, which writes it (never the words); always true. */
    private boolean result(String key, String state, boolean crossed, boolean held) throws JSONException
    {
        nativeReply("result", new JSONObject().put("key", key).put("state", state).put("crossed", crossed).put("held", held).toString());
        // States only, in the phone's log: never a word, a name, an app.
        Log.i(TAG, "Replies: one " + state + (crossed ? ", crossing newer messages" : "") + (held ? ", among those held" : "") + ".");
        return true;
    }

    /** Whether do-not-disturb silences every text now (`textsSilenced`), as Android says it. */
    private boolean silencesTexts()
    {
        int filter = getCurrentInterruptionFilter();
        NotificationManager.Policy policy = null;
        if (filter == NotificationListenerService.INTERRUPTION_FILTER_PRIORITY && Build.VERSION.SDK_INT >= 35) {
            try {
                policy = getSystemService(NotificationManager.class).getConsolidatedNotificationPolicy();
            } catch (RuntimeException e) {
                policy = null;
            }
        }
        return policy == null ? textsSilenced(filter, false, 0, 0) : textsSilenced(filter, true, policy.priorityCategories, policy.priorityConversationSenders);
    }

    /**
     * Whether a filter silences every text (review of part 4, S-2). Android
     * ranks no held notification, so a held text cannot be asked whether it
     * would ring: "nothing" and "alarms only" silence every text; "priority"
     * only when its policy, as Android 15 and later give it in force
     * (`getConsolidatedNotificationPolicy`, Sioul's mode or yours), lets
     * neither messages nor conversations ring; an older Android's "priority"
     * may let starred contacts' texts ring, so it reads as not silenced, and
     * a text held then waits (docs/android.md). At posting, each text's own
     * ranking says it (`intercepted`).
     */
    static boolean textsSilenced(int filter, boolean known, int categories, int conversationSenders)
    {
        if (filter == NotificationListenerService.INTERRUPTION_FILTER_NONE || filter == NotificationListenerService.INTERRUPTION_FILTER_ALARMS)
            return true;
        if (filter != NotificationListenerService.INTERRUPTION_FILTER_PRIORITY || !known)
            return false;
        boolean texts = (categories & NotificationManager.Policy.PRIORITY_CATEGORY_MESSAGES) != 0;
        boolean conversations = (categories & NotificationManager.Policy.PRIORITY_CATEGORY_CONVERSATIONS) != 0 && conversationSenders != NotificationManager.Policy.CONVERSATION_SENDERS_NONE;
        return !texts && !conversations;
    }

    /** The ranking Android gives a notification now; null when it gives none (a held one). */
    private Ranking ranking(String key)
    {
        try {
            RankingMap rankings = getCurrentRanking();
            Ranking ranking = new Ranking();
            return rankings != null && rankings.getRanking(key, ranking) ? ranking : null;
        } catch (RuntimeException e) {
            return null;
        }
    }

    // ---------------------------------------------------------------- what Android says of a notification

    /** The notification as Rust reads it (crates/sioul-core/src/appnotes.rs, `Posted`). */
    @SuppressWarnings("deprecation")
    private JSONObject describe(StatusBarNotification sbn, Ranking ranking) throws JSONException
    {
        Notification n = sbn.getNotification();
        Bundle extras = n.extras == null ? new Bundle() : n.extras;
        String app = label(sbn.getPackageName(), extras);
        JSONObject out = new JSONObject();
        out.put("key", sbn.getKey());
        // Sioul's own by the name Rust knows (`appnotes::OWN`), under another application id too (apart.cmake).
        out.put("package", getPackageName().equals(sbn.getPackageName()) ? "com.aurelienpierre.sioul" : sbn.getPackageName());
        out.put("app", app);
        out.put("category", n.category == null ? "" : n.category);
        out.put("tag", sbn.getTag() == null ? "" : sbn.getTag());
        out.put("group", n.getGroup() == null ? "" : n.getGroup());
        out.put("summary", (n.flags & Notification.FLAG_GROUP_SUMMARY) != 0);
        out.put("full_screen", n.fullScreenIntent != null);
        out.put("template", text(extras, Notification.EXTRA_TEMPLATE));
        String title = text(extras, Notification.EXTRA_TITLE);
        String body = text(extras, Notification.EXTRA_TEXT);
        out.put("title", title);
        out.put("text", body);
        out.put("sub", text(extras, Notification.EXTRA_SUB_TEXT));
        out.put("big", text(extras, Notification.EXTRA_BIG_TEXT));
        JSONArray lines = new JSONArray();
        CharSequence[] textLines = extras.getCharSequenceArray(Notification.EXTRA_TEXT_LINES);
        if (textLines != null)
            for (CharSequence line : textLines)
                lines.put(line == null ? "" : line.toString());
        out.put("lines", lines);
        out.put("conversation", text(extras, Notification.EXTRA_CONVERSATION_TITLE));
        out.put("group_conversation", extras.getBoolean(Notification.EXTRA_IS_GROUP_CONVERSATION, false));
        String shortcut = n.getShortcutId() == null ? "" : n.getShortcutId();
        boolean conversation = false;
        if (ranking != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            conversation = ranking.isConversation();
            ShortcutInfo info = ranking.getConversationShortcutInfo();
            if (shortcut.isEmpty() && info != null && info.getId() != null)
                shortcut = info.getId();
        }
        out.put("shortcut", shortcut);
        out.put("is_conversation", conversation);
        String channel = n.getChannelId() == null ? "" : n.getChannelId();
        out.put("channel", channel);
        NotificationChannel given = ranking == null ? null : ranking.getChannel();
        out.put("channel_name", given == null || given.getName() == null ? "" : given.getName().toString());
        // The channel Android ranked it on, whose importance this is: a conversation's own (Android 11 and
        // later), not its app's, once the conversation was given one.
        out.put("ranked_channel", given == null || given.getId() == null ? "" : given.getId());
        // Its page in Android, for the tab: where a conversation Always through is marked important. Only
        // from a notification Android ranked: one held, described without its ranking (the second look),
        // would write its conversation as no conversation, on its own channel (the review of 28 November 2026, F3).
        if (ranking != null && !shortcut.trim().isEmpty())
            remember(this, sbn.getPackageName(), shortcut.trim(), channel, given, conversation, System.currentTimeMillis());
        boolean alerted = ranking != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q
            && ranking.getLastAudiblyAlertedMillis() > 0 && System.currentTimeMillis() - ranking.getLastAudiblyAlertedMillis() < ALERTED_MS;
        out.put("alerted", alerted);
        out.put("importance", ranking == null ? -1 : ranking.getImportance());
        out.put("intercepted", ranking != null && !ranking.matchesInterruptionFilter());
        out.put("redacted", redacted(title, body, app));
        out.put("sms_app", sbn.getPackageName().equals(smsApp()));
        boolean contacts = checkSelfPermission(Manifest.permission.READ_CONTACTS) == PackageManager.PERMISSION_GRANTED;
        // Whether the phone's address book was asked of who wrote (Rust's `Posted::contacts`): only then is a
        // number or an address it finds nowhere a stranger's; else nobody can tell, judged as a contact.
        out.put("contacts", contacts);
        out.put("messages", messages(extras, contacts));
        Object user = extras.getParcelable(Notification.EXTRA_MESSAGING_PERSON);
        if (user instanceof Person) {
            Person me = (Person) user;
            out.put("user", new JSONObject().put("name", me.getName() == null ? "" : me.getName().toString()).put("key", me.getKey() == null ? "" : me.getKey()));
        }
        out.put("people", people(extras, contacts));
        // For your computers, when its app sends to them (crates/sioul-core/src/phonemsgs.rs, `Extra`):
        // whether its app keeps it secret, when it was sent and posted, whether it shows a picture (never the picture).
        PhoneMessages.notice(out, n.visibility, n.when, sbn.getPostTime(), extras.containsKey(Notification.EXTRA_PICTURE) || extras.containsKey("android.pictureIcon"));
        // What it offers a reply from your computers (Replies.java): nothing for another profile's,
        // which the listener never answers; and what went through its Reply lately, the person's own
        // words, read by Rust in memory only, to tell a reply shown.
        boolean own = Process.myUserHandle().equals(sbn.getUser());
        out.put("offer", own ? Replies.offer(n, conversation, sbn.getPackageName().equals(smsApp())) : Replies.nothing());
        JSONArray history = new JSONArray();
        CharSequence[] sent = extras.getCharSequenceArray(Notification.EXTRA_REMOTE_INPUT_HISTORY);
        if (sent != null)
            for (CharSequence one : sent)
                if (one != null)
                    history.put(one.toString());
        out.put("history", history);
        return out;
    }

    /** A text of the extras, a CharSequence or a String; "" when none. */
    private static String text(Bundle extras, String key)
    {
        CharSequence value = extras.getCharSequence(key);
        return value == null ? "" : value.toString();
    }

    /**
     * A conversation's messages (MessagingStyle), each with its sender as the
     * app names them; the phone's address book asked about the last one's
     * sender only, the one Rust judges.
     */
    @SuppressWarnings("deprecation")
    private JSONArray messages(Bundle extras, boolean contacts) throws JSONException
    {
        JSONArray out = new JSONArray();
        Parcelable[] bundles = extras.getParcelableArray(Notification.EXTRA_MESSAGES);
        if (bundles == null)
            return out;
        List<Notification.MessagingStyle.Message> messages;
        try {
            messages = Notification.MessagingStyle.Message.getMessagesFromBundleArray(bundles);
        } catch (RuntimeException | LinkageError e) {
            return out;
        }
        int last = -1;
        for (int i = 0; i < messages.size(); i++)
            if (messages.get(i).getSenderPerson() != null)
                last = i;
        for (int i = 0; i < messages.size(); i++) {
            Notification.MessagingStyle.Message message = messages.get(i);
            JSONObject one = new JSONObject();
            one.put("text", message.getText() == null ? "" : message.getText().toString());
            // When it was sent, and whether it is a picture (its address stays here): for your computers.
            PhoneMessages.message(one, message.getTimestamp(), message.getDataMimeType());
            Person sender = message.getSenderPerson();
            if (sender != null)
                one.put("sender", person(sender.getName(), sender.getKey(), sender.getUri(), sender.isBot(), contacts && i == last));
            out.put(one);
        }
        return out;
    }

    /**
     * The people a notification names (EXTRA_PEOPLE_LIST), and the older
     * addresses (EXTRA_PEOPLE); the phone's address book asked about the
     * first only, the one Rust judges when no message names a sender.
     */
    @SuppressWarnings("deprecation")
    private JSONArray people(Bundle extras, boolean contacts) throws JSONException
    {
        JSONArray out = new JSONArray();
        ArrayList<Person> people = extras.getParcelableArrayList(Notification.EXTRA_PEOPLE_LIST);
        if (people != null)
            for (Person p : people)
                if (p != null)
                    out.put(person(p.getName(), p.getKey(), p.getUri(), p.isBot(), contacts && out.length() == 0));
        String[] older = extras.getStringArray(Notification.EXTRA_PEOPLE);
        if (older != null)
            for (String uri : older)
                if (uri != null && !uri.isEmpty())
                    out.put(person(null, null, uri, false, contacts && out.length() == 0));
        return out;
    }

    /**
     * A person, with what the phone's address book says of them when Sioul
     * may read it: a contact's lookup address, a number (tel:) or an address
     * (mailto:) resolved to the contact's numbers and addresses, so that Rust
     * counts them as someone you know; a name alone, the numbers of the one
     * contact of that name (`by_name`: counted only for apps that name people
     * as the address book does, Rust decides). Found nowhere, nothing is
     * added: Rust then takes the number or the address for a stranger's,
     * since it knows the address book was asked ("contacts").
     */
    private JSONObject person(CharSequence name, String key, String uri, boolean bot, boolean contacts) throws JSONException
    {
        JSONObject out = new JSONObject();
        String named = name == null ? "" : name.toString();
        out.put("name", named);
        out.put("key", key == null ? "" : key);
        out.put("uri", uri == null ? "" : uri);
        out.put("bot", bot);
        if (!contacts)
            return out;
        String[] asked = lookup(uri, named);
        if (asked == null)
            return out;
        long id;
        switch (asked[0]) {
            case LOOKUP_LINK:
                id = contactOfLookup(asked[1]);
                break;
            case LOOKUP_NUMBER:
                id = contactOfNumber(asked[1]);
                break;
            case LOOKUP_EMAIL:
                id = contactOfEmail(asked[1]);
                break;
            default:
                id = contactOfName(asked[1]);
                break;
        }
        if (id < 0)
            return out;
        boolean byName = LOOKUP_NAME.equals(asked[0]);
        out.put(byName ? "by_name" : "numbers", data(id, ContactsContract.CommonDataKinds.Phone.CONTENT_URI, ContactsContract.CommonDataKinds.Phone.CONTACT_ID, ContactsContract.CommonDataKinds.Phone.NUMBER));
        out.put(byName ? "emails_by_name" : "emails", data(id, ContactsContract.CommonDataKinds.Email.CONTENT_URI, ContactsContract.CommonDataKinds.Email.CONTACT_ID, ContactsContract.CommonDataKinds.Email.ADDRESS));
        return out;
    }

    /** {@link #lookup}'s kinds: a contact's lookup address, a number, an address, a name alone. */
    static final String LOOKUP_LINK = "link";
    static final String LOOKUP_NUMBER = "number";
    static final String LOOKUP_EMAIL = "email";
    static final String LOOKUP_NAME = "name";

    /**
     * What the phone's address book is asked of a person, from what their app
     * gives ({@link #person}): {@link #LOOKUP_LINK} and a contact's lookup
     * address; {@link #LOOKUP_NUMBER} and the number of a tel: address,
     * decoded ("tel:%2B33…" is "+33…"); {@link #LOOKUP_EMAIL} and the address
     * of a mailto: one, decoded, in lower case, its query left aside;
     * {@link #LOOKUP_NAME} and the name, when the app gives a name alone;
     * null when nothing can be asked. Pure: the JVM checks hold it (ModeCheck).
     *
     * @param uri the person's address as the app gives it, or null
     * @param name the person's name as the app gives it, or null
     * @return the kind and what is asked, or null
     */
    static String[] lookup(String uri, String name)
    {
        String address = uri == null ? "" : uri.trim();
        String named = name == null ? "" : name.trim();
        if (address.startsWith("content://com.android.contacts/"))
            return new String[] { LOOKUP_LINK, address };
        if (address.startsWith("tel:")) {
            String number = decoded(address.substring(4)).trim();
            return number.isEmpty() ? null : new String[] { LOOKUP_NUMBER, number };
        }
        if (address.startsWith("mailto:")) {
            String email = address.substring(7);
            int query = email.indexOf('?');
            email = decoded(query < 0 ? email : email.substring(0, query)).trim().toLowerCase(Locale.ROOT);
            return email.isEmpty() ? null : new String[] { LOOKUP_EMAIL, email };
        }
        if (address.isEmpty() && !named.isEmpty())
            return new String[] { LOOKUP_NAME, named };
        return null;
    }

    /** "%2B262639980101" is "+262639980101": what an address keeps encoded, as UTF-8; a broken escape kept as it is. */
    static String decoded(String text)
    {
        byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream(bytes.length);
        for (int i = 0; i < bytes.length; i++) {
            if (bytes[i] == '%' && i + 2 < bytes.length) {
                int high = Character.digit(bytes[i + 1], 16);
                int low = Character.digit(bytes[i + 2], 16);
                if (high >= 0 && low >= 0) {
                    out.write(high * 16 + low);
                    i += 2;
                    continue;
                }
            }
            out.write(bytes[i]);
        }
        return new String(out.toByteArray(), StandardCharsets.UTF_8);
    }

    /** The contact holding this number, as the phone's own lookup matches numbers (PhoneLookup); -1 when none. */
    private long contactOfNumber(String number)
    {
        Uri asked = Uri.withAppendedPath(ContactsContract.PhoneLookup.CONTENT_FILTER_URI, Uri.encode(number));
        try (Cursor c = getContentResolver().query(asked, new String[] { ContactsContract.PhoneLookup._ID }, null, null, null)) {
            return c != null && c.moveToFirst() ? c.getLong(0) : -1;
        } catch (RuntimeException e) {
            return -1;
        }
    }

    /** The contact holding this address (the address book's lookup of addresses); -1 when none. */
    private long contactOfEmail(String email)
    {
        Uri asked = Uri.withAppendedPath(ContactsContract.CommonDataKinds.Email.CONTENT_LOOKUP_URI, Uri.encode(email));
        try (Cursor c = getContentResolver().query(asked, new String[] { ContactsContract.CommonDataKinds.Email.CONTACT_ID }, null, null, null)) {
            return c != null && c.moveToFirst() ? c.getLong(0) : -1;
        } catch (RuntimeException e) {
            return -1;
        }
    }

    /** The contact a lookup address names; -1 when none. */
    private long contactOfLookup(String uri)
    {
        try {
            Uri contact = ContactsContract.Contacts.lookupContact(getContentResolver(), Uri.parse(uri));
            if (contact == null)
                return -1;
            try (Cursor c = getContentResolver().query(contact, new String[] { ContactsContract.Contacts._ID }, null, null, null)) {
                return c != null && c.moveToFirst() ? c.getLong(0) : -1;
            }
        } catch (RuntimeException e) {
            return -1;
        }
    }

    /** The one contact with exactly this name; -1 when none, or when several share it. */
    private long contactOfName(String name)
    {
        try (Cursor c = getContentResolver().query(ContactsContract.Contacts.CONTENT_URI, new String[] { ContactsContract.Contacts._ID },
                                                    ContactsContract.Contacts.DISPLAY_NAME + " = ?", new String[] { name }, null)) {
            if (c == null || c.getCount() != 1 || !c.moveToFirst())
                return -1;
            return c.getLong(0);
        } catch (RuntimeException e) {
            return -1;
        }
    }

    /** A contact's numbers or addresses. */
    private JSONArray data(long id, Uri table, String contact, String column)
    {
        JSONArray out = new JSONArray();
        try (Cursor c = getContentResolver().query(table, new String[] { column }, contact + " = ?", new String[] { Long.toString(id) }, null)) {
            while (c != null && c.moveToNext()) {
                String value = c.getString(0);
                if (value != null && !value.trim().isEmpty())
                    out.put(value.trim());
            }
        } catch (RuntimeException e) {
            // Not readable: nothing known.
        }
        return out;
    }

    /** The app's name as the phone shows it, kept; else the one its notification carries; else its package. */
    @SuppressWarnings("deprecation")
    private String label(String pkg, Bundle extras)
    {
        String known = labels.get(pkg);
        if (known != null)
            return known;
        PackageManager packages = getPackageManager();
        String label = pkg;
        try {
            label = packages.getApplicationLabel(packages.getApplicationInfo(pkg, 0)).toString();
        } catch (PackageManager.NameNotFoundException e) {
            // Not visible to Sioul (Android 11's package visibility): the notification's own copy of it.
            Object info = extras.get("android.appInfo");
            if (info instanceof ApplicationInfo)
                label = ((ApplicationInfo) info).loadLabel(packages).toString();
        }
        labels.put(pkg, label);
        return label;
    }

    /**
     * Whether Android gave Sioul a redacted copy (Android 15, for a
     * notification its assistant judged sensitive: a code): its title is the
     * app's name and its text Android's own words for it.
     */
    private boolean redacted(String title, String text, String app)
    {
        if (redactedWords == null) {
            Resources system = Resources.getSystem();
            int id = system.getIdentifier(REDACTED, "string", "android");
            redactedWords = id == 0 ? "" : system.getString(id);
        }
        return !redactedWords.isEmpty() && redactedWords.contentEquals(text) && app.contentEquals(title);
    }

    /** The phone's default SMS app, asked again each minute at most. */
    private String smsApp()
    {
        long now = System.currentTimeMillis();
        if (now - smsAppAt > 60_000) {
            String found = null;
            try {
                found = Telephony.Sms.getDefaultSmsPackage(this);
            } catch (RuntimeException e) {
                // No telephony on this device.
            }
            smsApp = found == null ? "" : found;
            smsAppAt = now;
        }
        return smsApp;
    }
}
