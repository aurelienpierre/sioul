// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.content.Context;

import org.qtproject.qt.android.bindings.QtApplication;

/**
 * Sioul's application object, one per process (the window's, the background
 * service's, the listener's, the alarms' receivers'): it holds what the hours
 * keep between two calls into Rust (crates/sioul-app/src/hours.rs: Health's
 * blocks, today's events, the slots of time for you), made once by Rust
 * ({@code sioul_hours_new}) and handed to each call that reads the hours
 * (android/main.cpp). Held by this object, never by a static: the process's
 * own, gone with it.
 */
public class SioulApp extends QtApplication
{
    /** Rust's handle for this process; 0 before the first call that needs it. */
    private long hours;

    /** This process's handle, made at the first call (Sioul's library loaded first). */
    synchronized long hours()
    {
        if (hours == 0) {
            DoseAlarms.load(this);
            hours = nativeHoursNew();
        }
        return hours;
    }

    /**
     * The handle of {@code context}'s process; 0 when the application is not
     * this one (Rust then makes one for that call alone). Never given back
     * while the process runs: a call on another thread may hold it, and the
     * process ending frees it.
     */
    static long hours(Context context)
    {
        Context app = context.getApplicationContext();
        return app instanceof SioulApp ? ((SioulApp) app).hours() : 0;
    }

    /** android/main.cpp: Rust's {@code sioul_hours_new}. */
    static native long nativeHoursNew();

    /** android/main.cpp: Rust's {@code sioul_hours_free}, for a handle no call holds any more. */
    static native void nativeHoursFree(long hours);
}
