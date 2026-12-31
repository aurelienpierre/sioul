// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.app.Activity;
import android.appwidget.AppWidgetManager;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.View;
import android.view.ViewGroup;
import android.widget.ArrayAdapter;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.text.Normalizer;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * What a list card shows, chosen when it is placed on the home screen, or
 * later from the launcher (its « reconfigure ») or from a card whose note is
 * gone: a field to search, then the notes, the last changed first, and the
 * open tasks that hold a list to tick. Plain Android, without Sioul's window,
 * which takes seconds to start; the list is Rust's (listcard.rs, "choose"),
 * read off Android's main thread. Left without a choice, the launcher places
 * no card.
 */
public final class HomeCardListChooser extends Activity
{
    /** One note or task offered. */
    static final class Offered
    {
        final String key, title, where;

        Offered(JSONObject from)
        {
            key = from.optString("key");
            title = from.optString("title");
            where = from.optString("where");
        }
    }

    private int id = AppWidgetManager.INVALID_APPWIDGET_ID;
    private final List<Offered> all = new ArrayList<>();
    private ArrayAdapter<Offered> shown;
    private EditText search;
    private TextView heading;
    private TextView said;
    private String none = "";

    @Override
    protected void onCreate(Bundle state)
    {
        super.onCreate(state);
        // Until something is chosen: no card.
        setResult(RESULT_CANCELED);
        Intent asked = getIntent();
        id = asked == null ? id : asked.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id);
        if (id == AppWidgetManager.INVALID_APPWIDGET_ID) {
            finish();
            return;
        }
        setContentView(layout());
        final Context app = getApplicationContext();
        new Thread(() -> {
            JSONObject answer = null;
            try {
                answer = HomeCardList.ask(app, new JSONObject().put("do", "choose"));
            } catch (JSONException e) {
                // Two words: never.
            }
            final JSONObject read = answer;
            runOnUiThread(() -> offer(read));
        }, "sioul-list-card").start();
    }

    private View layout()
    {
        float dp = getResources().getDisplayMetrics().density;
        int pad = Math.round(16 * dp);
        LinearLayout column = new LinearLayout(this);
        column.setOrientation(LinearLayout.VERTICAL);
        column.setFitsSystemWindows(true);
        heading = new TextView(this);
        heading.setPadding(pad, pad, pad, 0);
        heading.setTextSize(20);
        heading.setText(getTitle());
        column.addView(heading);
        search = new EditText(this);
        search.setSingleLine(true);
        search.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        search.setEnabled(false);
        LinearLayout.LayoutParams wide = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        wide.setMargins(pad, pad, pad, 0);
        column.addView(search, wide);
        said = new TextView(this);
        said.setPadding(pad, pad, pad, pad);
        said.setTextSize(16);
        said.setText(french() ? "Un instant : Sioul lit vos notes." : "One moment: Sioul is reading your notes.");
        column.addView(said);
        ListView list = new ListView(this);
        shown = new ArrayAdapter<Offered>(this, android.R.layout.simple_list_item_2, android.R.id.text1, new ArrayList<Offered>()) {
            @Override
            public View getView(int position, View again, ViewGroup parent)
            {
                View row = super.getView(position, again, parent);
                Offered item = getItem(position);
                ((TextView) row.findViewById(android.R.id.text1)).setText(item == null ? "" : item.title);
                ((TextView) row.findViewById(android.R.id.text2)).setText(item == null ? "" : item.where);
                return row;
            }
        };
        list.setAdapter(shown);
        list.setOnItemClickListener((parent, row, position, number) -> chosen(shown.getItem(position)));
        column.addView(list, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1));
        search.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence text, int start, int count, int after)
            {
            }

            @Override
            public void onTextChanged(CharSequence text, int start, int before, int count)
            {
            }

            @Override
            public void afterTextChanged(Editable text)
            {
                filter();
            }
        });
        return column;
    }

    private static boolean french()
    {
        return "fr".equals(Locale.getDefault().getLanguage());
    }

    /** What Rust read, shown; nothing read (Sioul's files do not open yet), said. */
    private void offer(JSONObject read)
    {
        if (isFinishing() || isDestroyed())
            return;
        JSONArray items = read == null ? null : read.optJSONArray("items");
        if (items == null) {
            said.setText(french() ? "Ouvrez Sioul une fois, puis choisissez ici." : "Open Sioul once, then choose here.");
            return;
        }
        for (int i = 0; i < items.length(); i++) {
            JSONObject item = items.optJSONObject(i);
            if (item != null)
                all.add(new Offered(item));
        }
        none = read.optString("none");
        heading.setText(read.optString("title"));
        search.setHint(read.optString("search"));
        search.setEnabled(true);
        filter();
    }

    private void filter()
    {
        List<Offered> found = found(all, search.getText().toString());
        shown.clear();
        shown.addAll(found);
        said.setText(none);
        said.setVisibility(found.isEmpty() ? View.VISIBLE : View.GONE);
    }

    /** The words without their case nor accents. */
    static String plain(String words)
    {
        return Normalizer.normalize(words, Normalizer.Form.NFD).replaceAll("\\p{M}+", "").toLowerCase(Locale.ROOT);
    }

    /** Those whose title or folder holds every word asked, in the order given. Pure: ListCardCheck. */
    static List<Offered> found(List<Offered> all, String asked)
    {
        String[] words = plain(asked).trim().split("\\s+");
        List<Offered> found = new ArrayList<>();
        for (Offered item : all) {
            String text = plain(item.title + " " + item.where);
            boolean every = true;
            for (String word : words)
                every &= text.contains(word);
            if (every)
                found.add(item);
        }
        return found;
    }

    private void chosen(Offered item)
    {
        if (item == null)
            return;
        final Context app = getApplicationContext();
        search.setEnabled(false);
        new Thread(() -> {
            HomeCardList.show(app, id, item.key);
            runOnUiThread(() -> {
                setResult(RESULT_OK, new Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id));
                finish();
                // The launcher places the card only now: drawn again once it has.
                HomeCardList.settled(app, id);
            });
        }, "sioul-list-card").start();
    }
}
