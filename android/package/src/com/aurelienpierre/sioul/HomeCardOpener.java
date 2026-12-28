// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;

/**
 * A line of the home screen's card tapped (HomeCard, HomeCardRows): the
 * Porch or a message on it, Now on its step, the Agenda or an event in it,
 * kept for Rust ({@link HomeCard#opened}; homecard.rs takes it when the window comes
 * up, which has it at once though it is written on a thread of its own),
 * Sioul brought up first as by its icon. A window of its own, never shown,
 * so that no intent naming a step, a message or an event stays with Sioul's
 * window, to be given again when Android restores it. Not exported.
 */
public final class HomeCardOpener extends Activity
{
    @Override
    protected void onCreate(Bundle state)
    {
        super.onCreate(state);
        // Sioul first; the tap then handed over, written on a thread of its own (I/O audit J3).
        Intent sioul = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (sioul != null)
            startActivity(sioul.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED));
        if (state == null)
            HomeCard.opened(getApplicationContext(), getIntent());
        finish();
    }
}
