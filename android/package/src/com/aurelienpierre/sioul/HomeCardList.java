// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.util.Log;
import android.view.View;
import android.widget.RemoteViews;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;

/**
 * Sioul's list card on the home screen (docs/android.md, "The list card"): one
 * note, or one task's notes, a row for each of its lines, a box ticked by a tap
 * anywhere on its row. Each card shows its own, chosen when it is placed
 * (HomeCardListChooser) or put there from the note's menu in Sioul. Drawn from
 * what Rust wrote (crates/sioul-app/src/listcard.rs), without Rust; a tap goes
 * to CardPress, which flips the box on the card at once ({@link #flip}) and
 * asks Rust to change its file. A row without a box, and the title, open the
 * note there; so do two quick taps on a box, which leave it as it was.
 */
public final class HomeCardList extends HomeCard
{
    /** The cards as Rust wrote them last, among Java's sealed files. */
    static final String CARDS = "list-cards.json";
    /** A row tapped, and a card placed from Sioul: actions of {@link CardPress}. */
    static final String TAP = "com.aurelienpierre.sioul.action.LIST_TAP";
    static final String PINNED = "com.aurelienpierre.sioul.action.LIST_PINNED";
    /** What a row fills in: its line in the file, whether a tap ticks it, the text's stamp, what the card shows. */
    static final String LINE = "line", BOX = "box", STAMP = "stamp", KEY = "key";

    @Override
    String kind()
    {
        return LIST;
    }

    /** Cards taken off the home screen: what they showed is forgotten. */
    @Override
    public void onDeleted(Context context, int[] ids)
    {
        final Context app = context.getApplicationContext();
        final JSONArray gone = new JSONArray();
        for (int id : ids)
            gone.put(id);
        new Thread(() -> {
            try {
                ask(app, new JSONObject().put("do", "gone").put("cards", gone));
            } catch (JSONException e) {
                // Numbers in a list: never.
            }
        }, "sioul-list-card").start();
    }

    // ---------------------------------------------------------------- what Rust wrote

    /** Every card, as Rust wrote them; none before the first was placed. */
    static JSONObject whole(Context context)
    {
        String text = Kept.text(new File(Kept.folder(context), CARDS));
        try {
            return text == null ? null : new JSONObject(text);
        } catch (JSONException e) {
            return null;
        }
    }

    /** The card `id` in what Rust wrote; none when nothing was chosen for it yet. Pure. */
    static JSONObject card(JSONObject whole, int id)
    {
        JSONObject cards = whole == null ? null : whole.optJSONObject("cards");
        return cards == null ? null : cards.optJSONObject(String.valueOf(id));
    }

    // ---------------------------------------------------------------- drawn

    @SuppressWarnings("deprecation") // setRemoteAdapter(int, Intent), notifyAppWidgetViewDataChanged: the only way before Android 12.
    static void draw(Context context, AppWidgetManager manager, int[] ids)
    {
        JSONObject whole = whole(context);
        for (int id : ids) {
            try {
                manager.updateAppWidget(id, views(context, whole, id));
            } catch (RuntimeException e) {
                Log.e(DoseAlarms.TAG, "List card: not drawn", Plain.of(e));
            }
        }
        rowsAgain(manager, ids);
    }

    @SuppressWarnings("deprecation")
    private static void rowsAgain(AppWidgetManager manager, int[] ids)
    {
        try {
            manager.notifyAppWidgetViewDataChanged(ids, R.id.sioul_home_card_list);
        } catch (RuntimeException e) {
            Log.e(DoseAlarms.TAG, "List card: its rows not read again", Plain.of(e));
        }
    }

    @SuppressWarnings("deprecation")
    private static RemoteViews views(Context context, JSONObject whole, int id)
    {
        RemoteViews views = new RemoteViews(context.getPackageName(), R.layout.sioul_home_card_list);
        JSONObject card = card(whole, id);
        boolean choose = card == null || card.optBoolean("gone");
        String title = card == null ? "" : card.optString("title");
        String line = card == null ? choose(whole) : card.optString("line");
        views.setTextViewText(R.id.sioul_home_card_title, title);
        views.setViewVisibility(R.id.sioul_home_card_title, title.isEmpty() ? View.GONE : View.VISIBLE);
        views.setTextViewText(R.id.sioul_home_card_said, line);
        views.setViewVisibility(R.id.sioul_home_card_said, line.isEmpty() ? View.GONE : View.VISIBLE);
        // Its title opens what it shows; a card with nothing to show, the chooser.
        PendingIntent open = choose ? chooser(context, id) : opener(context, address(card.optString("key"), -1));
        views.setOnClickPendingIntent(android.R.id.background, open);
        Intent rows = new Intent(context, HomeCardService.class).putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id).putExtra(HomeCardService.KIND, LIST);
        rows.setData(Uri.parse(rows.toUri(Intent.URI_INTENT_SCHEME)));
        views.setRemoteAdapter(R.id.sioul_home_card_list, rows);
        views.setPendingIntentTemplate(R.id.sioul_home_card_list, taps(context, id));
        return views;
    }

    /** "Tap to choose…" as Rust says it; before it wrote anything, in the phone's language. */
    static String choose(JSONObject whole)
    {
        JSONObject words = whole == null ? null : whole.optJSONObject("words");
        String said = words == null ? "" : words.optString("choose");
        if (!said.isEmpty())
            return said;
        return "fr".equals(Locale.getDefault().getLanguage()) ? "Touchez pour choisir une note ou une tâche." : "Tap to choose a note or a task.";
    }

    /** Where a tap opens Sioul, as {@link HomeCard#tap} reads it: "list/", the line (-1, the whole), "/", what the card shows. */
    static String address(String key, int line)
    {
        return "list/" + line + "/" + key;
    }

    /**
     * The rows' taps: CardPress, each row filling in its line and what a tap
     * there does. Mutable for that alone; its class and its card are fixed.
     * The card's number is in its address, which keeps each card its own.
     */
    private static PendingIntent taps(Context context, int id)
    {
        Intent tap = new Intent(context, CardPress.class).setAction(TAP).setData(Uri.fromParts(SCHEME, "tap/" + id, null)).putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id);
        int mutable = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ? PendingIntent.FLAG_MUTABLE : 0;
        return PendingIntent.getService(context, 0, tap, mutable | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    private static PendingIntent chooser(Context context, int id)
    {
        Intent choose = new Intent(context, HomeCardListChooser.class).setData(Uri.fromParts(SCHEME, "choose/" + id, null))
                            .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        return PendingIntent.getActivity(context, 0, choose, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    // ---------------------------------------------------------------- a box, flipped at once

    /** Boxes tapped and not written yet, by card: the text's stamp they were tapped at, and each line's mark. */
    private static final Map<Integer, Flips> FLIPS = new HashMap<>();

    /** The boxes of one card flipped on the screen while Rust writes them. Pure: ListCardCheck. */
    static final class Flips
    {
        final String stamp;
        final Map<Integer, String> marks = new HashMap<>();

        Flips(String stamp)
        {
            this.stamp = stamp;
        }

        /** The mark a tap gives, as checklist::toggled: done to do again, anything else done. */
        static String toggled(String mark)
        {
            return "done".equals(mark) ? "open" : "done";
        }

        /** A row's mark as shown now: its flip while the text is still the one tapped, else its own. */
        String shown(String stamp, int line, String mark)
        {
            String flipped = this.stamp.equals(stamp) ? marks.get(line) : null;
            return flipped == null ? mark : flipped;
        }
    }

    /** The box on `line` of the card `id` flipped on the screen, before Rust is asked. */
    static void flip(Context context, int id, String stamp, int line)
    {
        JSONObject card = card(whole(context), id);
        JSONArray rows = card == null ? null : card.optJSONArray("rows");
        synchronized (FLIPS) {
            Flips flips = FLIPS.get(id);
            if (flips == null || !flips.stamp.equals(stamp))
                flips = new Flips(stamp);
            for (int i = 0; rows != null && i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row != null && row.optInt("line", -1) == line && !row.optString("mark").isEmpty())
                    flips.marks.put(line, Flips.toggled(flips.shown(stamp, line, row.optString("mark"))));
            }
            FLIPS.put(id, flips);
        }
        rowsAgain(AppWidgetManager.getInstance(context), new int[] { id });
    }

    /** The boxes of the card `id` flipped and not written yet, as they are now; none, null. */
    static Flips flips(int id)
    {
        synchronized (FLIPS) {
            Flips flips = FLIPS.get(id);
            if (flips == null)
                return null;
            Flips copy = new Flips(flips.stamp);
            copy.marks.putAll(flips.marks);
            return copy;
        }
    }

    /** Rust answered: the card as the file has it, drawn on the cards' own thread. */
    static void settled(Context context, int id)
    {
        synchronized (FLIPS) {
            FLIPS.remove(id);
        }
        inOrder(() -> draw(context, AppWidgetManager.getInstance(context), new int[] { id }));
    }

    // ---------------------------------------------------------------- the taps

    /** The taps' one thread: each after the one before, so that a double tap is read in its order. */
    private static final ThreadPoolExecutor TAPS = new ThreadPoolExecutor(0, 1, 10, TimeUnit.SECONDS, new LinkedBlockingQueue<Runnable>(), work -> new Thread(work, "sioul-list-tap"));

    /**
     * A row tapped (CardPress, on Android's main thread): one without a box
     * opens the note there; a box is flipped, then ticked in its file by Rust,
     * and the other devices told a moment after the last. `done` once all is over.
     */
    static void tapped(Context app, Intent intent, Runnable done)
    {
        final long at = System.currentTimeMillis();
        final int id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID);
        final int line = intent.getIntExtra(LINE, -1);
        final String stamp = said(intent, STAMP), key = said(intent, KEY);
        if (!intent.getBooleanExtra(BOX, false)) {
            open(app, key, line);
            done.run();
            return;
        }
        TAPS.execute(() -> {
            JSONObject answer = null;
            try {
                flip(app, id, stamp, line);
                answer = ask(app, new JSONObject().put("do", "tap").put("card", id).put("line", line).put("stamp", stamp).put("at", at));
            } catch (JSONException | RuntimeException e) {
                Log.e(DoseAlarms.TAG, "List card: a tap not done", Plain.of(e));
            }
            settled(app, id);
            if (answer != null && answer.optBoolean("open"))
                open(app, key, line);
            boolean told = answer != null && answer.optBoolean("ticked");
            new Thread(() -> {
                try {
                    if (told)
                        ask(app, new JSONObject().put("do", "told"));
                } catch (JSONException | RuntimeException e) {
                    Log.e(DoseAlarms.TAG, "List card: the other devices not told", Plain.of(e));
                } finally {
                    done.run();
                }
            }, "sioul-list-card").start();
        });
    }

    private static String said(Intent intent, String name)
    {
        String said = intent.getStringExtra(name);
        return said == null ? "" : said;
    }

    /** Sioul on what the card shows, at `line` of it. */
    private static void open(Context app, String key, int line)
    {
        try {
            app.startActivity(new Intent(app, HomeCardOpener.class).setData(Uri.fromParts(SCHEME, address(key, line), null)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        } catch (RuntimeException e) {
            Log.e(DoseAlarms.TAG, "List card: Sioul not opened", Plain.of(e));
        }
    }

    // ---------------------------------------------------------------- what a card shows

    /** The card `id` given its note or its task, then drawn. Blocks (Rust). */
    static void show(Context app, int id, String key)
    {
        try {
            ask(app, new JSONObject().put("do", "show").put("card", id).put("key", key));
        } catch (JSONException e) {
            return;
        }
        settled(app, id);
    }

    /**
     * "Put on the home screen" (listcard.rs `pin`, through StepService.call):
     * the launcher asked to place a card, which the person accepts there; it
     * comes showing `key` ({@link #PINNED}). An empty key asks only whether
     * the launcher can. Whether it was asked.
     */
    static boolean pin(Context context, String key)
    {
        AppWidgetManager manager = context.getSystemService(AppWidgetManager.class);
        if (manager == null || !manager.isRequestPinAppWidgetSupported())
            return false;
        if (key.isEmpty())
            return true;
        Intent placed = new Intent(context, CardPress.class).setAction(PINNED).setData(Uri.fromParts(SCHEME, "pin/" + key, null)).putExtra(KEY, key);
        // Android fills in the card's number.
        int mutable = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ? PendingIntent.FLAG_MUTABLE : 0;
        PendingIntent then = PendingIntent.getService(context, 0, placed, mutable | PendingIntent.FLAG_UPDATE_CURRENT);
        try {
            return manager.requestPinAppWidget(new ComponentName(context, HomeCardList.class), null, then);
        } catch (IllegalStateException e) {
            // Sioul no longer in front: the launcher asks nothing.
            return false;
        }
    }

    // ---------------------------------------------------------------- Rust

    /** A question to Rust (listcard.rs, `asked`), its answer; none when Sioul's library does not load. Blocks: never on Android's main thread. */
    static JSONObject ask(Context context, JSONObject question)
    {
        Context app = context.getApplicationContext();
        try {
            DoseAlarms.load(app);
            String answer = nativeAsk(SioulApp.hours(app), question.toString());
            return answer == null || answer.isEmpty() ? null : new JSONObject(answer);
        } catch (JSONException | LinkageError | RuntimeException e) {
            Log.e(DoseAlarms.TAG, "List card: Rust not asked", Plain.of(e));
            return null;
        }
    }

    /** android/main.cpp: Rust's {@code sioul_list_card}. */
    private static native String nativeAsk(long hours, String question);
}
