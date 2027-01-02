// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import android.Manifest;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.location.Location;
import android.location.LocationManager;
import android.net.wifi.WifiInfo;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.CancellationSignal;
import android.os.SystemClock;
import android.util.Log;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

import org.json.JSONException;
import org.json.JSONObject;

/**
 * What this phone reads to recognise one of the person's own places
 * (docs/tasks.md, "Where a task can be done"; Rust's {@code here}): asked
 * while Sioul shows, and only when one of those places has a network or a
 * point. Nothing is kept here, nothing said in the log but that a reading
 * failed.
 * <ul>
 * <li>{@code where-state}: {precise}, whether Android lets Sioul read the
 * network's name and the precise position, its location being on.</li>
 * <li>{@code where-network}: {name}, the Wi-Fi network under way; {} without
 * one, or without the permission.</li>
 * <li>{@code where-position}: {latitude, longitude, accuracy, age}, the last
 * position any app had of this phone when it is recent, else one read now,
 * every {@link #AGAIN} at most but for {@code fresh}; {} without one.</li>
 * <li>{@code where-ask}: Android's question ({@link WhereAsk}).</li>
 * <li>{@code where-page}: Android's page for Sioul, where a permission
 * refused for good is given.</li>
 * </ul>
 */
final class WhereRead
{
    private static final String TAG = "sioul";
    /** A last position this recent is not read again, in seconds. */
    static final long RECENT = 120;
    /** Between two positions read now, in milliseconds: the phone's battery. */
    static final long AGAIN = 5 * 60 * 1000L;
    /** How long a position read now is waited for, in seconds. */
    private static final long PATIENCE = 10;
    /** When one was last read now (elapsed time). */
    private static long read = -AGAIN;

    private WhereRead()
    {
    }

    static String call(Context context, String verb, JSONObject asked) throws JSONException
    {
        switch (verb) {
        case "where-state":
            return new JSONObject().put("precise", precise(context) && on(context)).toString();
        case "where-network":
            return network(context).toString();
        case "where-position":
            return position(context, asked.optBoolean("fresh", false)).toString();
        case "where-ask":
            context.startActivity(new Intent(context, WhereAsk.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            return "true";
        case "where-page":
            return Texts.info(context) ? "true" : "false";
        default:
            return null;
        }
    }

    private static boolean precise(Context context)
    {
        return context.checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED;
    }

    private static boolean on(Context context)
    {
        LocationManager manager = context.getSystemService(LocationManager.class);
        return manager != null && manager.isLocationEnabled();
    }

    /** Android hides the name without the precise location, or while location is off. */
    @SuppressWarnings("deprecation") // The only reading that asks no callback: it still answers the app on the screen.
    private static JSONObject network(Context context) throws JSONException
    {
        JSONObject out = new JSONObject();
        if (!precise(context))
            return out;
        try {
            WifiManager wifi = context.getApplicationContext().getSystemService(WifiManager.class);
            WifiInfo info = wifi == null ? null : wifi.getConnectionInfo();
            String name = info == null ? "" : plain(info.getSSID());
            if (!name.isEmpty())
                out.put("name", name);
        } catch (RuntimeException e) {
            Log.w(TAG, "Where: network: " + Plain.kind(e));
        }
        return out;
    }

    /** A network's name as the person reads it: Android's quotes off; "" for a name hidden, unknown, or that is no text (hexadecimal, unquoted). */
    static String plain(String ssid)
    {
        if (ssid == null || ssid.length() < 3 || !ssid.startsWith("\"") || !ssid.endsWith("\""))
            return "";
        return ssid.substring(1, ssid.length() - 1);
    }

    private static JSONObject position(Context context, boolean fresh) throws JSONException
    {
        JSONObject out = new JSONObject();
        LocationManager manager = context.getSystemService(LocationManager.class);
        if (manager == null || !precise(context))
            return out;
        Location found = last(manager);
        if (due(found == null ? -1 : age(found), fresh, SystemClock.elapsedRealtime())) {
            Location now = now(context, manager);
            if (now != null)
                found = now;
        }
        if (found != null && found.hasAccuracy())
            out.put("latitude", found.getLatitude()).put("longitude", found.getLongitude()).put("accuracy", found.getAccuracy()).put("age", age(found));
        return out;
    }

    /** Whether a position is read now: none recent ({@code age} in seconds, -1 for none), and none read lately unless the person asked. */
    static synchronized boolean due(long age, boolean fresh, long now)
    {
        if (!fresh && ((age >= 0 && age <= RECENT) || now - read < AGAIN))
            return false;
        read = now;
        return true;
    }

    private static long age(Location at)
    {
        return Math.max(0, TimeUnit.NANOSECONDS.toSeconds(SystemClock.elapsedRealtimeNanos() - at.getElapsedRealtimeNanos()));
    }

    /** The newest position any app had of this phone; null without one. */
    private static Location last(LocationManager manager)
    {
        Location newest = null;
        for (String provider : manager.getProviders(true)) {
            try {
                Location at = manager.getLastKnownLocation(provider);
                if (at != null && (newest == null || at.getElapsedRealtimeNanos() > newest.getElapsedRealtimeNanos()))
                    newest = at;
            } catch (SecurityException | IllegalArgumentException e) {
                Log.w(TAG, "Where: last position: " + Plain.kind(e));
            }
        }
        return newest;
    }

    /** One position read now, by the system's own best provider; null when none came in time. Before Android 11, the last one alone. */
    private static Location now(Context context, LocationManager manager)
    {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R)
            return null;
        List<String> providers = new ArrayList<>();
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S)
            providers.add(LocationManager.FUSED_PROVIDER);
        providers.add(LocationManager.NETWORK_PROVIDER);
        providers.add(LocationManager.GPS_PROVIDER);
        List<String> there = manager.getProviders(true);
        for (String provider : providers) {
            if (!there.contains(provider))
                continue;
            Location[] found = new Location[1];
            CountDownLatch come = new CountDownLatch(1);
            CancellationSignal stop = new CancellationSignal();
            try {
                manager.getCurrentLocation(provider, stop, Runnable::run, at -> {
                    found[0] = at;
                    come.countDown();
                });
                if (!come.await(PATIENCE, TimeUnit.SECONDS))
                    stop.cancel();
            } catch (SecurityException | IllegalArgumentException e) {
                Log.w(TAG, "Where: position: " + Plain.kind(e));
            } catch (InterruptedException e) {
                stop.cancel();
                Thread.currentThread().interrupt();
            }
            return found[0];
        }
        return null;
    }
}
