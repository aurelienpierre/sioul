// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;

/**
 * The needs' card (NeedNote.Card.of; health in the plan H5), on the JVM
 * (android/jvm-checks/run.sh): each state's card as Rust words it
 * (crates/sioul-app/src/neednote.rs's Note, the same words as its test
 * `each_state_has_its_card_and_its_buttons`), its buttons in order, three at
 * most, each a press CardPress takes, under the word Rust reads
 * (neednote.rs's SAID); a word a later Rust says and this Java does not know
 * has no button. A press as Rust is handed it (NeedReceiver.asked). Read
 * from the sources: its buttons start CardPress (never a broadcast), it
 * stays only while the night goes on, it is low importance and shows on the
 * lock screen whole, a press before the first unlock keeps a waking alone,
 * and Rust's SAID and Java's WORDS are the same list.
 */
public final class NeedCardCheck
{
    static int failed = 0;
    static int checked = 0;

    static void expect(String what, boolean holds)
    {
        checked++;
        if (!holds) {
            failed++;
            System.out.println("FAIL " + what);
        }
    }

    static String code(String text)
    {
        return text.replaceAll("(?s)/\\*.*?\\*/", "").replaceAll("(?m)//.*$", "");
    }

    static String read(Path path) throws IOException
    {
        return new String(Files.readAllBytes(path), StandardCharsets.UTF_8);
    }

    static String card(String title, String text, String key, boolean ongoing, String actions, String labels)
    {
        return "{\"title\":\"" + title + "\",\"text\":\"" + text + "\",\"key\":\"" + key + "\",\"ongoing\":" + ongoing + ",\"actions\":" + actions + ",\"labels\":" + labels + ",\"channel\":\"Repas et repos\"}";
    }

    public static void main(String[] args) throws IOException
    {
        // A meal at its time: « Je mange », « Plus tard », « Pas aujourd'hui ».
        NeedNote.Card lunch = NeedNote.Card.of(card("Déjeuner", "c'est l'heure", "meal:1", false, "[\"eat\",\"later\",\"not-today\"]", "[\"Je mange\",\"Plus tard\",\"Pas aujourd'hui\"]"));
        expect("a meal at its time reads", lunch != null);
        expect("its title, text and block", "Déjeuner".equals(lunch.title) && "c'est l'heure".equals(lunch.text) && "meal:1".equals(lunch.key));
        expect("it may be swiped away", !lunch.ongoing);
        expect("its three buttons, in order", Arrays.equals(lunch.actions, new String[] { NeedNote.PREFIX + "eat", NeedNote.PREFIX + "later", NeedNote.PREFIX + "not-today" }));
        expect("under Rust's words", Arrays.equals(lunch.labels, new String[] { "Je mange", "Plus tard", "Pas aujourd'hui" }));
        expect("its channel named in the person's language", "Repas et repos".equals(lunch.channel));
        for (String action : lunch.actions)
            expect(action + " is a press CardPress takes as a statement", CardPress.NEED.equals(CardPress.kind(action)));
        // A meal going on: « J'ai fini », « Annuler ».
        NeedNote.Card going = NeedNote.Card.of(card("Déjeuner", "jusqu'à 13:10", "meal:1", false, "[\"finished\",\"take-back\"]", "[\"J'ai fini\",\"Annuler\"]"));
        expect("a meal going on: two buttons", Arrays.equals(going.actions, new String[] { NeedNote.PREFIX + "finished", NeedNote.PREFIX + "take-back" }));
        // The night said: it stays; « Je me lève », « Annuler ».
        NeedNote.Card night = NeedNote.Card.of(card("Nuit", "depuis 23:10", "sleep", true, "[\"up\",\"take-back\"]", "[\"Je me lève\",\"Annuler\"]"));
        expect("the night going on stays", night.ongoing);
        expect("its « Je me lève » says the waking", "up".equals(NeedNote.word(night.actions[0])) && "Je me lève".equals(night.labels[0]));
        // Winding down: « Je vais me coucher ».
        NeedNote.Card down = NeedNote.Card.of(card("Nuit", "coucher à 23:00", "sleep", false, "[\"to-bed\"]", "[\"Je vais me coucher\"]"));
        expect("winding down: « Je vais me coucher »", down.actions.length == 1 && "to-bed".equals(NeedNote.word(down.actions[0])));
        // A word a later Rust says: no button; three at most.
        NeedNote.Card later = NeedNote.Card.of(card("Sieste", "c'est l'heure", "nap:0", false, "[\"nap\",\"snooze-forever\",\"later\",\"not-today\",\"take-back\"]", "[\"Je fais la sieste\",\"?\",\"Plus tard\",\"Pas aujourd'hui\",\"Annuler\"]"));
        expect("an unknown word has no button, three at most", Arrays.equals(later.actions, new String[] { NeedNote.PREFIX + "nap", NeedNote.PREFIX + "later", NeedNote.PREFIX + "not-today" }));
        expect("its words follow their buttons", Arrays.equals(later.labels, new String[] { "Je fais la sieste", "Plus tard", "Pas aujourd'hui" }));
        // Nothing now: the card goes; JSON that does not read: the one shown stays.
        expect("\"\" takes the card away", NeedNote.Card.of("") == null && NeedNote.Card.of(null) == null);
        expect("JSON that does not read", NeedNote.Card.of("{") == null);
        // A card posted shows only with notifications on and its channel not turned off: else
        // Rust posts the block's notice as before (review 92 R92-12).
        expect("shown: on, low", NeedNote.shows(true, android.app.NotificationManager.IMPORTANCE_LOW));
        expect("not shown: its channel off", !NeedNote.shows(true, android.app.NotificationManager.IMPORTANCE_NONE));
        expect("not shown: notifications off", !NeedNote.shows(false, android.app.NotificationManager.IMPORTANCE_LOW));
        // A word, from an action.
        expect("a word from its action", "eat".equals(NeedNote.word(NeedNote.PREFIX + "eat")));
        expect("another action has no word", NeedNote.word(TimeNote.PAUSE).isEmpty() && NeedNote.word(null).isEmpty() && NeedNote.word(NeedNote.UP).isEmpty());
        // A press as Rust is handed it.
        expect("a card's press names its block", "eat|meal:1".equals(NeedReceiver.asked("eat", "meal:1", 0)));
        expect("a waking kept says its minute", "up@1767000000".equals(NeedReceiver.asked("up", "", 1767000000L)));
        expect("none named: the moment's", "up".equals(NeedReceiver.asked("up", null, 0)));

        Path root = Paths.get(System.getProperty("sioul.root"));
        Path sources = root.resolve(Paths.get("android", "package", "src", "com", "aurelienpierre", "sioul"));
        String note = code(read(sources.resolve("NeedNote.java")));
        expect("its buttons start CardPress, never a broadcast", note.contains("PendingIntent.getService(") && !note.contains("getBroadcast("));
        expect("it stays only while the night goes on", note.contains(".setOngoing(card.ongoing)"));
        expect("it says whether it shows", note.contains("static synchronized boolean show(Context context, String json)") && note.contains("return shows(notifications.areNotificationsEnabled(),"));
        String bridge = read(root.resolve(Paths.get("android", "main.cpp")));
        expect("main.cpp hands Rust whether it shows", bridge.contains("extern \"C\" bool sioul_android_need_note(const char *json)") && bridge.contains("\"(Landroid/content/Context;Ljava/lang/String;)Z\""));
        expect("its group is summed on Android 16", Arrays.asList(Notices.GROUPS).contains(NeedNote.GROUP));
        expect("low importance: no sound, no banner", note.contains("NotificationManager.IMPORTANCE_LOW"));
        expect("on the lock screen whole", note.contains("Notification.VISIBILITY_PUBLIC"));
        String receiver = code(read(sources.resolve("NeedReceiver.java")));
        expect("before the first unlock, a waking alone is kept", receiver.contains("if (!WakeAlarms.unlocked(app)) {") && receiver.contains("if (\"up\".equals(word))") && receiver.contains("createDeviceProtectedStorageContext()"));
        expect("what was kept is said first, after the unlock", receiver.indexOf("saidKept(app);") > 0 && receiver.indexOf("saidKept(app);") < receiver.indexOf("say(app, asked(word, key, at));"));
        String rust = read(root.resolve(Paths.get("crates", "sioul-app", "src", "neednote.rs")));
        StringBuilder words = new StringBuilder();
        for (String word : NeedNote.WORDS)
            words.append(words.length() == 0 ? "" : ", ").append('"').append(word).append('"');
        expect("Rust's SAID is Java's WORDS", rust.contains("const SAID: [&str; " + NeedNote.WORDS.length + "] = [" + words + "];"));

        System.out.println("NeedCardCheck: " + (checked - failed) + " of " + checked + " held");
        if (failed > 0)
            System.exit(1);
    }
}
