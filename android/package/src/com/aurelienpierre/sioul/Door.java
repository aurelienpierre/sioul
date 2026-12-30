// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.content.Context;
import android.util.Log;

import java.io.File;

/**
 * The door to Sioul's own files (docs/android.md, "Java's files"): what Java
 * reads and writes of Sioul's four folders (configuration, data, state,
 * cache), it reads and writes through Rust (crates/sioul-app/src/door.rs),
 * never by the file's place on the disk, so that a profile sealed on this
 * phone is read and written sealed. Only in a process where Sioul's library
 * can be loaded (the window's, the background step's, the listener's): it is
 * loaded here first (DoseAlarms.load).
 *
 * <p>Anything that fails (the library, the store not open yet, a damaged
 * file) is "none" or "not written": the caller keeps what it had. Java's own
 * files (its preferences, the doses' alarms, its sealed copies) are
 * {@link Kept}'s, never the door's.</p>
 *
 * <p>Checked on a computer's JVM with a stand-in for Rust
 * (android/jvm-checks/DoorCheck.java): {@link #use} replaces the natives.</p>
 */
final class Door
{
    private Door() {}

    /** What reads and writes Sioul's files: Rust, or a stand-in in the JVM checks. */
    interface Way
    {
        /** The whole file; null when there is none or it could not be read. */
        byte[] read(String path);

        /** The file written whole; whether it was. */
        boolean write(String path, byte[] bytes);

        /**
         * The whole file read alone ({@link Door#readAlone}): nothing of Sioul's
         * start run, the store opened for this read only. A stand-in reads as
         * {@link #read}.
         */
        default byte[] readAlone(Context context, String path)
        {
            return read(path);
        }

        /** What does not work, as text or JSON ({@link Door#issuesAlone}); null when the store is closed. */
        default byte[] issuesAlone(Context context, boolean json)
        {
            return null;
        }
    }

    private static native byte[] nativeRead(String path);

    private static native byte[] nativeReadAlone(Context context, String path);

    private static native byte[] nativeIssuesAlone(Context context, boolean json);

    private static native boolean nativeWrite(String path, byte[] bytes);

    /** Rust's own way, once its library is loaded in this process. */
    private static final Way RUST = new Way() {
        @Override
        public byte[] read(String path)
        {
            return nativeRead(path);
        }

        @Override
        public boolean write(String path, byte[] bytes)
        {
            return nativeWrite(path, bytes);
        }

        @Override
        public byte[] readAlone(Context context, String path)
        {
            // Started here already (a process that runs Sioul): its own door, its store open.
            if (DoseAlarms.started())
                return nativeRead(path);
            DoseAlarms.library(context);
            return nativeReadAlone(context.getApplicationContext(), path);
        }

        @Override
        public byte[] issuesAlone(Context context, boolean json)
        {
            DoseAlarms.library(context);
            return nativeIssuesAlone(context.getApplicationContext(), json);
        }
    };

    private static volatile Way way;

    /** The JVM checks' stand-in in place of Rust (null: Rust again). */
    static void use(Way standIn)
    {
        way = standIn;
    }

    private static Way way(Context context)
    {
        Way given = way;
        if (given != null)
            return given;
        DoseAlarms.load(context);
        return RUST;
    }

    /** A file of Sioul's, whole; null when there is none or it could not be read. */
    static byte[] read(Context context, File file)
    {
        try {
            return way(context).read(file.getAbsolutePath());
        } catch (Throwable e) {
            Log.w(DoseAlarms.TAG, "Door: " + file.getName() + " not read: " + e.getClass().getSimpleName());
            return null;
        }
    }

    /**
     * A file of Sioul's read alone, for the USB provider's read through the
     * store (UsbFiles.java, {@code ?through=vault}; review 17 R17-2): Sioul's
     * library loaded but none of Sioul's start (no security key listened for,
     * no putting back in clear finished, no store kept for the process), the
     * store opened for this read alone and closed after it, nothing written.
     * Null when there is none or it could not be read.
     */
    static byte[] readAlone(Context context, File file)
    {
        try {
            Way given = way;
            return (given != null ? given : RUST).readAlone(context, file.getAbsolutePath());
        } catch (Throwable e) {
            Log.w(DoseAlarms.TAG, "Door: " + file.getName() + " not read alone: " + e.getClass().getSimpleName());
            return null;
        }
    }

    /**
     * What does not work and needs fixing (docs/issues.md), for the USB
     * provider's {@code /issues}: made by Rust from Sioul's own files, as
     * {@link #readAlone} reads one, the store opened for this read alone.
     * Null when it is closed (the phone never unlocked, no key) or could not
     * be read: said so by the caller, never an empty list.
     */
    static byte[] issuesAlone(Context context, boolean json)
    {
        try {
            Way given = way;
            return (given != null ? given : RUST).issuesAlone(context, json);
        } catch (Throwable e) {
            Log.w(DoseAlarms.TAG, "Door: the problems not read: " + e.getClass().getSimpleName());
            return null;
        }
    }

    /** A file of Sioul's written whole (beside, then in place; sealed when the profile is); whether it was. */
    static boolean write(Context context, File file, byte[] bytes)
    {
        try {
            return way(context).write(file.getAbsolutePath(), bytes);
        } catch (Throwable e) {
            Log.w(DoseAlarms.TAG, "Door: " + file.getName() + " not written: " + e.getClass().getSimpleName());
            return false;
        }
    }
}
