// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

/**
 * An error as Android's log may hold it (docs/crash-log.md, "The system's own
 * log"): its kind and where in the code it was, never its words, which may
 * name a file, a number or a person. `logline_tests` (sioul-core) reads every
 * line this package logs.
 */
final class Plain {
    private Plain()
    {
    }

    /** The error's kind: "FileNotFoundException". */
    static String kind(Throwable error)
    {
        return error == null ? "no error" : error.getClass().getSimpleName();
    }

    /** The error to hand to Log: its kind and its places in the code, those of its cause, no words. */
    static Throwable of(Throwable error)
    {
        return of(error, 3);
    }

    private static Throwable of(Throwable error, int causes)
    {
        if (error == null)
            return null;
        Throwable cause = causes > 0 && error.getCause() != error ? of(error.getCause(), causes - 1) : null;
        Throwable plain = new Throwable(error.getClass().getName(), cause);
        plain.setStackTrace(error.getStackTrace());
        return plain;
    }
}
