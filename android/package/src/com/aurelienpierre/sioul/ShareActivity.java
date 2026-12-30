// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.app.Activity;
import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ProviderInfo;
import android.content.res.AssetFileDescriptor;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;
import android.os.Parcelable;
import android.os.Process;
import android.provider.OpenableColumns;
import android.system.ErrnoException;
import android.system.Os;
import android.content.pm.ShortcutManager;
import android.util.Log;
import android.webkit.MimeTypeMap;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashSet;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * What other apps hand Sioul to write (docs/android.md, "Sharing"): files and
 * text shared to it, or to one of your addresses straight from the share
 * sheet (MailShortcuts), and mailto: links. Each becomes a request in Sioul's
 * data folder ({@code handed/incoming/<id>.json}), which Rust makes a draft of as
 * its window comes up (crates/sioul-app/src/outside.rs); Sioul's window is
 * brought up at once.
 *
 * Shared files come as content:// addresses that Sioul may read only while
 * this activity lives. They are opened on a thread of their own (a cloud's
 * app may fetch a file before it opens), then this activity ends, and the copy
 * goes on from the open files into {@code handed/files/<id>/}, under their own names,
 * while you write. When all are copied, {@code handed/incoming/<id>.done.json} says
 * where, and Rust is told (nativeHanded) to attach them. Never shown itself.
 *
 * Not taken: a file named by its place (file://), and Sioul's own files,
 * which any app could otherwise ask Sioul to attach. Nothing is sent until
 * you press Send.
 */
public final class ShareActivity extends Activity
{
    /** The account a launcher's shortcut writes from (MailShortcuts). */
    static final String ACCOUNT = "com.aurelienpierre.sioul.extra.ACCOUNT";
    /** Sioul's shortcuts for your addresses: "mail:" and the account's id. */
    static final String PREFIX = "mail:";
    /** More files than this in one share are not taken. */
    private static final int MOST = 100;
    /** Names kept under this many bytes: Android's file names hold 255. */
    private static final int LONGEST = 200;

    /** Rust told that something was handed (android/main.cpp, outside.rs). */
    static native void nativeHanded();

    /** A shared file, open, or why not. */
    private static final class Opened
    {
        final String name;
        final String type;
        AssetFileDescriptor file;
        String error;

        Opened(String name, String type)
        {
            this.name = name;
            this.type = type;
        }
    }

    @Override
    protected void onCreate(Bundle state)
    {
        super.onCreate(state);
        // Made again (the manifest keeps it through a turn of the screen): the
        // share was taken the first time.
        if (state != null) {
            finish();
            return;
        }
        final Context app = getApplicationContext();
        final Intent intent = getIntent();
        final File handed = handed(app);
        final String id = Long.toHexString(System.currentTimeMillis()) + "-" + Long.toHexString(System.nanoTime() & 0xffffffL) + "-" + Integer.toHexString(Process.myPid());
        // A calendar file opened: its bytes for the agenda's dialog, never a
        // draft; read on a thread of its own (an app's provider may be slow),
        // this activity kept meanwhile, since Android's leave to read goes with it.
        if (calendarFile(intent)) {
            final Uri file = intent.getData();
            // Never one of Sioul's own files, whoever names it (an address of its own
            // providers, a file: path into its folders): another app could otherwise
            // have Sioul read its private files as a calendar.
            // A file of contacts (a vCard, a CSV) for the contacts' import
            // (contactimport.rs), by its type or its name; anything else as a calendar.
            final String contacts = contactsKind(intent.getType() != null ? intent.getType() : typeOf(app, file), String.valueOf(file.getLastPathSegment()));
            if (ownAddress(app, file)) {
                Toast.makeText(app, ownFileRefused(contacts != null), Toast.LENGTH_LONG).show();
                finish();
                return;
            }
            new Thread(() -> {
                try {
                    // A file of contacts goes to disk as it is read, never whole in memory
                    // (it may hold photos, up to 32 MB: review F7).
                    if (contacts != null)
                        copy(app, file, CONTACTS_MOST, new File(handed, "contacts/" + id + "." + contacts));
                    else
                        write(new File(handed, "calendar/" + id + ".ics"), read(app, file, CALENDAR_MOST));
                    runOnUiThread(this::open);
                    tell();
                } catch (IOException | RuntimeException | OutOfMemoryError e) {
                    Log.e(DoseAlarms.TAG, "Sharing: " + (contacts != null ? "a file of contacts" : "a calendar file") + " could not be kept for Sioul: " + Plain.kind(e));
                    runOnUiThread(() -> Toast.makeText(app, failed(e), Toast.LENGTH_LONG).show());
                }
                runOnUiThread(this::finish);
            }, "sioul-share").start();
            return;
        }
        final List<Uri> files = new ArrayList<>();
        final JSONArray refused = new JSONArray();
        try {
            for (Uri uri : streams(intent)) {
                if (files.size() < MOST && taken(uri))
                    files.add(uri);
                else
                    refused.put(lastPart(uri));
            }
            JSONObject request = request(intent, id, files.size(), refused);
            write(new File(handed, "incoming/" + id + ".json"), request.toString());
        } catch (JSONException | IOException | RuntimeException e) {
            Log.e(DoseAlarms.TAG, "Sharing: what was shared could not be kept for Sioul: " + Plain.kind(e));
            Toast.makeText(app, failed(e), Toast.LENGTH_LONG).show();
            finish();
            return;
        }
        used(app, intent);
        open();
        if (files.isEmpty()) {
            // Sioul's window, already up (split screen), takes it now; else when it comes up.
            new Thread(ShareActivity::tell, "sioul-share").start();
            finish();
            return;
        }
        new Thread(() -> copy(app, handed, id, files), "sioul-share").start();
    }

    /**
     * Where Rust takes what is handed (sioul_core::handed): XDG_DATA_HOME/sioul/handed
     * (android/main.cpp). Not the drafts' folder: the sharing carries that one to
     * your other devices, and a request is this phone's.
     */
    static File handed(Context context)
    {
        return new File(context.getFilesDir(), "data/sioul/handed");
    }

    /**
     * "Sioul could not take what you shared: …", in the phone's language,
     * as {@link DoseAlarms#words} picks it: Rust's words are not loaded yet.
     */
    private static String failed(Throwable e)
    {
        String why = why(e);
        boolean french = "fr".equals(Locale.getDefault().getLanguage());
        return french ? "Sioul n\u2019a pas pu prendre ce que vous avez partag\u00e9\u202f: " + why : "Sioul could not take what you shared: " + why;
    }

    /** Sioul's window brought up, as by its icon. */
    private void open()
    {
        Intent sioul = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (sioul != null)
            startActivity(sioul.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED));
    }

    /** Rust told, when Sioul's library is loaded (its window up); else it takes the request as the window comes up. */
    private static void tell()
    {
        try {
            nativeHanded();
        } catch (UnsatisfiedLinkError e) {
            // Not loaded yet: the window's start takes it.
        }
    }

    /** An address of yours chosen in the share sheet: Android ranks it higher next time. */
    private static void used(Context app, Intent intent)
    {
        try {
            String shortcut = intent.getStringExtra(Intent.EXTRA_SHORTCUT_ID);
            if (shortcut == null || !shortcut.startsWith(PREFIX))
                return;
            ShortcutManager manager = app.getSystemService(ShortcutManager.class);
            if (manager != null)
                manager.reportShortcutUsed(shortcut);
        } catch (RuntimeException e) {
            // Only a ranking lost.
        }
    }

    // ---------------------------------------------------------------- the request

    /** What Rust reads (sioul_core::handed::Handed). */
    private static JSONObject request(Intent intent, String id, int files, JSONArray refused) throws JSONException
    {
        JSONObject request = new JSONObject();
        request.put("id", id);
        request.put("account", account(intent));
        Uri data = intent.getData();
        if (data != null && "mailto".equalsIgnoreCase(data.getScheme()))
            request.put("mailto", data.toString());
        Bundle extras = intent.getExtras();
        request.put("to", strings(extras, Intent.EXTRA_EMAIL));
        request.put("cc", strings(extras, Intent.EXTRA_CC));
        request.put("bcc", strings(extras, Intent.EXTRA_BCC));
        request.put("subject", text(extras, Intent.EXTRA_SUBJECT));
        request.put("text", text(extras, Intent.EXTRA_TEXT));
        request.put("files", files);
        request.put("copier", Process.myPid());
        request.put("refused", refused);
        return request;
    }

    /** The account chosen: an address of yours in the share sheet, or a launcher's shortcut; "" for Sioul's usual one. */
    private static String account(Intent intent)
    {
        String shortcut = intent.getStringExtra(Intent.EXTRA_SHORTCUT_ID);
        if (shortcut != null && shortcut.startsWith(PREFIX))
            return shortcut.substring(PREFIX.length());
        String chosen = intent.getStringExtra(ACCOUNT);
        return chosen == null ? "" : chosen;
    }

    /** Addresses, however the app gave them: one, an array, a list. */
    @SuppressWarnings("deprecation")
    private static JSONArray strings(Bundle extras, String key)
    {
        JSONArray out = new JSONArray();
        Object value = extras == null ? null : extras.get(key);
        if (value instanceof CharSequence) {
            out.put(value.toString());
        } else if (value instanceof String[]) {
            for (String one : (String[]) value) {
                if (one != null)
                    out.put(one);
            }
        } else if (value instanceof Collection) {
            for (Object one : (Collection<?>) value) {
                if (one != null)
                    out.put(one.toString());
            }
        }
        return out;
    }

    /** A text, however the app gave it: a string, styled text, a list of them (one per paragraph). */
    @SuppressWarnings("deprecation")
    private static String text(Bundle extras, String key)
    {
        Object value = extras == null ? null : extras.get(key);
        if (value instanceof CharSequence)
            return value.toString();
        if (value instanceof Collection) {
            StringBuilder joined = new StringBuilder();
            for (Object one : (Collection<?>) value) {
                if (one == null)
                    continue;
                if (joined.length() > 0)
                    joined.append("\n\n");
                joined.append(one);
            }
            return joined.toString();
        }
        return "";
    }

    // ---------------------------------------------------------------- the files

    /**
     * The files shared: EXTRA_STREAM, one or a list, each once. Not the
     * clip's addresses: beside a text, an app may put there the picture the
     * share sheet shows, which is no attachment.
     */
    @SuppressWarnings("deprecation")
    private static List<Uri> streams(Intent intent)
    {
        Set<Uri> found = new LinkedHashSet<>();
        String action = intent.getAction();
        if (Intent.ACTION_SEND.equals(action)) {
            Object one = intent.getParcelableExtra(Intent.EXTRA_STREAM);
            if (one instanceof Uri)
                found.add((Uri) one);
        } else if (Intent.ACTION_SEND_MULTIPLE.equals(action)) {
            ArrayList<Parcelable> many = intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
            if (many != null) {
                for (Object one : many) {
                    if (one instanceof Uri)
                        found.add((Uri) one);
                }
            }
        }
        return new ArrayList<>(found);
    }

    /**
     * Whether a shared address is taken: a content:// one, of another app's
     * provider. Not a file:// one, nor one of Sioul's own providers: any app
     * could name Sioul's private files that way, to have them attached.
     */
    private boolean taken(Uri uri)
    {
        if (!ContentResolver.SCHEME_CONTENT.equals(uri.getScheme()) || uri.getAuthority() == null)
            return false;
        ProviderInfo provider = getPackageManager().resolveContentProvider(uri.getAuthority(), 0);
        return provider == null || !getPackageName().equals(provider.packageName);
    }

    private static String lastPart(Uri uri)
    {
        String last = uri.getLastPathSegment();
        return last == null || last.isEmpty() ? "?" : last;
    }

    /**
     * On a thread of its own: each file opened, then this activity let go (its
     * permission with it: the files stay open), then each copied, then Rust told.
     */
    private void copy(Context app, File handed, String id, List<Uri> uris)
    {
        ContentResolver resolver = app.getContentResolver();
        List<Opened> opened = new ArrayList<>();
        for (Uri uri : uris) {
            String type = null;
            try {
                type = resolver.getType(uri);
            } catch (RuntimeException e) {
                // No type said: the name's extension decides.
            }
            Opened file = new Opened(name(resolver, uri), type);
            try {
                file.file = resolver.openAssetFileDescriptor(uri, "r");
                if (file.file == null)
                    file.error = "no file";
            } catch (FileNotFoundException | RuntimeException e) {
                file.error = why(e);
            }
            opened.add(file);
        }
        runOnUiThread(this::finish);
        File folder = new File(handed, "files/" + id);
        JSONArray done = new JSONArray();
        Set<String> names = new HashSet<>();
        for (Opened file : opened) {
            JSONObject said = new JSONObject();
            try {
                said.put("name", file.name);
                if (file.error == null) {
                    String name = unique(names, cleaned(file.name, file.type));
                    File copy = new File(folder, name);
                    try {
                        store(file.file, folder, copy);
                        said.put("name", name);
                        said.put("path", copy.getAbsolutePath());
                    } catch (IOException | RuntimeException e) {
                        said.put("error", why(e));
                    }
                } else {
                    said.put("error", file.error);
                }
            } catch (JSONException e) {
                Log.e(DoseAlarms.TAG, "Sharing: " + Plain.kind(e));
            }
            done.put(said);
        }
        try {
            write(new File(handed, "incoming/" + id + ".done.json"), new JSONObject().put("files", done).toString());
        } catch (JSONException | IOException e) {
            Log.e(DoseAlarms.TAG, "Sharing: the copied files could not be told to Sioul: " + Plain.kind(e));
        }
        Log.i(DoseAlarms.TAG, "Sharing: " + done.length() + " files copied for a draft.");
        tell();
    }

    /** A file copied whole, or not at all: under ".part" until it is. The open file closed after. */
    private static void store(AssetFileDescriptor file, File folder, File copy) throws IOException
    {
        if (!folder.isDirectory() && !folder.mkdirs())
            throw new IOException("cannot make " + folder);
        File part = new File(folder, copy.getName() + ".part");
        try (InputStream in = file.createInputStream(); OutputStream out = new FileOutputStream(part)) {
            byte[] buffer = new byte[64 * 1024];
            int read;
            while ((read = in.read(buffer)) > 0)
                out.write(buffer, 0, read);
        } catch (IOException e) {
            part.delete();
            throw e;
        } finally {
            try {
                file.close();
            } catch (IOException e) {
                // Closed with its stream already.
            }
        }
        if (!part.renameTo(copy)) {
            part.delete();
            throw new IOException("cannot name " + copy.getName());
        }
    }

    /** A file's name as its app gives it, else the end of its address (a file chosen in a dialog too: Chosen). */
    static String name(ContentResolver resolver, Uri uri)
    {
        try (Cursor row = resolver.query(uri, new String[] { OpenableColumns.DISPLAY_NAME }, null, null, null)) {
            if (row != null && row.moveToFirst()) {
                int column = row.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (column >= 0 && !row.isNull(column)) {
                    String name = row.getString(column);
                    if (name != null && !name.trim().isEmpty())
                        return name.trim();
                }
            }
        } catch (RuntimeException e) {
            // No name said: the address's.
        }
        return lastPart(uri);
    }

    /**
     * A name a file can have in Sioul's folder, as close to the app's as
     * can be: no "/" nor hidden dot, not too long, and an extension from its
     * type when it has none (Sioul tells the recipient a file's type by it).
     */
    static String cleaned(String name, String type)
    {
        String clean = name.replace('/', '_').replace('\\', '_').replace('\0', '_').trim();
        while (clean.startsWith("."))
            clean = clean.substring(1);
        if (clean.isEmpty() || clean.endsWith(".part"))
            clean = clean.isEmpty() ? "attachment" : clean + "_";
        int dot = clean.lastIndexOf('.');
        if (dot <= 0 && type != null) {
            String extension = MimeTypeMap.getSingleton().getExtensionFromMimeType(type.toLowerCase(Locale.ROOT));
            if (extension != null)
                clean = clean + "." + extension;
        }
        while (clean.getBytes(StandardCharsets.UTF_8).length > LONGEST) {
            dot = clean.lastIndexOf('.');
            String extension = dot > 0 && clean.length() - dot <= 10 ? clean.substring(dot) : "";
            String stem = clean.substring(0, clean.length() - extension.length());
            clean = stem.substring(0, stem.offsetByCodePoints(stem.length(), -1)) + extension;
        }
        return clean;
    }

    /** "photo.jpg", then "photo (2).jpg" for a second of the same name. */
    static String unique(Set<String> taken, String name)
    {
        String candidate = name;
        int dot = name.lastIndexOf('.');
        String stem = dot > 0 ? name.substring(0, dot) : name;
        String extension = dot > 0 ? name.substring(dot) : "";
        for (int n = 2; taken.contains(candidate.toLowerCase(Locale.ROOT)); n++)
            candidate = stem + " (" + n + ")" + extension;
        taken.add(candidate.toLowerCase(Locale.ROOT));
        return candidate;
    }

    /** Why it failed, in the system's words, without Java's class names. */
    static String why(Throwable e)
    {
        String message = e.getMessage();
        return message == null || message.trim().isEmpty() ? e.getClass().getSimpleName() : message.trim();
    }

    /** A text written whole: under another name, then renamed. */
    /** The most of a calendar file read: a megabyte, and one byte to tell a larger one (calendarfile.rs). */
    private static final int CALENDAR_MOST = 1024 * 1024 + 1;

    /** The most of a file of contacts read: 32 MB (cards may carry photos), and one byte to tell a larger one (contactimport.rs). */
    private static final int CONTACTS_MOST = 32 * 1024 * 1024 + 1;

    /**
     * What a file opened holds for the contacts' import: "vcf" (a vCard),
     * "csv" (a table), or null (a calendar file, as before), by its type, else
     * by its name's extension.
     */
    static String contactsKind(String type, String name)
    {
        String t = type == null ? "" : type.toLowerCase(Locale.ROOT).split(";")[0].trim();
        String n = name == null ? "" : name.toLowerCase(Locale.ROOT);
        if (t.equals("text/vcard") || t.equals("text/x-vcard") || t.equals("text/directory") || n.endsWith(".vcf") || n.endsWith(".vcard"))
            return "vcf";
        if (t.equals("text/csv") || t.equals("text/comma-separated-values") || n.endsWith(".csv"))
            return "csv";
        return null;
    }

    /** The type the system says of an address, or null. */
    static String typeOf(Context app, Uri uri)
    {
        try {
            return app.getContentResolver().getType(uri);
        } catch (RuntimeException e) {
            return null;
        }
    }

    /** Opened as a calendar file (VIEW of a content: or file: address, never mailto:). */
    private static boolean calendarFile(Intent intent)
    {
        Uri data = intent.getData();
        if (!Intent.ACTION_VIEW.equals(intent.getAction()) || data == null || data.getScheme() == null)
            return false;
        String scheme = data.getScheme().toLowerCase(Locale.ROOT);
        return scheme.equals(ContentResolver.SCHEME_CONTENT) || scheme.equals(ContentResolver.SCHEME_FILE);
    }

    /** "Sioul does not open its own files as a calendar file." (or a file of contacts), in the phone's language. */
    private static String ownFileRefused(boolean contacts)
    {
        boolean french = "fr".equals(Locale.getDefault().getLanguage());
        if (contacts)
            return french ? "Sioul n\u2019ouvre pas ses propres fichiers comme un fichier de contacts." : "Sioul does not open its own files as a file of contacts.";
        return french ? "Sioul n\u2019ouvre pas ses propres fichiers comme un fichier d\u2019agenda." : "Sioul does not open its own files as a calendar file.";
    }

    /**
     * Sioul's own folders on this phone: its data (files, cache, databases,
     * whatever the app keeps) and its own folders on shared storage.
     */
    private static List<String> ownFolders(Context app)
    {
        List<String> roots = new ArrayList<>();
        roots.add(app.getApplicationInfo().dataDir);
        for (File folder : new File[] {app.getFilesDir(), app.getCacheDir(), app.getNoBackupFilesDir(), app.getCodeCacheDir(), app.getDataDir()}) {
            if (folder != null)
                roots.add(folder.getPath());
        }
        for (File[] folders : new File[][] {app.getExternalFilesDirs(null), app.getExternalCacheDirs(), app.getObbDirs()}) {
            for (File folder : folders) {
                // Its folder of the app on that storage (Android/data/<package>), and the one asked.
                if (folder != null) {
                    roots.add(folder.getPath());
                    if (folder.getParentFile() != null && folder.getParentFile().getName().equals(app.getPackageName()))
                        roots.add(folder.getParent());
                }
            }
        }
        return roots;
    }

    /**
     * Whether {@code path}, as the system resolves it (links followed), is one
     * of {@code roots} or inside one, each resolved too. A path that does not
     * resolve counts as inside: nothing is read on a guess.
     */
    static boolean insideOwn(String path, List<String> roots)
    {
        String real;
        try {
            real = new File(path).getCanonicalPath();
        } catch (IOException | RuntimeException e) {
            return true;
        }
        for (String root : roots) {
            if (root == null || root.isEmpty())
                continue;
            String own;
            try {
                own = new File(root).getCanonicalPath();
            } catch (IOException | RuntimeException e) {
                own = new File(root).getAbsolutePath();
            }
            if (real.equals(own) || real.startsWith(own.endsWith("/") ? own : own + "/"))
                return true;
        }
        return false;
    }

    /** An address of Sioul's own: one of its providers, or a file: path into its folders. */
    private boolean ownAddress(Context app, Uri uri)
    {
        String scheme = uri.getScheme() == null ? "" : uri.getScheme().toLowerCase(Locale.ROOT);
        if (scheme.equals(ContentResolver.SCHEME_CONTENT))
            return !taken(uri);
        return uri.getPath() == null || insideOwn(uri.getPath(), ownFolders(app));
    }

    /** What the address holds, through the system's resolver: nothing else is followed. */
    private static InputStream open(Context app, Uri uri) throws IOException
    {
        // A file: path, opened where the system resolves it, then checked again by
        // what was opened: a link put in its place meanwhile reaches nothing of Sioul's.
        if (ContentResolver.SCHEME_FILE.equalsIgnoreCase(uri.getScheme())) {
            String real = new File(String.valueOf(uri.getPath())).getCanonicalPath();
            try (ParcelFileDescriptor file = ParcelFileDescriptor.open(new File(real), ParcelFileDescriptor.MODE_READ_ONLY)) {
                String opened;
                try {
                    opened = Os.readlink("/proc/self/fd/" + file.getFd());
                } catch (ErrnoException e) {
                    throw new IOException(e);
                }
                if (insideOwn(opened, ownFolders(app)))
                    throw new IOException(ownFileRefused(false));
                return new ParcelFileDescriptor.AutoCloseInputStream(file.dup());
            }
        }
        InputStream in = app.getContentResolver().openInputStream(uri);
        if (in == null)
            throw new FileNotFoundException(String.valueOf(uri.getLastPathSegment()));
        return in;
    }

    /** What the address holds, {@code most} bytes at most. */
    private static byte[] read(Context app, Uri uri, int most) throws IOException
    {
        try (InputStream in = open(app, uri)) {
            return upTo(in, most);
        }
    }

    /**
     * What the address holds, {@code most} bytes at most, written to {@code file}
     * as it is read, a piece at a time (beside, then put in place: Rust never
     * reads half a file). A file chosen in one of Sioul's dialogs is copied
     * the same way (Chosen).
     */
    static void copy(Context app, Uri uri, int most, File file) throws IOException
    {
        File folder = file.getParentFile();
        if (folder != null && !folder.isDirectory() && !folder.mkdirs())
            throw new IOException("cannot make " + folder);
        File temporary = new File(folder, file.getName() + ".new");
        try (InputStream in = open(app, uri); FileOutputStream out = new FileOutputStream(temporary)) {
            byte[] piece = new byte[64 * 1024];
            int left = most;
            while (left > 0) {
                int read = in.read(piece, 0, Math.min(piece.length, left));
                if (read < 0)
                    break;
                out.write(piece, 0, read);
                left -= read;
            }
            out.getFD().sync();
        } catch (IOException | RuntimeException e) {
            temporary.delete();
            throw e;
        }
        if (!temporary.renameTo(file)) {
            temporary.delete();
            throw new IOException("cannot write " + file);
        }
    }

    /** At most {@code most} bytes of {@code in}. */
    private static byte[] upTo(InputStream in, int most) throws IOException
    {
        byte[] buffer = new byte[most];
        int length = 0;
        while (length < buffer.length) {
            int read = in.read(buffer, length, buffer.length - length);
            if (read < 0)
                break;
            length += read;
        }
        byte[] out = new byte[length];
        System.arraycopy(buffer, 0, out, 0, length);
        return out;
    }

    static void write(File file, String text) throws IOException
    {
        write(file, text.getBytes(StandardCharsets.UTF_8));
    }

    /** Bytes written beside, then put in place: Rust never reads half a file. */
    static void write(File file, byte[] bytes) throws IOException
    {
        File folder = file.getParentFile();
        if (folder != null && !folder.isDirectory() && !folder.mkdirs())
            throw new IOException("cannot make " + folder);
        File temporary = new File(folder, file.getName() + ".new");
        try (FileOutputStream out = new FileOutputStream(temporary)) {
            out.write(bytes);
            out.getFD().sync();
        }
        if (!temporary.renameTo(file)) {
            temporary.delete();
            throw new IOException("cannot write " + file);
        }
    }
}
