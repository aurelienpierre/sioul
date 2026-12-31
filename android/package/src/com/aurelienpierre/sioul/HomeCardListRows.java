// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.content.Context;
import android.content.Intent;
import android.graphics.Typeface;
import android.text.SpannableString;
import android.text.Spanned;
import android.text.style.LeadingMarginSpan;
import android.text.style.StrikethroughSpan;
import android.text.style.StyleSpan;
import android.text.style.TypefaceSpan;
import android.text.style.UnderlineSpan;
import android.widget.RemoteViews;
import android.widget.RemoteViewsService;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * The rows of a list card (HomeCardList, through HomeCardService): one per
 * line of its note or its task's notes, as Rust cut them
 * (sioul_core::notecard). A box is drawn as a sign before its words: ☐ to do,
 * ☑ done, ⊟ not needed this time; done and not needed in a muted colour.
 */
final class HomeCardListRows implements RemoteViewsService.RemoteViewsFactory
{
    /** The rows' layouts: words, a box to tick, a box done with. */
    static final int WORDS = 0, BOX = 1, DONE = 2;
    private static final int[] LAYOUTS = { R.layout.sioul_home_card_list_words, R.layout.sioul_home_card_list_box, R.layout.sioul_home_card_list_done };

    /** One row as drawn: its layout, its words after what comes before them, where a tap leads. */
    static final class Row
    {
        final int type;
        /** What comes before its words: a bullet, a number, a box; "" for none. */
        final String lead;
        final String text;
        final int depth;
        final int line;
        /** Whether a tap ticks it. */
        final boolean ticks;
        final JSONObject item;

        Row(int type, String lead, JSONObject item, boolean ticks)
        {
            this.type = type;
            this.lead = lead;
            this.item = item;
            this.ticks = ticks;
            this.text = item.optString("text");
            this.depth = item.optInt("depth");
            this.line = item.optInt("line", -1);
        }
    }

    /** A box's sign, by its mark. */
    static String sign(String mark)
    {
        return "done".equals(mark) ? "☑" : "skipped".equals(mark) ? "⊟" : "☐";
    }

    /** The card's rows, each box as `flips` shows it now. Pure: ListCardCheck. */
    static List<Row> rows(JSONObject card, HomeCardList.Flips flips)
    {
        List<Row> rows = new ArrayList<>();
        JSONArray items = card == null ? null : card.optJSONArray("rows");
        String stamp = card == null ? "" : card.optString("stamp");
        boolean fixed = card != null && card.optBoolean("fixed");
        for (int i = 0; items != null && i < items.length(); i++) {
            JSONObject item = items.optJSONObject(i);
            if (item == null)
                continue;
            String mark = item.optString("mark"), lead = item.optString("lead");
            if (mark.isEmpty()) {
                rows.add(new Row(WORDS, lead, item, false));
                continue;
            }
            if (flips != null)
                mark = flips.shown(stamp, item.optInt("line", -1), mark);
            rows.add(new Row("open".equals(mark) ? BOX : DONE, (lead.isEmpty() ? "" : lead + " ") + sign(mark), item, !fixed));
        }
        return rows;
    }

    private final Context context;
    private final int id;
    private List<Row> rows = new ArrayList<>();
    private String key = "", stamp = "", more = "";

    HomeCardListRows(Context context, int id)
    {
        this.context = context;
        this.id = id;
    }

    @Override
    public void onCreate()
    {
    }

    @Override
    public void onDataSetChanged()
    {
        JSONObject card = HomeCardList.card(HomeCardList.whole(context), id);
        key = card == null ? "" : card.optString("key");
        stamp = card == null ? "" : card.optString("stamp");
        more = card == null ? "" : card.optString("more");
        rows = rows(card, HomeCardList.flips(id));
    }

    @Override
    public void onDestroy()
    {
        rows = new ArrayList<>();
    }

    @Override
    public int getCount()
    {
        return rows.size() + (more.isEmpty() ? 0 : 1);
    }

    @Override
    public RemoteViews getViewAt(int position)
    {
        if (position == rows.size() && !more.isEmpty()) {
            RemoteViews views = new RemoteViews(context.getPackageName(), LAYOUTS[WORDS]);
            views.setTextViewText(R.id.sioul_home_card_row, more);
            views.setOnClickFillInIntent(R.id.sioul_home_card_row, tap(rows.isEmpty() ? -1 : rows.get(rows.size() - 1).line, false));
            return views;
        }
        if (position < 0 || position >= rows.size())
            return getLoadingView();
        Row row = rows.get(position);
        RemoteViews views = new RemoteViews(context.getPackageName(), LAYOUTS[row.type]);
        views.setTextViewText(R.id.sioul_home_card_row, words(row));
        views.setOnClickFillInIntent(R.id.sioul_home_card_row, tap(row.line, row.ticks));
        return views;
    }

    private Intent tap(int line, boolean ticks)
    {
        return new Intent().putExtra(HomeCardList.LINE, line).putExtra(HomeCardList.BOX, ticks).putExtra(HomeCardList.STAMP, stamp).putExtra(HomeCardList.KEY, key);
    }

    /** A row's words with their looks, its next lines under its first word. */
    private CharSequence words(Row row)
    {
        String kind = row.item.optString("kind");
        if ("rule".equals(kind))
            return "———";
        String lead = row.lead.isEmpty() ? "" : row.lead + "  ";
        SpannableString said = new SpannableString(lead + row.text);
        int length = said.length();
        float dp = context.getResources().getDisplayMetrics().density;
        boolean heading = "heading".equals(kind);
        int indent = heading ? 0 : Math.round(20 * dp * Math.min(row.depth, 5));
        int hang = lead.isEmpty() ? 0 : Math.round(24 * dp);
        if (indent + hang > 0 && length > 0)
            said.setSpan(new LeadingMarginSpan.Standard(indent, indent + hang), 0, length, Spanned.SPAN_INCLUSIVE_INCLUSIVE);
        if (heading)
            said.setSpan(new StyleSpan(Typeface.BOLD), 0, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        if ("quote".equals(kind))
            said.setSpan(new StyleSpan(Typeface.ITALIC), 0, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        if ("code".equals(kind))
            said.setSpan(new TypefaceSpan("monospace"), 0, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        JSONArray runs = row.item.optJSONArray("runs");
        for (int i = 0; runs != null && i < runs.length(); i++) {
            JSONObject run = runs.optJSONObject(i);
            Object look = run == null ? null : look(run.optString("look"));
            int from = run == null ? 0 : lead.length() + run.optInt("from"), to = run == null ? 0 : lead.length() + run.optInt("to");
            if (look != null && lead.length() <= from && from < to && to <= length)
                said.setSpan(look, from, to, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        }
        return said;
    }

    private static Object look(String look)
    {
        switch (look) {
        case "bold":
            return new StyleSpan(Typeface.BOLD);
        case "italic":
            return new StyleSpan(Typeface.ITALIC);
        case "strike":
            return new StrikethroughSpan();
        case "code":
            return new TypefaceSpan("monospace");
        case "link":
            return new UnderlineSpan();
        default:
            return null;
        }
    }

    /** A blank line while a row comes, rather than Android's "Loading…". */
    @Override
    public RemoteViews getLoadingView()
    {
        RemoteViews views = new RemoteViews(context.getPackageName(), LAYOUTS[WORDS]);
        views.setTextViewText(R.id.sioul_home_card_row, "");
        return views;
    }

    @Override
    public int getViewTypeCount()
    {
        return LAYOUTS.length;
    }

    @Override
    public long getItemId(int position)
    {
        return position;
    }

    @Override
    public boolean hasStableIds()
    {
        return false;
    }
}
