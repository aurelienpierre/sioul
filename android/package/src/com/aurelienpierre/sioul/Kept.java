// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.content.Context;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Log;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.RandomAccessFile;
import java.nio.channels.FileLock;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.Key;
import java.security.KeyStore;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Java's own files, sealed (docs/android.md, "Java's files"): what Java reads
 * or writes where Rust is not loaded, or must not be waited for (the home
 * screen's card, the call screening during a ringing call, the texts'
 * results as Android hands them), kept out of Sioul's four folders, in the
 * app's device-protected storage ({@code kept/}), each file sealed with
 * AES-256-GCM under a key that Android's KeyStore keeps and never lets out
 * ({@link #ALIAS}). The key asks for no unlocking, so that the call screening
 * reads its notes before the phone's first unlock after a restart; what
 * protects the files then is Android's file encryption and the KeyStore.
 *
 * <p>The call screening's table stays in clear here (decision B49 of
 * 3 December 2026, {@link #clear}): read during a ringing call, before the
 * first unlock too, under Android's own file encryption alone. Everything
 * else is sealed.</p>
 *
 * <p>Rust reaches these files through {@link #call} (StepService.call, verb
 * "kept"; crates/sioul-app/src/kept.rs), by their names under the folder:
 * "home-card.json", "calls/held.jsonl". A whole file is sealed as one piece,
 * bound to its name; a file of lines (a journal) is sealed line by line, so
 * that a line is added without reading the rest. A file that does not open
 * (damaged, another key) reads as none, a line that does not open is passed
 * over: never taken for content. Every change is made under one lock shared
 * by Sioul's processes ({@code kept/.lock}), and a whole file is written
 * beside, then renamed: a reader finds the old content or the new.</p>
 *
 * <p>Checked on a computer's JVM (android/jvm-checks/KeptCheck.java) with a
 * stand-in for the KeyStore's key ({@link #use}).</p>
 */
final class Kept
{
    private Kept() {}

    /** The KeyStore's key that seals Java's own files. */
    static final String ALIAS = "sioul-kept";
    /** The folder in the app's device-protected storage. */
    static final String FOLDER = "kept";
    /** A whole sealed file begins so, then the IV and the sealed bytes. */
    private static final byte[] MAGIC = "sioul-kept 1\n".getBytes(StandardCharsets.US_ASCII);
    /** A sealed line begins so, then the IV and the sealed bytes in Base64. */
    static final String LINE = "k1:";
    private static final int IV = 12;

    /** What seals and opens: the KeyStore's key, or a stand-in in the JVM checks. */
    interface Seal
    {
        /** The IV, then `plain` sealed and bound to `bound`. */
        byte[] seal(byte[] plain, byte[] bound) throws GeneralSecurityException;

        /** `sealed` (the IV, then the sealed bytes) opened, checked against `bound`. */
        byte[] open(byte[] sealed, byte[] bound) throws GeneralSecurityException;
    }

    /** AES-256-GCM under a key Android's KeyStore keeps, made once, under the folder's lock. */
    private static final class KeyStoreSeal implements Seal
    {
        private SecretKey key;

        private synchronized SecretKey key() throws GeneralSecurityException
        {
            if (key != null)
                return key;
            KeyStore store = KeyStore.getInstance("AndroidKeyStore");
            try {
                store.load(null);
            } catch (IOException e) {
                throw new GeneralSecurityException(e);
            }
            Key found = store.getKey(ALIAS, null);
            if (found instanceof SecretKey) {
                key = (SecretKey) found;
                return key;
            }
            KeyGenerator maker = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
            maker.init(new KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                           .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                           .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                           .setKeySize(256)
                           .build());
            key = maker.generateKey();
            return key;
        }

        @Override
        public byte[] seal(byte[] plain, byte[] bound) throws GeneralSecurityException
        {
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, key());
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
            if (sealed.length < IV + 16)
                throw new GeneralSecurityException("too short");
            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.DECRYPT_MODE, key(), new GCMParameterSpec(128, sealed, 0, IV));
            cipher.updateAAD(bound);
            return cipher.doFinal(sealed, IV, sealed.length - IV);
        }
    }

    private static final Seal KEYSTORE = new KeyStoreSeal();
    private static volatile Seal standIn;

    /** The JVM checks' stand-in in place of the KeyStore (null: the KeyStore again). */
    static void use(Seal seal)
    {
        standIn = seal;
    }

    private static Seal seal()
    {
        Seal given = standIn;
        return given != null ? given : KEYSTORE;
    }

    /** The folder of Java's own files, in device-protected storage (readable before the first unlock). */
    static File folder(Context context)
    {
        File folder = new File(context.createDeviceProtectedStorageContext().getFilesDir(), FOLDER);
        folder.mkdirs();
        adopt(context, folder);
        return folder;
    }

    /** Whether a file stays in clear here (B49): the call screening's table alone. */
    static boolean clear(File file)
    {
        return file.getName().equals(Calls.TABLE);
    }

    /** What a file's content is bound to: its name, so that no sealed content opens under another. */
    private static byte[] bound(File file)
    {
        return ("sioul-kept\u001f" + file.getName()).getBytes(StandardCharsets.UTF_8);
    }

    // ---------------------------------------------------------------- the lock

    private static final Object HERE = new Object();

    /** Something done under the folder's lock, in this process and between Sioul's. */
    private interface Locked<T>
    {
        T run() throws IOException, GeneralSecurityException;
    }

    @SuppressWarnings("try")
    private static <T> T locked(File file, T failed, Locked<T> what)
    {
        File folder = file.getParentFile();
        File top = folder;
        while (top != null && !top.getName().equals(FOLDER) && top.getParentFile() != null)
            top = top.getParentFile();
        if (top == null || !top.getName().equals(FOLDER))
            top = folder;
        synchronized (HERE) {
            if (folder != null)
                folder.mkdirs();
            try (RandomAccessFile lock = new RandomAccessFile(new File(top, ".lock"), "rw"); FileLock held = lock.getChannel().lock()) {
                return what.run();
            } catch (IOException | GeneralSecurityException | RuntimeException e) {
                say(file.getName() + ": " + e.getClass().getSimpleName());
                return failed;
            }
        }
    }

    /** A failure in the log (the file's name and the error's kind, never content); nothing where Log is a stub. */
    private static void say(String what)
    {
        try {
            Log.w(DoseAlarms.TAG, "Kept: " + what);
        } catch (RuntimeException e) {
            // The JVM checks' android.jar: no log there.
        }
    }

    // ---------------------------------------------------------------- whole files

    private static byte[] raw(File file) throws IOException
    {
        try (InputStream in = new FileInputStream(file)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buffer = new byte[64 * 1024];
            int read;
            while ((read = in.read(buffer)) > 0)
                out.write(buffer, 0, read);
            return out.toByteArray();
        }
    }

    private static void rawWhole(File file, byte[] bytes) throws IOException
    {
        File fresh = new File(file.getParentFile(), "." + file.getName() + ".new");
        try (FileOutputStream out = new FileOutputStream(fresh)) {
            out.write(bytes);
            out.getFD().sync();
        }
        if (!fresh.renameTo(file)) {
            fresh.delete();
            throw new IOException("not put in place");
        }
    }

    /** A whole file, opened; null when there is none or it does not open. What waits to be written comes first ({@link #writeTextSoon}). */
    static byte[] read(File file)
    {
        byte[] waiting = waiting(file);
        if (waiting != null)
            return waiting;
        return locked(file, null, () -> readNow(file));
    }

    private static byte[] readNow(File file) throws IOException, GeneralSecurityException
    {
        if (!file.isFile())
            return null;
        byte[] bytes = raw(file);
        if (clear(file))
            return bytes;
        if (bytes.length < MAGIC.length || !Arrays.equals(Arrays.copyOf(bytes, MAGIC.length), MAGIC))
            return null;
        return seal().open(Arrays.copyOfRange(bytes, MAGIC.length, bytes.length), bound(file));
    }

    /** A whole file's text; null when there is none or it does not open. */
    static String text(File file)
    {
        byte[] bytes = read(file);
        return bytes == null ? null : new String(bytes, StandardCharsets.UTF_8);
    }

    /** A whole file written, sealed (in clear for the table): beside, then in place. Whether it was. */
    static boolean write(File file, byte[] bytes)
    {
        return locked(file, false, () -> {
            writeNow(file, bytes);
            return true;
        });
    }

    private static void writeNow(File file, byte[] bytes) throws IOException, GeneralSecurityException
    {
        if (clear(file)) {
            rawWhole(file, bytes);
            return;
        }
        byte[] sealed = seal().seal(bytes, bound(file));
        byte[] out = new byte[MAGIC.length + sealed.length];
        System.arraycopy(MAGIC, 0, out, 0, MAGIC.length);
        System.arraycopy(sealed, 0, out, MAGIC.length, sealed.length);
        rawWhole(file, out);
    }

    static boolean writeText(File file, String text)
    {
        return write(file, text.getBytes(StandardCharsets.UTF_8));
    }

    /** A file gone; whether it is (none there counts). What waited to be written under its name is dropped, never written after. */
    static boolean delete(File file)
    {
        dropWaiting(file);
        return locked(file, false, () -> !file.exists() || file.delete());
    }

    // ---------------------------------------------------------------- written soon

    /**
     * Whole files handed over to be written on a thread of their own, by
     * their names at the folder's top: what a reader in this process gets
     * until they are in place, so that none is missed for being written
     * late; one removed meanwhile is never written. Guarded by itself, held
     * for a copy alone, never across a read or a write.
     */
    private static final Map<String, byte[]> SOON = new HashMap<>();

    /**
     * A whole file at the folder's top (`name`, no folder in it) written
     * soon, on a thread of its own ("sioul-kept"): nothing read, written nor
     * waited for on the caller's thread (Android's main thread, as a tap
     * opens Sioul), the folder found on that thread too. Readers in this
     * process ({@link #read}, {@link #text}, Rust's "read") have it at once.
     *
     * @param context any of the app's
     * @param name the file's name, at the folder's top
     * @param text what it holds
     * @return whether it was handed over: false for a name with a folder in it
     */
    static boolean writeTextSoon(final Context context, final String name, String text)
    {
        final byte[] bytes = handOver(name, text);
        if (bytes == null)
            return false;
        new Thread(() -> written(new File(folder(context), name), bytes), "sioul-kept").start();
        return true;
    }

    /**
     * `text` handed over under `name`, in memory alone: what this process's
     * readers have from now on, until {@link #written} puts it in place.
     *
     * @param name the file's name, at the folder's top
     * @param text what it holds
     * @return the bytes to write, or null for a name with a folder in it
     */
    static byte[] handOver(String name, String text)
    {
        if (name.isEmpty() || name.indexOf('/') >= 0)
            return null;
        byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        synchronized (SOON) {
            SOON.put(name, bytes);
        }
        return bytes;
    }

    /**
     * A file handed over ({@link #writeTextSoon}) put in place, unless it was
     * removed or handed over again meanwhile; whether that is so. Failed, it
     * stays in memory for this process's readers.
     */
    static boolean written(final File file, final byte[] bytes)
    {
        return locked(file, false, () -> {
            synchronized (SOON) {
                if (SOON.get(file.getName()) != bytes)
                    return true;
            }
            writeNow(file, bytes);
            synchronized (SOON) {
                SOON.remove(file.getName(), bytes);
            }
            return true;
        });
    }

    /** What waits to be written under `file`'s name at the folder's top, a copy; null when nothing does. */
    private static byte[] waiting(File file)
    {
        File folder = file.getParentFile();
        if (folder == null || !folder.getName().equals(FOLDER))
            return null;
        synchronized (SOON) {
            byte[] bytes = SOON.get(file.getName());
            return bytes == null ? null : bytes.clone();
        }
    }

    private static void dropWaiting(File file)
    {
        File folder = file.getParentFile();
        if (folder == null || !folder.getName().equals(FOLDER))
            return;
        synchronized (SOON) {
            SOON.remove(file.getName());
        }
    }

    /** {size on the disk, last change (ms)}; null when there is none. */
    static long[] stamp(File file)
    {
        return file.isFile() ? new long[] { file.length(), file.lastModified() } : null;
    }

    // ---------------------------------------------------------------- files of lines

    private static String sealLine(File file, String line) throws GeneralSecurityException
    {
        if (clear(file))
            return line;
        return LINE + java.util.Base64.getEncoder().encodeToString(seal().seal(line.getBytes(StandardCharsets.UTF_8), bound(file)));
    }

    private static String openLine(File file, String line)
    {
        if (clear(file))
            return line;
        if (!line.startsWith(LINE))
            return null;
        try {
            return new String(seal().open(java.util.Base64.getDecoder().decode(line.substring(LINE.length())), bound(file)), StandardCharsets.UTF_8);
        } catch (GeneralSecurityException | IllegalArgumentException e) {
            return null;
        }
    }

    /** A line added at the end, sealed alone, flushed. Whether it was. */
    static boolean append(File file, String line)
    {
        return locked(file, false, () -> {
            appendNow(file, List.of(line));
            return true;
        });
    }

    private static void appendNow(File file, List<String> lines) throws IOException, GeneralSecurityException
    {
        StringBuilder out = new StringBuilder();
        for (String line : lines)
            out.append(sealLine(file, line)).append('\n');
        try (FileOutputStream stream = new FileOutputStream(file, true)) {
            stream.write(out.toString().getBytes(StandardCharsets.UTF_8));
            stream.getFD().sync();
        }
    }

    /** The lines on the disk, as written (sealed), the last cut line left out. */
    private static List<String> rawLines(File file) throws IOException
    {
        List<String> out = new ArrayList<>();
        if (!file.isFile())
            return out;
        String text = new String(raw(file), StandardCharsets.UTF_8);
        int start = 0;
        for (int end = text.indexOf('\n'); end >= 0; end = text.indexOf('\n', start)) {
            out.add(text.substring(start, end));
            start = end + 1;
        }
        return out;
    }

    /** Every line that opens, in order; none when there is no file. */
    static List<String> lines(File file)
    {
        List<String> none = new ArrayList<>();
        return locked(file, none, () -> {
            List<String> out = new ArrayList<>();
            for (String line : rawLines(file)) {
                String opened = openLine(file, line);
                if (opened != null && !opened.isEmpty())
                    out.add(opened);
            }
            return out;
        });
    }

    /**
     * The file's lines replaced by `kept`, then those added since the reader
     * read `seen` lines on the disk (a line Java appended meanwhile is never
     * lost). Whether it was.
     */
    static boolean keepLines(File file, int seen, List<String> kept)
    {
        return locked(file, false, () -> {
            List<String> now = rawLines(file);
            StringBuilder out = new StringBuilder();
            for (String line : kept)
                out.append(sealLine(file, line)).append('\n');
            for (int i = Math.max(0, seen); i < now.size(); i++)
                out.append(now.get(i)).append('\n');
            rawWhole(file, out.toString().getBytes(StandardCharsets.UTF_8));
            return true;
        });
    }

    /** How many lines are on the disk now (`seen` for keepLines). */
    static int count(File file)
    {
        return locked(file, 0, () -> rawLines(file).size());
    }

    // ---------------------------------------------------------------- Rust's verbs

    /** A name under the folder: letters, digits, '.', '-', '_' and one '/' between parts; never "..". */
    static boolean named(String name)
    {
        if (name == null || name.isEmpty() || name.length() > 200 || name.startsWith("/") || name.endsWith("/"))
            return false;
        for (String part : name.split("/", -1)) {
            if (part.isEmpty() || part.startsWith("."))
                return false;
            for (char c : part.toCharArray())
                if (!(Character.isLetterOrDigit(c) && c < 128) && c != '.' && c != '-' && c != '_')
                    return false;
        }
        return true;
    }

    /**
     * Rust's question (StepService.call "kept"; crates/sioul-app/src/kept.rs):
     * {verb, name, …} answered in JSON. "read" {text} or {}; "write" {text}
     * {ok}; "remove" {ok}; "aside" {ok}, a file that does not open renamed
     * to its name and ".unread"; "lines" {lines, seen}; "keep" {seen, lines} {ok};
     * "stamp" {size, at} or {}. Pure but for the folder: KeptCheck.
     */
    static String call(File folder, JSONObject asked) throws JSONException
    {
        String name = asked.optString("name", "");
        JSONObject out = new JSONObject();
        if (!named(name))
            return out.put("refused", true).toString();
        File file = new File(folder, name);
        switch (asked.optString("verb", "")) {
        case "read": {
            String text = text(file);
            if (text != null)
                out.put("text", text);
            return out.toString();
        }
        case "write":
            return out.put("ok", writeText(file, asked.optString("text", ""))).toString();
        case "remove":
            return out.put("ok", delete(file)).toString();
        case "aside": {
            File aside = new File(folder, name + ".unread");
            return out.put("ok", locked(file, false, () -> file.renameTo(aside))).toString();
        }
        case "lines": {
            int seen = count(file);
            List<String> lines = lines(file);
            return out.put("lines", new JSONArray(lines)).put("seen", seen).toString();
        }
        case "keep": {
            JSONArray given = asked.optJSONArray("lines");
            List<String> kept = new ArrayList<>();
            for (int i = 0; given != null && i < given.length(); i++)
                kept.add(given.optString(i, ""));
            return out.put("ok", keepLines(file, asked.optInt("seen", 0), kept)).toString();
        }
        case "stamp": {
            long[] stamp = stamp(file);
            if (stamp != null)
                out.put("size", stamp[0]).put("at", stamp[1]);
            return out.toString();
        }
        default:
            return out.put("refused", true).toString();
        }
    }

    // ---------------------------------------------------------------- the files of the version before

    /** Java's files as the version before kept them in clear in Sioul's state folder: {its old place, its name here}. */
    static final String[][] BEFORE = {
        { "state/sioul/calls/table.json", "calls/table.json" },
        { "state/sioul/calls/held.jsonl", "calls/held.jsonl" },
        { "state/sioul/calls/through-here.json", "calls/through-here.json" },
        { "state/sioul/calls/recent.json", "calls/recent.json" },
        { "state/sioul/calls/emergency.json", "calls/emergency.json" },
        { "state/sioul/calls/called.json", "calls/called.json" },
        { "state/sioul/texts/results.jsonl", "texts/results.jsonl" },
        { "state/sioul/texts/results-aside.jsonl", "texts/results.jsonl" },
        { "state/sioul/home-card-opened", "home-card-opened" },
    };

    private static volatile boolean adopted;

    /**
     * Java's files the version before left in clear in Sioul's state folder,
     * taken in once per process: each read, kept here (a file of lines added
     * to the lines here), then removed. Before the first unlock the old
     * places cannot be read (credential-encrypted storage): looked at again
     * at the next call.
     */
    private static void adopt(Context context, File folder)
    {
        if (adopted)
            return;
        File files;
        try {
            files = context.getFilesDir();
        } catch (RuntimeException e) {
            return;
        }
        if (files == null || !files.isDirectory())
            return;
        adoptIn(files, folder);
        adopted = true;
    }

    /** `adopt`'s work, from the app's files folder into this one. Pure: KeptCheck. */
    static void adoptIn(File files, File folder)
    {
        for (String[] pair : BEFORE) {
            File old = new File(files, pair[0]);
            if (!old.isFile())
                continue;
            File here = new File(folder, pair[1]);
            boolean done = locked(here, false, () -> {
                byte[] bytes = raw(old);
                if (pair[1].endsWith(".jsonl")) {
                    List<String> lines = new ArrayList<>();
                    for (String line : new String(bytes, StandardCharsets.UTF_8).split("\n"))
                        if (!line.trim().isEmpty())
                            lines.add(line);
                    appendNow(here, lines);
                } else if (!here.isFile()) {
                    writeNow(here, bytes);
                }
                Arrays.fill(bytes, (byte) 0);
                return true;
            });
            if (done)
                old.delete();
        }
    }
}
