// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.Manifest;
import android.app.Activity;
import android.app.role.RoleManager;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.util.Log;

/**
 * Android's questions about calls, asked from Settings ▸ Calls
 * (docs/android.md, "Calls"): "Set Sioul as your default caller ID &amp;
 * spam app?", or, asked with {@link #ASKED} {@link #HISTORY}, whether Sioul
 * may read the phone's call history (READ_CALL_LOG), or with {@link #STARS},
 * whether it may read your contacts and write their stars (READ_CONTACTS,
 * WRITE_CONTACTS; starred people both ways), or with {@link #CAMERA},
 * whether it may use the camera to read a supply's code (Settings ▸
 * Devices; the card "Read a code" asks by itself). Android answers only an
 * activity that asks for a result, so this one, never seen, asks and goes.
 * Its answer is read again by Sioul when its window comes back.
 */
public final class CallsSetup extends Activity
{
    /** The extra naming what is asked; without it, the role. */
    static final String ASKED = "asked";
    /** Asked: reading the call history. */
    static final String HISTORY = "history";
    /** Asked: reading your contacts and writing their stars (starred people both ways). */
    static final String STARS = "stars";
    /** Asked: the camera, for "Read a code" (docs/supplies.md, "Codes"). */
    static final String CAMERA = "camera";

    private static final int ASK = 0x5139;
    private static final int ASK_HISTORY = 0x513a;
    private static final int ASK_STARS = 0x513b;
    private static final int ASK_CAMERA = 0x513c;

    @Override
    protected void onCreate(Bundle saved)
    {
        super.onCreate(saved);
        if (saved != null)
            return;
        if (HISTORY.equals(getIntent().getStringExtra(ASKED))) {
            if (checkSelfPermission(Manifest.permission.READ_CALL_LOG) != PackageManager.PERMISSION_GRANTED) {
                requestPermissions(new String[] { Manifest.permission.READ_CALL_LOG }, ASK_HISTORY);
                return;
            }
            finish();
            return;
        }
        if (STARS.equals(getIntent().getStringExtra(ASKED))) {
            if (!DndContacts.writable(this)) {
                requestPermissions(new String[] { Manifest.permission.READ_CONTACTS, Manifest.permission.WRITE_CONTACTS }, ASK_STARS);
                return;
            }
            finish();
            return;
        }
        if (CAMERA.equals(getIntent().getStringExtra(ASKED))) {
            if (checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
                requestPermissions(new String[] { Manifest.permission.CAMERA }, ASK_CAMERA);
                return;
            }
            finish();
            return;
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            RoleManager roles = getSystemService(RoleManager.class);
            if (roles != null && roles.isRoleAvailable(RoleManager.ROLE_CALL_SCREENING) && !roles.isRoleHeld(RoleManager.ROLE_CALL_SCREENING)) {
                try {
                    startActivityForResult(roles.createRequestRoleIntent(RoleManager.ROLE_CALL_SCREENING), ASK);
                    return;
                } catch (ActivityNotFoundException | SecurityException e) {
                    Log.w(Calls.TAG, "Calls: Android's question could not be asked: " + Plain.kind(e));
                }
            }
        }
        finish();
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data)
    {
        super.onActivityResult(request, result, data);
        if (request == ASK)
            Log.i(Calls.TAG, "Calls: the screening role " + (result == RESULT_OK ? "given." : "not given."));
        finish();
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] results)
    {
        super.onRequestPermissionsResult(request, permissions, results);
        if (request == ASK_HISTORY)
            Log.i(Calls.TAG, "Calls: the call history " + (results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED ? "may be read." : "is not read."));
        if (request == ASK_STARS)
            Log.i(Calls.TAG, "Stars: " + (DndContacts.writable(this) ? "may be written." : "not written."));
        if (request == ASK_CAMERA)
            Log.i(Calls.TAG, "Camera: " + (results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED ? "may be used." : "not used."));
        finish();
    }
}
