// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.app.Activity;
import android.content.Context;
import android.os.Build;
import android.util.Log;
import android.view.View;
import android.view.WindowInsets;

/**
 * The room the on-screen keyboard takes at the bottom of the window, told to
 * Rust (devicekind.rs, `sioul_keyboard_room`) in Qt's points, so that the
 * window lays everything out above it (main.qml: the safe area's bottom
 * margin; docs/android.md, "The keyboard").
 *
 * Android 15 and later draw an app targeting SDK 35 or more edge to edge:
 * the window keeps its whole height when the keyboard comes, and the app
 * must leave the keyboard's room itself. Qt 6.11 gives the window the system
 * bars and the display's cutout as its safe area, never the keyboard, and
 * tells the keyboard's height only when the manifest names no soft-input
 * mode, which Sioul's does (adjustResize). So a field low on the screen, or a
 * long text being written (a mail, a note), went under the keyboard.
 *
 * Read on the window's decor view, whose own handling of the insets runs
 * first and is kept (Qt's listener is on its own view, below it): the
 * keyboard's bottom inset, less the navigation bar's, which the safe area
 * already leaves.
 */
final class KeyboardRoom
{
    private static final String TAG = "Sioul";

    /** Rust's side: the keyboard's room in points, 0 when it is down. */
    static native void nativeRoom(int points);

    private static boolean watched;
    private static int told = -1;

    private KeyboardRoom()
    {
    }

    /** Followed from now on, once per process; the window's activity only. */
    static synchronized void watch(Context context)
    {
        if (watched || !(context instanceof Activity) || Build.VERSION.SDK_INT < Build.VERSION_CODES.R)
            return;
        watched = true;
        final Activity activity = (Activity) context;
        activity.runOnUiThread(() -> {
            try {
                View decor = activity.getWindow().getDecorView();
                decor.setOnApplyWindowInsetsListener((view, insets) -> {
                    WindowInsets applied = view.onApplyWindowInsets(insets);
                    tell(view, insets);
                    return applied;
                });
                decor.requestApplyInsets();
            } catch (RuntimeException e) {
                Log.w(TAG, "The keyboard's room: not followed: " + Plain.kind(e));
            }
        });
    }

    private static void tell(View view, WindowInsets insets)
    {
        int bars = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout()).bottom;
        int keyboard = insets.isVisible(WindowInsets.Type.ime()) ? insets.getInsets(WindowInsets.Type.ime()).bottom : 0;
        float density = view.getResources().getDisplayMetrics().density;
        int points = Math.round(Math.max(0, keyboard - bars) / (density > 0f ? density : 1f));
        if (points == told)
            return;
        told = points;
        try {
            nativeRoom(points);
        } catch (UnsatisfiedLinkError e) {
            // Sioul's library not loaded yet: said again at the next change.
            told = -1;
        }
    }
}
