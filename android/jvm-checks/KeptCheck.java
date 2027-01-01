// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.GeneralSecurityException;
import java.util.List;
import java.util.TreeSet;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Java's own sealed files (Kept; docs/android.md, "Java's files"), on the JVM
 * (android/jvm-checks/run.sh), with a stand-in for the KeyStore's key (a
 * software AES-256 key, the same cipher, AES-GCM):
 * - a whole file read back, nothing of it in clear on the disk, a file put
 *   under another name or written with another key reading as none, the
 *   call screening's table in clear (decision B49);
 * - a file of lines sealed line by line: a line added without the rest, a
 *   damaged line or one from another file passed over, the lines kept with
 *   those added meanwhile (keepLines);
 * - Rust's verbs (Kept.call) as kept.rs asks them, and the names refused;
 * - the files the version before kept in clear in Sioul's state folder,
 *   taken in once and removed (Kept.adoptIn);
 * - Java's readers against a sealed profile: the calls' list appended and
 *   trimmed, the numbers called, the home card read and a tap kept through
 *   Kept; read from the sources, Calls, HomeCard and TextSend reach no file
 *   by its path, the calls' folder is Kept's.
 * The repository's root comes as the property sioul.root.
 */
public final class KeptCheck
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

    /** The KeyStore's key stood in for: AES-256-GCM in software, the IV first. */
    static final class Soft implements Kept.Seal
    {
        final SecretKey key;

        Soft() throws GeneralSecurityException
        {
            KeyGenerator maker = KeyGenerator.getInstance("AES");
            maker.init(256);
            key = maker.generateKey();
        }

        @Override
        public byte[] seal(byte[] plain, byte[] bound) throws GeneralSecurityException
        {
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, key);
            cipher.updateAAD(bound);
            byte[] sealed = cipher.doFinal(plain);
            byte[] iv = cipher.getIV();
            byte[] out = new byte[iv.length + sealed.length];
            System.arraycopy(iv, 0, out, 0, iv.length);
            System.arraycopy(sealed, 0, out, iv.length, sealed.length);
            return out;
        }

        @Override
        public byte[] open(byte[] sealed, byte[] bound) throws GeneralSecurityException
        {
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.DECRYPT_MODE, key, new GCMParameterSpec(128, sealed, 0, 12));
            cipher.updateAAD(bound);
            return cipher.doFinal(sealed, 12, sealed.length - 12);
        }
    }

    static String disk(File file) throws Exception
    {
        return new String(Files.readAllBytes(file.toPath()), StandardCharsets.ISO_8859_1);
    }

    static void put(File file, String text) throws Exception
    {
        file.getParentFile().mkdirs();
        Files.write(file.toPath(), text.getBytes(StandardCharsets.UTF_8));
    }

    static void remove(File folder)
    {
        File[] entries = folder.listFiles();
        for (File entry : entries == null ? new File[0] : entries) {
            if (entry.isDirectory())
                remove(entry);
            entry.delete();
        }
        folder.delete();
    }

    public static void main(String[] args) throws Exception
    {
        File top = Files.createTempDirectory("sioul-kept-check").toFile();
        File folder = new File(top, Kept.FOLDER);
        Soft soft = new Soft();
        Kept.use(soft);
        try {
            // Whole files.
            File card = new File(folder, "home-card.json");
            expect("none yet", Kept.text(card), null);
            expect("written", Kept.writeText(card, "{\"porch\":\"A message from a stand-in sender\"}"), true);
            expect("read back", Kept.text(card), "{\"porch\":\"A message from a stand-in sender\"}");
            expect("nothing of it in clear", disk(card).contains("stand-in sender"), false);
            expect("sealed, as said at its head", disk(card).startsWith("sioul-kept 1\n"), true);
            File other = new File(folder, "home-card-opened");
            Files.copy(card.toPath(), other.toPath());
            expect("put under another name: none", Kept.text(other), null);
            Kept.use(new Soft());
            expect("another key: none, never taken for content", Kept.text(card), null);
            Kept.use(soft);
            put(card, "{\"porch\":\"written in clear\"}");
            expect("a file in clear where a sealed one belongs: none", Kept.text(card), null);
            File table = new File(folder, "calls/" + Calls.TABLE);
            expect("the table written", Kept.writeText(table, "{\"v\":2}"), true);
            expect("the table in clear (B49)", disk(table), "{\"v\":2}");
            expect("the table read", Kept.text(table), "{\"v\":2}");
            expect("removed", Kept.delete(other) && !other.exists(), true);
            expect("removed when none was there", Kept.delete(other), true);

            // Files of lines.
            File held = new File(folder, "calls/" + Calls.HELD);
            Kept.append(held, "{\"at\":1,\"key\":\"+33199001234\"}");
            Kept.append(held, "{\"at\":2,\"key\":\"+33199001235\"}");
            expect("two lines", Kept.lines(held).size(), 2);
            expect("no number in clear", disk(held).contains("+33199001234"), false);
            String sealedLine = disk(held).split("\n")[0];
            File results = new File(folder, "texts/results.jsonl");
            put(results, sealedLine + "\nnot sealed\nk1:AAAA\n");
            Kept.append(results, "{\"key\":\"t1\",\"at\":5}");
            expect("a line from another file, one in clear, a damaged one: passed over", Kept.lines(results), "[{\"key\":\"t1\",\"at\":5}]");
            int seen = Kept.count(held);
            Kept.append(held, "{\"at\":3,\"key\":\"+33199001236\"}");
            Kept.keepLines(held, seen, List.of("{\"at\":2,\"key\":\"+33199001235\"}"));
            expect("kept, with the line added meanwhile", Kept.lines(held), "[{\"at\":2,\"key\":\"+33199001235\"}, {\"at\":3,\"key\":\"+33199001236\"}]");

            // Rust's verbs.
            JSONObject asked = new JSONObject().put("verb", "write").put("name", "home-card.json").put("text", "{\"v\":4}");
            expect("write", new JSONObject(Kept.call(folder, asked)).optBoolean("ok"), true);
            expect("read", new JSONObject(Kept.call(folder, new JSONObject().put("verb", "read").put("name", "home-card.json"))).optString("text"), "{\"v\":4}");
            File shut = new File(folder, "list-cards.json");
            put(shut, "not sealed");
            JSONObject aside = new JSONObject().put("verb", "aside").put("name", "list-cards.json");
            expect("put aside", new JSONObject(Kept.call(folder, aside)).optBoolean("ok"), true);
            expect("as it was, under another name", shut.exists() || !new File(folder, "list-cards.json.unread").delete(), false);
            expect("none to put aside", new JSONObject(Kept.call(folder, aside)).optBoolean("ok"), false);
            expect("read none", new JSONObject(Kept.call(folder, new JSONObject().put("verb", "read").put("name", "calls/recent.json"))).has("text"), false);
            JSONObject lines = new JSONObject(Kept.call(folder, new JSONObject().put("verb", "lines").put("name", "calls/held.jsonl")));
            expect("lines and how many on the disk", lines.getJSONArray("lines").length() + " of " + lines.getInt("seen"), "2 of 2");
            Kept.append(held, "{\"at\":4}");
            JSONObject keep = new JSONObject().put("verb", "keep").put("name", "calls/held.jsonl").put("seen", 2).put("lines", new JSONArray().put("{\"at\":3}"));
            expect("keep", new JSONObject(Kept.call(folder, keep)).optBoolean("ok"), true);
            expect("kept, the line added meanwhile too", Kept.lines(held), "[{\"at\":3}, {\"at\":4}]");
            expect("stamp", new JSONObject(Kept.call(folder, new JSONObject().put("verb", "stamp").put("name", "calls/held.jsonl"))).optLong("size") > 0, true);
            expect("stamp of none", new JSONObject(Kept.call(folder, new JSONObject().put("verb", "stamp").put("name", "calls/none.json"))).has("at"), false);
            expect("remove", new JSONObject(Kept.call(folder, new JSONObject().put("verb", "remove").put("name", "calls/held.jsonl"))).optBoolean("ok") && !held.exists(), true);
            for (String name : new String[] { "../x", "/etc/passwd", "calls/../../x", ".lock", "calls/.new", "a//b", "", "calls/", "é.json" })
                expect("refused: " + name, new JSONObject(Kept.call(folder, new JSONObject().put("verb", "read").put("name", name))).optBoolean("refused"), true);
            expect("an unknown verb refused", new JSONObject(Kept.call(folder, new JSONObject().put("verb", "list").put("name", "calls"))).optBoolean("refused"), true);

            // The version before's files in clear, taken in once.
            File files = new File(top, "files");
            put(new File(files, "state/sioul/calls/called.json"), "{\"+33199005557\":1}");
            put(new File(files, "state/sioul/calls/held.jsonl"), "{\"at\":7}\n{\"at\":8}\n");
            put(new File(files, "state/sioul/texts/results.jsonl"), "{\"key\":\"a\"}\n");
            put(new File(files, "state/sioul/texts/results-aside.jsonl"), "{\"key\":\"b\"}\n");
            put(new File(files, "state/sioul/home-card.json"), "{\"rust's own\":true}");
            Kept.adoptIn(files, folder);
            expect("called taken in", Kept.text(new File(folder, "calls/called.json")), "{\"+33199005557\":1}");
            expect("the list taken in, line by line", Kept.lines(new File(folder, "calls/held.jsonl")), "[{\"at\":7}, {\"at\":8}]");
            expect("the results and those set aside", Kept.lines(new File(folder, "texts/results.jsonl")).size(), 3);
            expect("the old files gone", new File(files, "state/sioul/calls/called.json").exists() || new File(files, "state/sioul/calls/held.jsonl").exists() || new File(files, "state/sioul/texts/results-aside.jsonl").exists(), false);
            expect("Rust's own card left where Rust keeps it", new File(files, "state/sioul/home-card.json").exists(), true);

            // Java's readers against a sealed profile.
            File calls = new File(folder, Calls.FOLDER);
            long now = 1_800_000_000_000L;
            Calls.append(calls, "{\"at\":" + now + ",\"key\":\"+33199001237\",\"rang\":false}", now);
            expect("the calls' list appended, sealed", Kept.lines(new File(calls, Calls.HELD)).size() + " " + disk(new File(calls, Calls.HELD)).contains("+33199001237"), "3 false");
            long day = 24L * 3600 * 1000;
            Calls.rememberCalled(calls, "+33199005558", now, 14 * day);
            expect("a number called, kept sealed", Calls.calledAt(calls, "+33199005558", now, 14 * day) == now && !disk(new File(calls, Calls.CALLED)).contains("+33199005558"), true);
        } finally {
            Kept.use(null);
            remove(top);
        }

        // Read from the sources.
        String root = System.getProperty("sioul.root");
        String java = root + "/android/package/src/com/aurelienpierre/sioul/";
        for (String name : new String[] { "Calls.java", "HomeCard.java", "TextSend.java" }) {
            String text = new String(Files.readAllBytes(new File(java + name).toPath()), StandardCharsets.UTF_8);
            for (String call : new String[] { "FileOutputStream", "FileInputStream", "Files.readAllBytes", "Files.write", "\"state/sioul" })
                expect(name + " reaches no file by its path: " + call, text.contains(call), false);
        }
        String send = new String(Files.readAllBytes(new File(java + "TextSend.java").toPath()), StandardCharsets.UTF_8);
        expect("TextSend's results among Kept's files", send.contains("new File(new File(Kept.folder(context), \"texts\"), RESULTS)") && !send.contains("Texts.FOLDER), line"), true);
        String calls = new String(Files.readAllBytes(new File(java + "Calls.java").toPath()), StandardCharsets.UTF_8);
        expect("the calls' folder is Kept's", calls.contains("return new File(Kept.folder(context), FOLDER);"), true);
        String kept = new String(Files.readAllBytes(new File(java + "Kept.java").toPath()), StandardCharsets.UTF_8);
        expect("the key never asks for an unlocked device (read before the first unlock)", kept.contains("setUnlockedDeviceRequired") || kept.contains("setUserAuthenticationRequired"), false);
        expect("device-protected storage", kept.contains("createDeviceProtectedStorageContext()"), true);
        expect("nothing of a file's content logged", kept.matches("(?s).*Log\\.[a-z]\\([^;]*(text|bytes|line)\\b.*"), false);

        // The listener hears from Rust the files that move what it holds (AppNotes.heard), as appnotes.rs's own list says.
        expect("a pause", AppNotes.heard("state/quiet.toml"), "review");
        expect("the configuration", AppNotes.heard("config/config.toml"), "review");
        expect("a focus session", AppNotes.heard("data/time/running.toml"), "review");
        expect("what is due", AppNotes.heard("state/replies/due.jsonl"), "answer");
        expect("withdrawn", AppNotes.heard("state/replies/withdraw.json"), "withdraw");
        expect("answered", AppNotes.heard("state/replies/answered.json"), "review");
        expect("a mail named so: nothing", AppNotes.heard("data/mail/a/INBOX/cur/quiet.toml"), null);
        expect("the card: nothing", AppNotes.heard("state/home-card.json"), null);
        String notes = new String(Files.readAllBytes(new File(java + "AppNotes.java").toPath()), StandardCharsets.UTF_8);
        String rust = new String(Files.readAllBytes(new File(root + "/crates/sioul-app/src/appnotes.rs").toPath()), StandardCharsets.UTF_8);
        TreeSet<String> javaNames = new TreeSet<>();
        Matcher javaList = Pattern.compile("WATCHED = \\{(.*?)\\};", Pattern.DOTALL).matcher(notes);
        if (javaList.find())
            for (Matcher m = Pattern.compile("\"([^\"]+)\"").matcher(javaList.group(1).replaceAll("//[^\n]*", "")); m.find();)
                javaNames.add(m.group(1));
        TreeSet<String> rustNames = new TreeSet<>();
        Matcher rustList = Pattern.compile("const WATCHED: &\\[&str\\] = &\\[(.*?)\\];", Pattern.DOTALL).matcher(rust);
        if (rustList.find())
            for (Matcher m = Pattern.compile("\"([^\"]+)\"").matcher(rustList.group(1)); m.find();)
                rustNames.add(m.group(1));
        expect("Java's list of files that move what is held is Rust's (" + javaNames.size() + ")", javaNames, rustNames);
        expect("no file watched by Java any more", notes.contains("FileObserver"), false);

        System.out.println("KeptCheck: " + (checked - failed) + " of " + checked + " held");
        if (failed > 0)
            System.exit(1);
    }
}
