// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.Context;
import android.os.PersistableBundle;
import android.view.WindowManager;

import org.json.JSONObject;

/**
 * What only you may see: a code copied is marked sensitive (Android shows no
 * preview of it, and a keyboard that heeds the mark keeps it out of its
 * history), and Sioul's window is kept from captures and from the recent
 * apps' picture while a recovery code shows (docs/android.md, "The recovery
 * code"). Nothing of it is ever logged.
 */
final class Secrets
{
    /** A recovery code shows now. Read and written on Android's main thread. */
    private static boolean shown;

    private Secrets()
    {
    }

    /**
     * Rust's question ({@link StepService#call}, verbs "secret-…"):
     * "secret-copy" {text}, answered {copied};
     * "secret-shown" {on}, answered {asked}: whether a window was there to keep.
     */
    static String call(Context context, String verb, JSONObject asked)
    {
        switch (verb) {
        case "secret-copy":
            return Attachments.said("copied", copy(context, asked.optString("text", ""))).toString();
        case "secret-shown":
            return Attachments.said("asked", show(context, asked.optBoolean("on", false))).toString();
        default:
            return null;
        }
    }

    /** {@code text} on the clipboard, marked sensitive: whether it is there. */
    static boolean copy(Context context, String text)
    {
        ClipboardManager clipboard = text == null || text.isEmpty() ? null : context.getSystemService(ClipboardManager.class);
        if (clipboard == null)
            return false;
        ClipData clip = ClipData.newPlainText("Sioul", text);
        PersistableBundle extras = new PersistableBundle();
        extras.putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true);
        clip.getDescription().setExtras(extras);
        clipboard.setPrimaryClip(clip);
        return true;
    }

    /** A recovery code shows, or no longer. The window's activity only; any thread. */
    private static boolean show(Context context, boolean on)
    {
        if (!(context instanceof Activity))
            return false;
        Activity activity = (Activity) context;
        activity.runOnUiThread(() -> {
            shown = on;
            if (on)
                activity.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
            else if (!SecurityKeyLink.wanted())
                activity.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_SECURE);
        });
        return true;
    }

    /** Whether a recovery code shows: a security key let go leaves the window kept then. Android's main thread. */
    static boolean showing()
    {
        return shown;
    }
}
