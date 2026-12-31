// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * The list card on the home screen, on the JVM (org.json's own jar before
 * android.jar's stubs), from a card as listcard.rs writes it:
 * - its rows: a heading, a bullet, a box to do, done, not needed, a numbered
 *   box, each with its sign, its layout and its line; a card that can only be
 *   read offers no box to tap;
 * - a box flipped on the screen while Rust writes it, twice back to itself,
 *   and never over a text that changed since;
 * - where a tap opens Sioul: the note at its line, whatever its name holds;
 * - what the chooser finds: every word, without case nor accents;
 * - a row's tap and a card placed from Sioul reach CardPress.
 */
public final class ListCardCheck
{
    static int failed = 0;
    static int checked = 0;

    static void expect(String what, Object got, Object wanted)
    {
        checked++;
        if (!String.valueOf(got).equals(String.valueOf(wanted))) {
            failed++;
            System.out.println("FAIL " + what + ": " + got + " (expected " + wanted + ")");
        }
    }

    static JSONObject row(String kind, String lead, String text, int line, String mark) throws Exception
    {
        JSONObject row = new JSONObject().put("kind", kind).put("depth", 0).put("text", text).put("line", line);
        if (!lead.isEmpty())
            row.put("lead", lead);
        return mark.isEmpty() ? row : row.put("mark", mark);
    }

    static String drawn(List<HomeCardListRows.Row> rows)
    {
        StringBuilder said = new StringBuilder();
        for (HomeCardListRows.Row row : rows)
            said.append(row.type).append(row.ticks ? "*" : "").append(' ').append(row.lead).append('|').append(row.text).append('@').append(row.line).append(' ');
        return said.toString().trim();
    }

    public static void main(String[] args) throws Exception
    {
        JSONArray rows = new JSONArray().put(row("heading", "", "Bag", 1, "")).put(row("item", "•", "words", 2, ""))
            .put(row("item", "", "bread", 3, "open")).put(row("item", "", "milk", 4, "done")).put(row("item", "", "eggs", 5, "skipped")).put(row("item", "2.", "salt", 6, "open"));
        JSONObject card = new JSONObject().put("key", "note/Errands.md").put("title", "Errands").put("stamp", "s1").put("rows", rows);
        JSONObject whole = new JSONObject().put("v", 1).put("words", new JSONObject().put("choose", "Choose.")).put("cards", new JSONObject().put("7", card));

        expect("a card by its number", HomeCardList.card(whole, 7).optString("title"), "Errands");
        expect("a card with nothing chosen", HomeCardList.card(whole, 8), null);
        expect("before the first card", HomeCardList.card(null, 7), null);
        expect("what it says then", HomeCardList.choose(whole), "Choose.");
        expect("in its own words before Rust's", HomeCardList.choose(null).isEmpty(), false);

        expect("its rows", drawn(HomeCardListRows.rows(card, null)), "0 |Bag@1 0 •|words@2 1* ☐|bread@3 2* ☑|milk@4 2* ⊟|eggs@5 1* 2. ☐|salt@6");
        expect("no card, no row", HomeCardListRows.rows(null, null).size(), 0);
        JSONObject fixed = new JSONObject(card.toString()).put("fixed", true);
        expect("a list that can only be read: no box to tap", drawn(HomeCardListRows.rows(fixed, null)).contains("*"), false);

        HomeCardList.Flips flips = new HomeCardList.Flips("s1");
        flips.marks.put(3, HomeCardList.Flips.toggled("open"));
        flips.marks.put(5, HomeCardList.Flips.toggled("skipped"));
        expect("flipped at once", drawn(HomeCardListRows.rows(card, flips)), "0 |Bag@1 0 •|words@2 2* ☑|bread@3 2* ☑|milk@4 2* ☑|eggs@5 1* 2. ☐|salt@6");
        flips.marks.put(3, HomeCardList.Flips.toggled(flips.shown("s1", 3, "open")));
        expect("flipped twice: as it was", flips.shown("s1", 3, "open"), "open");
        expect("the text changed since: the file's own mark", flips.shown("s2", 5, "skipped"), "skipped");

        // Where a tap opens Sioul (HomeCard.tap, read by homecard.rs).
        JSONObject tap = HomeCard.tap(HomeCardList.address("note/a/b #1.md", 12), 5);
        expect("a note at its line", tap.optString("open") + " " + tap.optString("key") + " " + tap.optInt("line", -9) + " " + tap.optLong("at"), "list note/a/b #1.md 12 5");
        tap = HomeCard.tap(HomeCardList.address("task/u1", -1), 5);
        expect("a task from its title", tap.optString("open") + " " + tap.optString("key") + " " + tap.optInt("line", -9), "list task/u1 -1");
        expect("the Porch as before", HomeCard.tap("porch", 5).optString("open"), "porch");
        expect("a message as before", HomeCard.tap("mail/mid:x", 5).optString("key"), "mid:x");
        expect("a list with nothing named", HomeCard.tap("list/", 5).optString("open"), "porch");

        List<HomeCardListChooser.Offered> all = new ArrayList<>();
        all.add(new HomeCardListChooser.Offered(new JSONObject().put("key", "note/1").put("title", "Épicerie du samedi").put("where", "Maison")));
        all.add(new HomeCardListChooser.Offered(new JSONObject().put("key", "note/2").put("title", "Sac").put("where", "")));
        expect("found without accents nor case", HomeCardListChooser.found(all, " SAMEDI epi").size(), 1);
        expect("by its folder", HomeCardListChooser.found(all, "maison").size(), 1);
        expect("nothing typed: all", HomeCardListChooser.found(all, "").size(), 2);
        expect("nothing found", HomeCardListChooser.found(all, "samedi sac").size(), 0);

        expect("a row's tap", CardPress.kind(HomeCardList.TAP), CardPress.LIST);
        expect("a card placed from Sioul", CardPress.kind(HomeCardList.PINNED), CardPress.LIST);

        System.out.println("ListCardCheck: " + (checked - failed) + " of " + checked + " held");
        if (failed > 0)
            System.exit(1);
    }
}
