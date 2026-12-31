// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.app.AlarmManager;
import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.widget.RemoteViews;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.util.Locale;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * Sioul's cards on the home screen (docs/android.md, "The card on the home
 * screen"). The full card (HomeCardToday): today first, the date and the
 * weather; then what the Porch has for you, a dose due, a code you asked for,
 * reminders, the calls declined, two events at once; then Now, what now is
 * for and the next step. The mail card (HomeCardMail) and the agenda card
 * (HomeCardAgenda): a list that scrolls (HomeCardRows, through
 * HomeCardService), the Porch's latest messages, or the coming events, day by
 * day. Rust writes what they say (crates/sioul-app/src/homecard.rs) in
 * Sioul's state folder, ahead, in frames: one per change of time until the
 * end of tomorrow, since Android freezes Sioul in the background; the weather
 * hour by hour. Here: the frame and the hour for now, drawn again at the next
 * change (a frame's end, an hour, a code expiring, a dose, a reminder, an
 * event over, midnight) by an alarm that wakes nothing, and whenever Rust
 * says so (HOME_CARD, sent through android/main.cpp's
 * sioul_android_broadcast). No Rust, no network: cards drawn from a file. A
 * tap opens Sioul: as by its icon on the card itself and on the weather; on
 * a code, a dose, a call, the Porch; on a reminder, what it is about; on the
 * step, Now; in a list, the Porch, a message on it, the Agenda or an event in
 * it (HomeCardOpener). No button does anything else. This class draws all three,
 * and has the list card (HomeCardList) draw itself.
 */
public class HomeCard extends AppWidgetProvider
{
    static final String DRAW = "com.aurelienpierre.sioul.action.HOME_CARD";
    /** What a card shows: everything, its messages alone, its events alone, a note or a task's list (HomeCardList). */
    static final String ALL = "all", MAIL = "mail", AGENDA = "agenda", LIST = "list";
    /** The card as Rust wrote it last, among Java's sealed files (Kept; homecard.rs hands it at each change). */
    static final String FILE = "home-card.json";
    /** A tap on the card, kept sealed for the window (homecard.rs's `opened` takes it through Kept). */
    static final String OPENED = "home-card-opened";
    /** A tap's address: {@code "sioul-card:porch"}, {@code "sioul-card:mail/<its file>"}… */
    static final String SCHEME = "sioul-card";
    /** The kinds of cards, by their providers. */
    private static final Class<?>[] PROVIDERS = { HomeCard.class, HomeCardMail.class, HomeCardAgenda.class, HomeCardList.class };
    private static final String[] KINDS = { ALL, MAIL, AGENDA, LIST };

    /** What this card shows; the mail and agenda cards say theirs. */
    String kind()
    {
        return ALL;
    }

    /**
     * Every broadcast of the cards (a drawing Rust or the alarm asks, the
     * launcher's update, a card resized, added or removed) handled on the
     * drawings' thread ({@link #inOrder}), the broadcast held open meanwhile
     * (goAsync) and let go after {@link #LET_GO_MS} at most: Android's main
     * thread, which delivers the screen's touches, only hands it over. Each
     * drawing reads the card Rust wrote, which Kept opens with the KeyStore
     * under its file lock (10 to 40 ms, about each minute while the card
     * changes).
     */
    @Override
    public void onReceive(final Context context, final Intent intent)
    {
        final PendingResult broadcast = goAsync();
        final AtomicBoolean finished = new AtomicBoolean();
        final Runnable letGo = () -> {
            if (broadcast != null && finished.compareAndSet(false, true))
                broadcast.finish();
        };
        final Handler main = new Handler(Looper.getMainLooper());
        main.postDelayed(letGo, LET_GO_MS);
        inOrder(() -> {
            try {
                String action = intent.getAction();
                if (DRAW.equals(action) || Intent.ACTION_BOOT_COMPLETED.equals(action) || Intent.ACTION_MY_PACKAGE_REPLACED.equals(action))
                    drawAll(context.getApplicationContext());
                else
                    super.onReceive(context, intent);
            } catch (RuntimeException e) {
                Log.e(DoseAlarms.TAG, "Home card: a broadcast not handled", Plain.of(e));
            } finally {
                main.removeCallbacks(letGo);
                letGo.run();
            }
        });
    }

    /** How long a broadcast of the cards is held open at most: let go before Android's ten seconds for one in the foreground. */
    static final long LET_GO_MS = 8_000;

    /**
     * The drawings' one thread ("sioul-home-card", gone after ten idle
     * seconds): every drawing, one after the other, so that none overtakes a
     * later one with an older card.
     */
    private static final ThreadPoolExecutor DRAWINGS = new ThreadPoolExecutor(0, 1, 10, TimeUnit.SECONDS, new LinkedBlockingQueue<Runnable>(), work -> new Thread(work, "sioul-home-card"));

    /** `work` on the drawings' thread, after those handed before it. */
    static void inOrder(Runnable work)
    {
        DRAWINGS.execute(work);
    }

    /** On the drawings' thread, from {@link #onReceive}. */
    @Override
    public void onUpdate(Context context, AppWidgetManager manager, int[] ids)
    {
        draw(context.getApplicationContext(), manager, ids, kind());
    }

    /** On the drawings' thread, from {@link #onReceive}. */
    @Override
    public void onAppWidgetOptionsChanged(Context context, AppWidgetManager manager, int id, Bundle options)
    {
        draw(context.getApplicationContext(), manager, new int[] { id }, kind());
    }

    /** On the drawings' thread, from {@link #onReceive}. */
    @Override
    public void onDisabled(Context context)
    {
        // This kind's last card gone: the next drawing only while a card of another kind is left.
        drawAll(context.getApplicationContext());
    }

    /**
     * The card before Sioul wrote one, in Sioul's two languages by the phone's
     * (as {@link DoseAlarms#words}); every other word is Rust's.
     */
    static String empty()
    {
        return "fr".equals(Locale.getDefault().getLanguage()) ? "Ouvrez Sioul pour remplir cette carte." : "Open Sioul to fill this card.";
    }

    /** Every card on the home screens drawn again, of every kind; none, the next drawing let go. */
    static void drawAll(Context context)
    {
        AppWidgetManager manager = AppWidgetManager.getInstance(context);
        boolean any = false;
        for (int i = 0; i < PROVIDERS.length; i++) {
            int[] ids = manager.getAppWidgetIds(new ComponentName(context, PROVIDERS[i]));
            if (ids == null || ids.length == 0)
                continue;
            any = true;
            draw(context, manager, ids, KINDS[i]);
        }
        if (!any)
            schedule(context, Long.MAX_VALUE);
    }

    /**
     * Cards of one kind drawn, the lists read again (HomeCardRows), and the
     * next drawing set: the same for every kind, made from the same file.
     */
    @SuppressWarnings("deprecation") // notifyAppWidgetViewDataChanged: a list's factory, the only way before Android 12.
    private static void draw(Context context, AppWidgetManager manager, int[] ids, String kind)
    {
        // A list card: from its own file, changed by what it shows alone, never by the time.
        if (LIST.equals(kind)) {
            HomeCardList.draw(context, manager, ids);
            return;
        }
        long now = System.currentTimeMillis();
        JSONObject card = read(context);
        HomeCardToday.Lines lines = HomeCardToday.Lines.of(card, now);
        for (int id : ids) {
            try {
                Bundle options = manager.getAppWidgetOptions(id);
                manager.updateAppWidget(id, ALL.equals(kind) ? HomeCardToday.views(context, lines, options) : views(context, kind, id));
            } catch (RuntimeException e) {
                Log.e(DoseAlarms.TAG, "Home card: not drawn", Plain.of(e));
            }
        }
        if (!ALL.equals(kind)) {
            try {
                manager.notifyAppWidgetViewDataChanged(ids, R.id.sioul_home_card_list);
            } catch (RuntimeException e) {
                Log.e(DoseAlarms.TAG, "Home card: its list not read again", Plain.of(e));
            }
        }
        schedule(context, Math.min(lines.next, HomeCardRows.nextChange(card, now)));
    }

    // ---------------------------------------------------------------- what Rust wrote

    /** The card Rust wrote last; none before Sioul's first start, or one that does not read. */
    static JSONObject read(Context context)
    {
        String text = Kept.text(new File(Kept.folder(context), FILE));
        try {
            return text == null ? null : new JSONObject(text);
        } catch (JSONException e) {
            return null;
        }
    }

    /**
     * A card's frames: "times" from version 3, "frames" before (an older
     * Sioul's Java reads "frames" alone, finds none in a card of version 3,
     * and says its "beyond": "Open Sioul to bring this card up to date.").
     */
    static JSONArray frames(JSONObject card)
    {
        return card == null ? null : card.optJSONArray(card.optInt("v") >= 3 ? "times" : "frames");
    }

    /** The frame for now; before the first (the clock set back), the first; past the last, none. */
    static JSONObject frame(JSONArray frames, long now)
    {
        for (int i = 0; frames != null && i < frames.length(); i++) {
            JSONObject frame = frames.optJSONObject(i);
            if (frame == null)
                continue;
            if (i == 0 && now < frame.optLong("from"))
                return frame;
            if (frame.optLong("from") <= now && now < frame.optLong("until"))
                return frame;
        }
        return null;
    }

    // ---------------------------------------------------------------- drawn

    /**
     * A mail card or an agenda card: its list (HomeCardRows, one factory per
     * card, its address naming the card and its kind).
     */
    @SuppressWarnings("deprecation") // setRemoteAdapter(int, Intent): the only way before Android 12.
    private static RemoteViews views(Context context, String kind, int id)
    {
        RemoteViews views = new RemoteViews(context.getPackageName(), R.layout.sioul_home_card);
        views.setOnClickPendingIntent(android.R.id.background, launch(context));
        Intent rows = new Intent(context, HomeCardService.class).putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id).putExtra(HomeCardService.KIND, kind);
        // Its own address, so that Android keeps one factory per card.
        rows.setData(Uri.parse(rows.toUri(Intent.URI_INTENT_SCHEME)));
        views.setRemoteAdapter(R.id.sioul_home_card_list, rows);
        // A row tapped: its address filled into this one (HomeCardRows), for HomeCardOpener.
        views.setPendingIntentTemplate(R.id.sioul_home_card_list, template(context));
        return views;
    }

    // ---------------------------------------------------------------- taps

    /** Sioul, as by its icon. */
    static PendingIntent launch(Context context)
    {
        Intent sioul = context.getPackageManager().getLaunchIntentForPackage(context.getPackageName());
        if (sioul == null)
            return null;
        return PendingIntent.getActivity(context, 0, sioul.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED),
                                         PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    /**
     * Sioul on the Porch, on Now, on what a reminder is about: through
     * HomeCardOpener, which keeps the tap for Rust. Each address its own
     * pending intent (Android tells them apart by their data).
     */
    static PendingIntent opener(Context context, String where)
    {
        Intent open = new Intent(context, HomeCardOpener.class).setData(Uri.fromParts(SCHEME, where, null)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        return PendingIntent.getActivity(context, where.startsWith("now") ? 2 : 1, open, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    /**
     * The list's taps: HomeCardOpener, each row's address filled in
     * (HomeCardRows). Mutable for that alone, from Android 12 where it must be
     * said; its class is fixed, so a row can only say where Sioul opens.
     */
    private static PendingIntent template(Context context)
    {
        Intent open = new Intent(context, HomeCardOpener.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        int mutable = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ? PendingIntent.FLAG_MUTABLE : 0;
        return PendingIntent.getActivity(context, 3, open, mutable | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    /**
     * A tap kept for Rust (homecard.rs, `opened`), which takes it when the
     * window comes up: {"open": "porch" | "now" | "mail" | "agenda" | "event"
     * | "reminder" | "list", "uid" (a step's), "key" (a message's or an event's
     * file, a reminder's address: "sioul:task/…", what a list card shows:
     * "note/…", "task/…"), "line" (a list card's), "at"}. Nothing read nor written
     * on the caller's thread (Android's main thread): the tap is handed to
     * Kept, which writes it on a thread of its own ({@link Kept#writeTextSoon}).
     */
    static void opened(Context context, Intent intent)
    {
        Uri address = intent == null ? null : intent.getData();
        if (address == null || !SCHEME.equals(address.getScheme()))
            return;
        String where = address.getSchemeSpecificPart();
        if (where == null)
            where = "";
        JSONObject tap = tap(where, System.currentTimeMillis());
        if (tap == null)
            return;
        // Written on a thread of its own: Rust's reading in this process has it at once (Kept's « soon »).
        if (!Kept.writeTextSoon(context, OPENED, tap.toString()))
            Log.w(DoseAlarms.TAG, "Home card: the tap could not be kept.");
    }

    /** A tap's address as Rust reads it, tapped at `at` (Unix ms). Pure: ListCardCheck. */
    static JSONObject tap(String where, long at)
    {
        String open = "porch", uid = "", key = "";
        int line = -1;
        if (where.startsWith("now")) {
            open = "now";
            uid = where.startsWith("now/") ? where.substring(4) : "";
        } else if (where.startsWith("mail/")) {
            open = "mail";
            key = where.substring(5);
        } else if (where.startsWith("event/")) {
            open = "event";
            key = where.substring(6);
        } else if (where.startsWith("reminder/")) {
            open = "reminder";
            key = where.substring(9);
        } else if (where.equals("agenda")) {
            open = "agenda";
        } else if (where.startsWith("list/") && where.indexOf('/', 5) > 0) {
            // HomeCardList.address: its line, then what the card shows.
            open = "list";
            int end = where.indexOf('/', 5);
            key = where.substring(end + 1);
            try {
                line = Integer.parseInt(where.substring(5, end));
            } catch (NumberFormatException e) {
                line = -1;
            }
        }
        JSONObject tap = new JSONObject();
        try {
            tap.put("open", open);
            tap.put("uid", uid);
            tap.put("key", key);
            if (open.equals("list"))
                tap.put("line", line);
            tap.put("at", at);
        } catch (JSONException e) {
            return null;
        }
        return tap;
    }

    // ---------------------------------------------------------------- drawn again

    /**
     * The cards drawn again at `at`, when a frame ends, a code expires, a dose
     * comes or goes, the age is to be said, an event is over, or a day's or a
     * message's name changes at midnight: one alarm for every card, that wakes
     * nothing (the cards are drawn when the phone is next awake), on time when
     * Android allows Sioul exact alarms (the doses' "Alarms &amp; reminders"),
     * else within a few minutes. Long.MAX_VALUE: none.
     */
    private static void schedule(Context context, long at)
    {
        AlarmManager alarms = context.getSystemService(AlarmManager.class);
        PendingIntent redraw = PendingIntent.getBroadcast(context, 0, new Intent(context, HomeCard.class).setAction(DRAW),
                                                          PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        if (at == Long.MAX_VALUE) {
            alarms.cancel(redraw);
            return;
        }
        try {
            if (DoseAlarms.exact(context)) {
                alarms.setExact(AlarmManager.RTC, at, redraw);
                return;
            }
        } catch (SecurityException e) {
            // Taken back between the question and the alarm.
        }
        alarms.setWindow(AlarmManager.RTC, at, 5 * 60 * 1000L, redraw);
    }
}
