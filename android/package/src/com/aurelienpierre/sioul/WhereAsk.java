// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.Manifest;
import android.app.Activity;
import android.os.Bundle;

/**
 * Android's question for the location, asked when the person presses « Allow
 * in Android… » beside their own places (PlaceSigns.qml), never at Sioul's
 * start: the precise one, without which Android gives neither the Wi-Fi
 * network's name nor a position finer than a district, with the approximate
 * one it must be asked with. While Sioul is used only: no background location
 * is ever asked. Android answers only an activity, so this one, never seen,
 * asks and goes; Sioul reads the answer when it is back on the screen.
 */
public final class WhereAsk extends Activity
{
    private static final int ASK = 0x5150;

    @Override
    protected void onCreate(Bundle saved)
    {
        super.onCreate(saved);
        if (saved == null)
            requestPermissions(new String[] { Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION }, ASK);
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] results)
    {
        super.onRequestPermissionsResult(request, permissions, results);
        finish();
    }
}
