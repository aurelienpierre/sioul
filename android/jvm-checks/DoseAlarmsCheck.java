// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

package com.aurelienpierre.sioul;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.Map;
import java.util.TreeMap;

/**
 * What Android holds of the doses' alarms, decided on the JVM
 * (DoseAlarms.Plan; the check of 1b6795e, H1 and M6). Two processes of Sioul
 * (the window's and :steps') hand Android the doses in turn, each from the
 * one record they share: whichever hands, in whichever order, Android holds
 * what the last hand listed; none cancelled for another's old list, none
 * doubled, none missed. A dose its receiver asked again later (sleep) is kept
 * at that time by a hand that still lists its dose; a dose past, never
 * armed, is left alone; a process's first hand arms again what is to come,
 * and what is due within the half hour (the chain check of e3505f7, low 24),
 * never one that rang, whose decision may be running (the A4 check, #0 and
 * #22); a dose that replaced one whose reminder was taken away as gone, past
 * the half hour, is armed once, at once (the A4 check, #1). A dose reminded
 * that Rust still lists, to remind again until it is answered, keeps its
 * alarm at its next repeat, armed even when it never was or is long past its
 * own time; no longer listed, it is cancelled as before; and a repeat alone
 * sounds again over the reminder shown, which it replaces.
 */
public final class DoseAlarmsCheck
{
    static int failed = 0;
    static int checked = 0;
    static final long MIN = 60_000L;

    static void expect(String what, Object got, Object wanted)
    {
        checked++;
        if (!String.valueOf(got).equals(String.valueOf(wanted))) {
            failed++;
            System.out.println("FAIL " + what + ": " + got + " (expected " + wanted + ")");
        }
    }

    /** Android's alarms (key → time), the record both processes share, and each process's own flag. */
    static final class Phone
    {
        final Map<String, Long> android = new TreeMap<>();
        String record = "[]";
        /** How many alarms the hands gave Android, in all. */
        int armed;
    }

    /** The processes of Sioul's that run (their pids), as Android would list them. */
    static final java.util.Set<Integer> RUNNING = new java.util.HashSet<>();
    static int pids;

    static final class Process
    {
        boolean armedHere;
        final int pid = ++pids;

        Process()
        {
            RUNNING.add(pid);
        }

        /** Killed, or crashed: its decisions with it. */
        void dies()
        {
            RUNNING.remove(pid);
        }
    }

    static JSONArray doses(Object... keysAndTimes) throws Exception
    {
        JSONArray out = new JSONArray();
        for (int i = 0; i < keysAndTimes.length; i += 2) {
            JSONObject dose = new JSONObject();
            dose.put("key", keysAndTimes[i]);
            dose.put("at", keysAndTimes[i + 1]);
            dose.put("title", "Lumiel");
            out.put(dose);
        }
        return out;
    }

    /** A hand, as DoseAlarms.set makes it, the record's lock held. */
    static void hand(Phone phone, Process process, JSONArray doses, long now) throws Exception
    {
        DoseAlarms.Plan plan = DoseAlarms.Plan.of(new JSONArray(phone.record), doses, now, process.armedHere, (pid, boot) -> boot == 1 && RUNNING.contains(pid));
        for (String key : plan.cancel)
            phone.android.remove(key);
        for (JSONObject dose : plan.arm) {
            phone.android.put(dose.optString("key"), dose.optLong("at"));
            phone.armed++;
        }
        phone.record = plan.record.toString();
        process.armedHere = true;
    }

    /** An alarm that rang at `at`, decided by `by`: out of Android's hands, noted in the record (DoseReceiver, DoseAlarms.rang). */
    static void rings(Phone phone, String key, long at, Process by) throws Exception
    {
        phone.android.remove(key);
        phone.record = DoseAlarms.Plan.rangIn(new JSONArray(phone.record), key, at, by.pid, 1).toString();
    }

    /** Rust's tag on a dose that replaced a gone one (`replaces`). */
    static JSONArray tagged(JSONArray doses, String key, String gone) throws Exception
    {
        for (int i = 0; i < doses.length(); i++)
            if (key.equals(doses.getJSONObject(i).optString("key")))
                doses.getJSONObject(i).put("replaces", gone);
        return doses;
    }

    /** A receiver's asking again later, as DoseAlarms.again makes it. */
    static void again(Phone phone, String key, long at) throws Exception
    {
        phone.android.put(key, at);
        phone.record = DoseAlarms.Plan.againIn(new JSONArray(phone.record), key, at, "Lumiel").toString();
    }

    /** Rust's tag on a dose reminded already, listed at its next repeat (`repeat`). */
    static JSONArray repeating(JSONArray doses, String key) throws Exception
    {
        for (int i = 0; i < doses.length(); i++)
            if (key.equals(doses.getJSONObject(i).optString("key")))
                doses.getJSONObject(i).put("repeat", true);
        return doses;
    }

    /** A reminder shown, as DoseReceiver.decided makes it: out of the record (DoseAlarms.reminded), then asked again at `at` when Rust says so. */
    static void shown(Phone phone, String key, long again) throws Exception
    {
        phone.record = DoseAlarms.Plan.remindedIn(new JSONArray(phone.record), key).toString();
        if (again > 0)
            again(phone, key, again);
    }

    /** The names an entry of the record holds, in order. */
    static String names(String record, int which) throws Exception
    {
        return new java.util.TreeSet<>(new JSONArray(record).getJSONObject(which).keySet()).toString();
    }

    static String read(java.nio.file.Path file) throws java.io.IOException
    {
        return new String(java.nio.file.Files.readAllBytes(file), java.nio.charset.StandardCharsets.UTF_8);
    }

    /** A method's body in a source, from its signature to its closing brace at four spaces. */
    static String body(String source, String signature)
    {
        int at = source.indexOf(signature);
        if (at < 0)
            return "";
        int end = source.indexOf("\n    }\n", at);
        return end < 0 ? source.substring(at) : source.substring(at, end);
    }

    /**
     * A reminded dose still listed keeps its alarm at its next repeat: Corvan
     * at 08:00 reminded at 08:00, to remind again every quarter of an hour.
     * Its receiver asks again at 08:15; Rust lists it from then on at its
     * next repeat, its key its dose's own time.
     */
    static void aRemindedDoseStillListedKeepsItsAlarmAtItsNextRepeat() throws Exception
    {
        long h0755 = 7 * 60 * MIN + 55 * MIN, h0800 = 8 * 60 * MIN, h0815 = h0800 + 15 * MIN, h0830 = h0800 + 30 * MIN;
        Phone phone = new Phone();
        Process steps = new Process();
        hand(phone, steps, doses("corvan@0800", h0800), h0755);
        rings(phone, "corvan@0800", h0800, steps);
        shown(phone, "corvan@0800", h0815);
        int armed = phone.armed;
        hand(phone, steps, repeating(doses("corvan@0800", h0815), "corvan@0800"), h0800 + MIN);
        expect("reminded, listed at its next repeat: its alarm kept there", phone.android, "{corvan@0800=" + h0815 + "}");
        expect("kept, not given again", phone.armed, armed);
        expect("the record holds its key, its time and its name, nothing of the repeat", names(phone.record, 0), "[at, key, title]");
        hand(phone, new Process(), repeating(doses("corvan@0800", h0815), "corvan@0800"), h0800 + 2 * MIN);
        expect("the other process's first hand: given again at its repeat (a stop by force forgets it)", phone.android + " " + phone.armed, "{corvan@0800=" + h0815 + "} " + (armed + 1));
        // The repeat rings at 08:15, shown again; asked again at 08:30, listed there.
        rings(phone, "corvan@0800", h0815, steps);
        hand(phone, steps, repeating(doses("corvan@0800", h0815), "corvan@0800"), h0815 + 5_000);
        expect("its repeat rung, decided still: not rung twice", phone.android, "{}");
        shown(phone, "corvan@0800", h0830);
        hand(phone, steps, repeating(doses("corvan@0800", h0830), "corvan@0800"), h0815 + MIN);
        expect("repeated: its alarm at the next repeat", phone.android, "{corvan@0800=" + h0830 + "}");
        // A reminder shown that asked nothing again (an alarm that died before it asked): the hand arms its repeat.
        Phone silent = new Phone();
        hand(silent, steps, doses("corvan@0800", h0800), h0755);
        rings(silent, "corvan@0800", h0800, steps);
        shown(silent, "corvan@0800", 0);
        hand(silent, steps, repeating(doses("corvan@0800", h0815), "corvan@0800"), h0800 + MIN);
        expect("shown, nothing asked again: armed at its repeat by the hand", silent.android, "{corvan@0800=" + h0815 + "}");
        // Its receiver died at 08:15 with its decision (a kill): Rust lists the next repeat, and the hand arms it.
        rings(silent, "corvan@0800", h0815, steps);
        Process other = new Process();
        hand(silent, other, repeating(doses("corvan@0800", h0830), "corvan@0800"), h0815 + 2 * MIN);
        expect("a repeat whose decision died: the next one armed", silent.android, "{corvan@0800=" + h0830 + "}");
        // Every half hour, looked at between two repeats (08:15, a mark made elsewhere): a hand moves the
        // look to the repeat, as a hand always ended the quarter-hour look; without a hand it stays.
        Phone half = new Phone();
        hand(half, steps, doses("corvan@0800", h0800), h0755);
        rings(half, "corvan@0800", h0800, steps);
        shown(half, "corvan@0800", h0815);
        expect("looked at again within the quarter of an hour", half.android, "{corvan@0800=" + h0815 + "}");
        hand(half, steps, repeating(doses("corvan@0800", h0830), "corvan@0800"), h0800 + MIN);
        expect("a hand: at its repeat, the look between ended as before", half.android, "{corvan@0800=" + h0830 + "}");
        // Asleep at its repeat: its receiver asks again at waking, and no hand listing an earlier repeat wakes it.
        long h2300 = 23 * 60 * MIN, h0700 = 31 * 60 * MIN;
        Phone asleep = new Phone();
        hand(asleep, steps, doses("lumiel@2300", h2300), h2300 - 5 * MIN);
        rings(asleep, "lumiel@2300", h2300, steps);
        shown(asleep, "lumiel@2300", h2300 + 15 * MIN);
        rings(asleep, "lumiel@2300", h2300 + 15 * MIN, steps);
        again(asleep, "lumiel@2300", h0700);
        hand(asleep, steps, repeating(doses("lumiel@2300", h2300 + 30 * MIN), "lumiel@2300"), h2300 + 16 * MIN);
        hand(asleep, new Process(), repeating(doses("lumiel@2300", h2300 + 45 * MIN), "lumiel@2300"), h2300 + 31 * MIN);
        expect("asleep: kept at waking, whatever repeat is listed", asleep.android, "{lumiel@2300=" + h0700 + "}");
        // A repeat due and not delivered yet (exact alarms not allowed: Android brings it late): Rust lists it
        // at its own time, already past, at every hand until it rings: kept as it is, never given again nor moved on.
        Phone late = new Phone();
        hand(late, steps, doses("corvan@0800", h0800), h0755);
        rings(late, "corvan@0800", h0800, steps);
        shown(late, "corvan@0800", h0815);
        int given = late.armed;
        hand(late, steps, repeating(doses("corvan@0800", h0815), "corvan@0800"), h0815 + MIN);
        hand(late, steps, repeating(doses("corvan@0800", h0815), "corvan@0800"), h0815 + 14 * MIN);
        expect("a repeat late, listed at its own time: its alarm kept, not given again", late.android + " " + late.armed, "{corvan@0800=" + h0815 + "} " + given);
        // Later than the gap: Rust lists the slots after it, and the alarm Android still holds keeps its time, for an hour.
        hand(late, steps, repeating(doses("corvan@0800", h0830), "corvan@0800"), h0830 + MIN);
        hand(late, steps, repeating(doses("corvan@0800", h0800 + 60 * MIN), "corvan@0800"), h0800 + 61 * MIN);
        expect("a repeat later than its gap: not moved on at each slot", late.android + " " + late.armed, "{corvan@0800=" + h0815 + "} " + given);
        hand(late, steps, repeating(doses("corvan@0800", h0800 + 75 * MIN), "corvan@0800"), h0800 + 76 * MIN);
        expect("an hour past and not rung: armed at the slot listed", late.android + " " + late.armed, "{corvan@0800=" + (h0800 + 75 * MIN) + "} " + (given + 1));
        // Once rung, its decision over, the next one listed is armed as before.
        rings(late, "corvan@0800", h0800 + 76 * MIN, steps);
        shown(late, "corvan@0800", 0);
        hand(late, steps, repeating(doses("corvan@0800", h0800 + 90 * MIN), "corvan@0800"), h0800 + 77 * MIN);
        expect("rung late, shown: the next repeat", late.android, "{corvan@0800=" + (h0800 + 90 * MIN) + "}");
        // None armed for it here (reminded first by another device): armed for that past time, which rings at once.
        Phone unarmed = new Phone();
        hand(unarmed, steps, repeating(doses("corvan@0800", h0815), "corvan@0800"), h0815 + 14 * MIN);
        expect("a repeat due, no alarm armed: armed at its own time", unarmed.android, "{corvan@0800=" + h0815 + "}");
    }

    /** A dose no longer listed is cancelled as before: answered, its next dose due, half a day past, its repeats switched off. */
    static void aDoseNoLongerListedIsCancelledAsBefore() throws Exception
    {
        long h0755 = 7 * 60 * MIN + 55 * MIN, h0800 = 8 * 60 * MIN, h0815 = h0800 + 15 * MIN;
        Phone phone = new Phone();
        Process steps = new Process(), window = new Process();
        hand(phone, steps, doses("corvan@0800", h0800, "lumiel@2000", h0800 + 12 * 60 * MIN), h0755);
        rings(phone, "corvan@0800", h0800, steps);
        shown(phone, "corvan@0800", h0815);
        hand(phone, steps, repeating(doses("corvan@0800", h0815, "lumiel@2000", h0800 + 12 * 60 * MIN), "corvan@0800"), h0800 + MIN);
        expect("reminded, listed: both held", phone.android.size(), 2);
        hand(phone, window, doses("lumiel@2000", h0800 + 12 * 60 * MIN), h0800 + 5 * MIN);
        expect("answered (no longer listed): its repeat cancelled, by either process", phone.android, "{lumiel@2000=" + (h0800 + 12 * 60 * MIN) + "}");
        expect("out of the record", new JSONArray(phone.record).length(), 1);
        // Reminded, never listed again (a Rust that repeats nothing, repeats switched off): its
        // quarter-hour look cancelled by the next hand, as before (the A4 check, #7).
        Phone before = new Phone();
        hand(before, steps, doses("corvan@0800", h0800), h0755);
        rings(before, "corvan@0800", h0800, steps);
        shown(before, "corvan@0800", h0815);
        hand(before, steps, doses(), h0800 + MIN);
        expect("reminded, not listed: nothing held, as before", before.android + " " + before.record, "{} []");
    }

    /**
     * A repeat past half an hour and never armed is armed: its time in the
     * list is its next repeat, to come, whatever its dose's own.
     */
    static void aRepeatPastHalfAnHourAndNeverArmedIsArmed() throws Exception
    {
        long h0800 = 8 * 60 * MIN, h0940 = 9 * 60 * MIN + 40 * MIN, h0945 = h0940 + 5 * MIN;
        // Reminded on the computer at 08:00; the phone, switched on at 09:40, never held it.
        Phone phone = new Phone();
        hand(phone, new Process(), repeating(doses("corvan@0800", h0945), "corvan@0800"), h0940);
        expect("a repeat to come of a dose long past, never armed: armed", phone.android, "{corvan@0800=" + h0945 + "}");
        expect("kept for a restart", new JSONArray(phone.record).getJSONObject(0).optLong("at"), h0945);
        // Not reminded, past the half hour, never armed: left alone still, tagged or not by an older rule.
        Phone late = new Phone();
        hand(late, new Process(), doses("corvan@0800", h0800), h0940);
        expect("its own time long past, no repeat: none, as before", late.android, "{}");
        // A repeat whose time went by within the half hour (handed a moment late): it rings at once, Rust decides.
        Phone just = new Phone();
        hand(just, new Process(), repeating(doses("corvan@0800", h0940), "corvan@0800"), h0940 + MIN);
        expect("a repeat a minute past: armed, it rings now", just.android, "{corvan@0800=" + h0940 + "}");
    }

    /** A repeat alone sounds again, over the reminder it replaces; read from the sources, as Android's notifications cannot be made here. */
    static void aRepeatSoundsAgainAndReplacesTheReminderShown() throws Exception
    {
        expect("the first reminder: one sound", DoseAlarms.soundsAgain(false, false), false);
        expect("a repeat: its sound again", DoseAlarms.soundsAgain(true, false), true);
        expect("a repeat over the reminder to check in Sioul its broadcast just put up: no second sound", DoseAlarms.soundsAgain(true, true), false);
        expect("no repeat said (a Rust that repeats nothing): as before", DoseAlarms.soundsAgain(new JSONObject("{\"show\":true}").optBoolean("repeat"), false), false);
        java.nio.file.Path sources = java.nio.file.Paths.get(System.getProperty("sioul.root"), "android", "package", "src", "com", "aurelienpierre", "sioul");
        String alarms = read(sources.resolve("DoseAlarms.java"));
        String receiver = read(sources.resolve("DoseReceiver.java"));
        String decided = body(receiver, "private static DoseAlarms.Sound decided(Context context, Intent intent, String key, String answer, boolean fellBack, long most)");
        expect("source: Rust's \"repeat\" decides the sound", decided.contains("DoseAlarms.soundsAgain(said.optBoolean(\"repeat\"), fellBack), said.optLong(\"ends\"), most);"), true);
        String remind = body(alarms, "static Sound remind(Context context, String key, String title, String body, String name, String taken, boolean again, long ends, long most)");
        expect("source: a repeat's reminder alerts again, the first once", remind.contains("reminder(context, key, title, body).setOnlyAlertOnce(!again)"), true);
        String reminder = body(alarms, "private static Notification.Builder reminder(Context context, String key, String title, String text)");
        expect("source: every other reminder of a dose alerts once", reminder.contains(".setOnlyAlertOnce(true);") && alarms.split("setOnlyAlertOnce\\((true|!again)\\)", -1).length - 1 == 2, true);
        String show = body(alarms, "private static void show(Context context, String key, Notification.Builder reminder)");
        expect("source: one reminder per dose, replaced, never a second beside it", show.contains(".notify(key, REMINDER, reminder.build());") && alarms.split("\\.notify\\(", -1).length - 1 == 1, true);
        expect("source: a repeat keeps the doses' channel, never one of its own", alarms.split("new Notification\\.Builder\\(", -1).length - 1 == 1 && reminder.contains("new Notification.Builder(context, PauseMode.dosesChannelNow(context))"), true);
    }

    /**
     * A dose's notice stays at a tap, its own or its folded group's, until its
     * dose is answered; Android takes it away when its dose no longer waits.
     */
    static void aNoticeStaysAtATapAndGoesWithItsDose() throws Exception
    {
        long due = 1_800_000_000_000L, hour = 60 * MIN;
        expect("no end said: twelve hours from when it shows, however long sleep held it", DoseAlarms.lasts(0, due + 11 * hour + 45 * MIN), 12 * hour);
        expect("said again five hours on: what is left of the twelve", DoseAlarms.lasts(due + 12 * hour, due + 5 * hour), 7 * hour);
        expect("its meal moved three hours later: the end Rust says", DoseAlarms.lasts(due + 15 * hour, due + 5 * hour), 10 * hour);
        expect("shown at the very end: half an hour, never for good (0)", DoseAlarms.lasts(due + 12 * hour, due + 13 * hour), hour / 2);
        expect("a time no phone counts: bounded", DoseAlarms.lasts(9_000_000_000_000_000L, due), 48 * hour);
        java.nio.file.Path sources = java.nio.file.Paths.get(System.getProperty("sioul.root"), "android", "package", "src", "com", "aurelienpierre", "sioul");
        String alarms = read(sources.resolve("DoseAlarms.java"));
        String receiver = read(sources.resolve("DoseReceiver.java"));
        expect("source: a tap leaves it", body(alarms, "private static Notification.Builder reminder(Context context, String key, String title, String text)").contains(".setAutoCancel(false)"), true);
        String confirm = body(alarms, "static void confirm(Context context, String key, String title, String line)");
        expect("source: the line of a dose taken alone goes at a tap", confirm.contains(".setAutoCancel(true)") && alarms.split("setAutoCancel\\(true\\)", -1).length - 1 == 1, true);
        expect("source: that line makes no sound nor vibration, posted anew too", confirm.contains("show(context, key, silent(reminder(") && body(alarms, "private static Notification.Builder silent(Notification.Builder reminder)").contains(".setGroup(SAID).setGroupAlertBehavior(Notification.GROUP_ALERT_SUMMARY)"), true);
        expect("source: a reminder, said again too, keeps its own alert", alarms.split("setGroup\\(SAID\\)", -1).length - 1 == 1 && alarms.split("[ (]silent\\(", -1).length - 1 == 3 && !alarms.contains("setGroupSummary(") && alarms.contains(".setOnlyAlertOnce(!again)"), true);
        for (String shown : new String[] {
                 "static Sound remind(Context context, String key, String title, String body, String name, String taken, boolean again, long ends, long most)",
                 "static void askWhen(Context context, String key, String title, String line, long ends)",
                 "static Sound fallback(Context context, String key, long most)" })
            expect("source: it ends with its dose: " + shown, body(alarms, shown).contains(".setTimeoutAfter(lasts("), true);
        expect("source: the end Rust says kept for the question « when »", receiver.contains("intent.getLongExtra(DoseAlarms.ENDS, 0)") && alarms.contains(".putExtra(ENDS, ends)"), true);
        expect("source: the reminder to check in Sioul goes with a dose no longer listed", body(alarms, "static synchronized void set(Context context, String json)").contains("for (String key : plan.gone)\n                if (fallbackShowing(context, key))\n                    dismiss(context, key);"), true);
    }

    /**
     * The reminder to check in Sioul goes with a dose gone from the list, but
     * not while its dose is still decided (noted reminded, so no longer
     * listed, a moment before its reminder shows), nor when its dose is only
     * half a day past, nor when it is gone with the phone's earlier zone. A
     * decision that ended without an answer decides no more, its process there
     * still.
     */
    static void theReminderToCheckStaysWhileItsDoseIsDecided() throws Exception
    {
        long due = 1_800_000_000_000L;
        String key = "corvan@1800000000";
        Process decider = new Process();
        String held = doses(key, due).toString();
        JSONArray rung = DoseAlarms.Plan.rangIn(new JSONArray(held), key, due, decider.pid, 1);
        DoseAlarms.Deciders deciders = (pid, boot) -> boot == 1 && RUNNING.contains(pid);
        DoseAlarms.Plan plan = DoseAlarms.Plan.of(rung, doses(), due + MIN, true, deciders);
        expect("decided still: its alarm cancelled, its reminder to check kept", plan.cancel + " " + plan.gone, "[" + key + "] []");
        decider.dies();
        expect("its decider gone, no longer listed: it goes", DoseAlarms.Plan.of(rung, doses(), due + MIN, true, deciders).gone, "[" + key + "]");
        expect("never rung, no longer listed: it goes", DoseAlarms.Plan.of(new JSONArray(held), doses(), due + MIN, true, deciders).gone, "[" + key + "]");
        expect("half a day past, shown at waking: it stays", DoseAlarms.Plan.of(new JSONArray(held), doses(), due + 12 * 60 * MIN + MIN, true, deciders).gone, "[]");
        expect("still listed: it stays", DoseAlarms.Plan.of(rung, doses(key, due), due + MIN, true, deciders).gone, "[]");

        // The phone's zone changed: Rust lists its dose as gone with it, at no time.
        JSONArray zoned = new JSONArray().put(new JSONObject().put("key", key).put("zoned", true));
        DoseAlarms.Plan moved = DoseAlarms.Plan.of(rung, zoned, due + MIN, true, deciders);
        expect("gone with the zone: its alarm cancelled, not armed, its reminder to check kept", moved.cancel + " " + moved.arm + " " + moved.record + " " + moved.gone, "[" + key + "] [] [] []");

        // An answer that does not read: the decision ended, its process there still.
        Process there = new Process();
        JSONArray ended = DoseAlarms.Plan.decidedIn(DoseAlarms.Plan.rangIn(new JSONArray(held), key, due, there.pid, 1), key);
        DoseAlarms.Plan listed = DoseAlarms.Plan.of(ended, doses(key, due), due + MIN, false, deciders);
        expect("decided without an answer, still listed: not armed again, its reminder to check kept", listed.arm + " " + listed.gone, "[] []");
        expect("then no longer listed: it goes", DoseAlarms.Plan.of(listed.record, doses(), due + 2 * MIN, true, deciders).gone, "[" + key + "]");
        JSONArray again = DoseAlarms.Plan.rangIn(ended, key, due + 5 * MIN, there.pid, 1);
        expect("rung again: decided anew", DoseAlarms.Plan.of(again, doses(), due + 6 * MIN, true, deciders).gone, "[]");
        String receiver = read(java.nio.file.Paths.get(System.getProperty("sioul.root"), "android", "package", "src", "com", "aurelienpierre", "sioul", "DoseReceiver.java"));
        expect("source: an answer that does not read ends the decision", body(receiver, "private static DoseAlarms.Sound decided(Context context, Intent intent, String key, String answer, boolean fellBack, long most)").contains("DoseAlarms.ended(context, key);\n            return sound;"), true);
    }

    /**
     * Two doses due together, or a second apart, or many: the first sounds at
     * once, each other a second and a half after the one before, never nearer,
     * within the time its broadcast has left.
     */
    static void theNoticesThatSoundComeOneAfterTheOther() throws Exception
    {
        DoseAlarms.Spacing spacing = new DoseAlarms.Spacing();
        long now = 5_000_000;
        expect("the first: at once", spacing.turn(now, 45_000), 0L);
        expect("another with it: a second and a half on", spacing.turn(now, 45_000), 1_500L);
        expect("a third with them: after it", spacing.turn(now + 100, 45_000), 2_900L);
        expect("long after: at once", spacing.turn(now + 60_000, 45_000), 0L);
        expect("a second after: what is left, never too short for its notice to be there", spacing.turn(now + 61_400, 45_000), 300L);
        expect("just as its turn comes: at once", spacing.turn(now + 63_200, 45_000), 0L);

        // Every pair of arrivals within three seconds, and ten at once: none sounds within a second of another.
        for (long apart = 0; apart <= 3_000; apart += 50) {
            DoseAlarms.Spacing pair = new DoseAlarms.Spacing();
            long first = now + pair.turn(now, 45_000), second = now + apart + pair.turn(now + apart, 45_000);
            if (first != now || second - first < 1_500 || second > now + Math.max(apart + 300, 1_500))
                expect("two doses " + apart + " ms apart", first - now + " " + (second - now), "the first at once, the second in its turn");
        }
        DoseAlarms.Spacing many = new DoseAlarms.Spacing();
        long last = now - 1_500;
        for (int dose = 0; dose < 10; dose++) {
            long sounds = now + many.turn(now, 45_000);
            expect("dose " + dose + " of ten", sounds - last, 1_500L);
            last = sounds;
        }
        // No time left: it sounds, sooner or at once, never past its deadline.
        expect("five seconds left: within them", many.turn(now, 5_000), 5_000L);
        expect("no time left: at once", many.turn(now, 0), 0L);
        expect("past its deadline: at once", many.turn(now, -200), 0L);

        java.nio.file.Path sources = java.nio.file.Paths.get(System.getProperty("sioul.root"), "android", "package", "src", "com", "aurelienpierre", "sioul");
        String alarms = read(sources.resolve("DoseAlarms.java"));
        String receiver = read(sources.resolve("DoseReceiver.java"));
        String sounding = body(alarms, "private static Sound sounding(Context context, String key, Notification.Builder reminder, boolean sounds, long most)");
        expect("source: one that waits is shown first, without a sound", sounding.contains("show(context, key, silent(reminder));\n            WAITING.put(key, reminder);"), true);
        expect("source: one that makes no sound takes no turn", sounding.contains("sounds ? SPACING.turn("), true);
        String make = body(alarms, "        void make()");
        expect("source: its sound only over its own notice, still there", make.contains("WAITING.get(key) == reminder && showing(context, key)"), true);
        for (String gone : new String[] { "private static void show(Context context, String key, Notification.Builder reminder)", "static void dismiss(Context context, String key)" })
            expect("source: replaced or taken away, it sounds no more: " + gone, body(alarms, gone).contains("synchronized (WAITING) {\n            WAITING.remove(key);"), true);
        expect("source: pressed, it sounds no more", receiver.contains("if (!alarm)\n            DoseAlarms.settled(key);"), true);
        // The dose noted and asked again before its sound is waited for: a process that ends meanwhile loses the sound alone.
        String decided = body(receiver, "private static DoseAlarms.Sound decided(Context context, Intent intent, String key, String answer, boolean fellBack, long most)");
        expect("source: nothing waits before the dose is noted and asked again", !decided.contains("make()") && !decided.contains("sleep(") && receiver.indexOf("sound = decided(") < receiver.lastIndexOf("sound.make()"), true);
        // The deadline is Android's main thread's: its sound waits on another.
        String deadline = receiver.substring(receiver.indexOf("synchronized void letGo("), receiver.indexOf("synchronized void answer("));
        expect("source: the main thread never waits for a sound", deadline.contains("new Thread(() -> {\n                        sound.make();\n                        finish();"), true);
    }

    /**
     * Android refuses the doses' notices: each dose is asked about again a
     * quarter of an hour on, no hand brings that nearer, and rings at once when
     * they are allowed, at a hand or at Android's word, once.
     */
    static void aDoseRefusedRingsOnceTheNoticesAreAllowed() throws Exception
    {
        long h8 = 1_800_000_000_000L;
        String key = "corvan@1800000000";
        Phone phone = new Phone();
        Process window = new Process();
        hand(phone, window, doses(key, h8), h8 - MIN);
        rings(phone, key, h8, window);
        again(phone, key, h8 + 15 * MIN);
        phone.record = DoseAlarms.Plan.refusedIn(new JSONArray(phone.record), key).toString();
        int armed = phone.armed;
        for (int minute = 1; minute < 15; minute++)
            hand(phone, window, doses(key, h8), h8 + minute * MIN);
        expect("refused: no hand arms it again, none each minute", phone.armed, armed);
        expect("refused: looked at a quarter of an hour on", phone.android, "{" + key + "=" + (h8 + 15 * MIN) + "}");
        // Another process's first hand gives Android its later time again, never now.
        hand(phone, new Process(), doses(key, h8), h8 + 14 * MIN);
        expect("a first hand: the same time", phone.android, "{" + key + "=" + (h8 + 15 * MIN) + "}");
        expect("refused still", names(phone.record, 0).contains("refused"), true);

        // Allowed: the next hand rings it now, the ones after it no more.
        long allowed = h8 + 14 * MIN + 30_000;
        freed(phone, window, doses(key, h8), allowed);
        expect("allowed: it rings now", phone.android, "{" + key + "=" + allowed + "}");
        armed = phone.armed;
        freed(phone, window, doses(key, h8), allowed + 1_000);
        expect("once", phone.armed, armed);
        rings(phone, key, allowed, window);
        freed(phone, window, doses(key, h8), allowed + 2_000);
        expect("decided meanwhile: not again", phone.armed, armed);

        // Two doses of one medicine, and another medicine's: the latest of each now, the earlier one a minute on.
        String next = "corvan@1800021600", other = "lumiel@1800000000";
        JSONArray kept = doses(key, h8, next, h8, other, h8);
        for (String one : new String[] { key, next, other })
            DoseAlarms.Plan.refusedIn(kept, one);
        expect("each freed", new java.util.TreeSet<>(DoseAlarms.Plan.allowedIn(kept, allowed)).toString(), "[" + key + ", " + next + ", " + other + "]");
        expect("the later dose of a medicine first", kept.getJSONObject(0).getLong("at") + " " + kept.getJSONObject(1).getLong("at") + " " + kept.getJSONObject(2).getLong("at"), allowed + MIN + " " + allowed + " " + allowed);
        expect("none left", DoseAlarms.Plan.allowedIn(kept, allowed).size(), 0);
        // One asked again for another reason (sleep, news) is left at its time.
        JSONArray asleep = DoseAlarms.Plan.againIn(kept, key, allowed + 60 * MIN, "Corvan");
        expect("held by sleep: left", DoseAlarms.Plan.allowedIn(asleep, allowed).size(), 0);
        // Marked while it was refused: its alarm goes with it.
        Phone marked = new Phone();
        hand(marked, window, doses(key, h8), h8 - MIN);
        again(marked, key, h8 + 15 * MIN);
        marked.record = DoseAlarms.Plan.refusedIn(new JSONArray(marked.record), key).toString();
        freed(marked, window, doses(), h8 + 5 * MIN);
        expect("answered meanwhile: nothing rings", marked.android, "{}");

        java.nio.file.Path root = java.nio.file.Paths.get(System.getProperty("sioul.root"), "android");
        String java = read(root.resolve("package/src/com/aurelienpierre/sioul/DoseAlarms.java"));
        expect("source: allowed since Rust looked, asked at once", java.contains("if (refused && notificationsAllowed(context)) {\n            at = System.currentTimeMillis();\n            refused = false;"), true);
        expect("source: the channel a dose goes to now", body(java, "static boolean notificationsAllowed(Context context)").contains("getNotificationChannel(PauseMode.dosesChannelNow(context))"), true);
        String manifest = read(root.resolve("package/AndroidManifest.xml"));
        String boot = manifest.substring(manifest.indexOf("sioul.DoseBootReceiver\""));
        boot = boot.substring(0, boot.indexOf("</receiver>"));
        for (String heard : new String[] { "android.app.action.APP_BLOCK_STATE_CHANGED", "android.app.action.NOTIFICATION_CHANNEL_BLOCK_STATE_CHANGED" })
            expect("manifest: heard with Sioul closed: " + heard, boot.contains("\"" + heard + "\""), true);
        expect("source: Android's question answered yes, they ring", read(root.resolve("main.cpp")).contains("if (result == QtAndroidPrivate::Authorized)\n            dosesAllowed();"), true);
    }

    /** A hand while Android shows the doses' notices (DoseAlarms.set): those it refused ring with it. */
    static void freed(Phone phone, Process process, JSONArray doses, long now) throws Exception
    {
        JSONArray kept = new JSONArray(phone.record);
        java.util.Set<String> freed = DoseAlarms.Plan.allowedIn(kept, now);
        DoseAlarms.Plan plan = DoseAlarms.Plan.of(kept, doses, now, process.armedHere, (pid, boot) -> boot == 1 && RUNNING.contains(pid));
        plan.armAlso(freed);
        for (String key : plan.cancel)
            phone.android.remove(key);
        for (JSONObject dose : plan.arm) {
            phone.android.put(dose.optString("key"), dose.optLong("at"));
            phone.armed++;
        }
        phone.record = plan.record.toString();
        process.armedHere = true;
    }

    public static void main(String[] args) throws Exception
    {
        theNoticesThatSoundComeOneAfterTheOther();
        aDoseRefusedRingsOnceTheNoticesAreAllowed();
        aNoticeStaysAtATapAndGoesWithItsDose();
        theReminderToCheckStaysWhileItsDoseIsDecided();
        long h19 = 19 * 60 * MIN, h20 = 20 * 60 * MIN;
        JSONArray x = doses("lumiel@20", h20, "corvan@22", h20 + 120 * MIN);
        JSONArray y = doses("corvan@22", h20 + 120 * MIN);
        // Case A of the check: :steps hands X; the window hands Y (a mistaken Taken); the take
        // back comes, and :steps lists X again: Android holds X again, whatever it handed before.
        for (boolean stepsFirst : new boolean[] { true, false }) {
            Phone phone = new Phone();
            Process window = new Process(), steps = new Process();
            Process first = stepsFirst ? steps : window, second = stepsFirst ? window : steps;
            hand(phone, first, x, h19);
            hand(phone, second, y, h19 + MIN);
            expect("taken by mistake: its alarm cancelled, " + (stepsFirst ? "steps first" : "window first"), phone.android.keySet(), "[corvan@22]");
            hand(phone, first, x, h19 + 12 * MIN);
            expect("taken back: armed again by the process that handed it first", phone.android, "{corvan@22=" + (h20 + 120 * MIN) + ", lumiel@20=" + h20 + "}");
            hand(phone, second, x, h19 + 13 * MIN);
            expect("the other hand changes nothing", phone.android.size(), 2);
        }
        // M6: a dose held by sleep, asked again at waking, kept by a hand made from its own time.
        Phone phone = new Phone();
        Process steps = new Process();
        long h2330 = 23 * 60 * MIN + 30 * MIN, h0700 = 31 * 60 * MIN, h0040 = 24 * 60 * MIN + 40 * MIN;
        hand(phone, steps, doses("corvan@2330", h2330), 23 * 60 * MIN);
        again(phone, "corvan@2330", h0700);
        hand(phone, steps, doses("corvan@2330", h2330), h0040);
        expect("asked again at waking: kept", phone.android, "{corvan@2330=" + h0700 + "}");
        hand(phone, steps, doses(), h0040 + MIN);
        expect("marked meanwhile (no longer listed): cancelled", phone.android, "{}");
        // A dose past by more than half an hour, never armed: left alone (no alarm ringing at once, again and again).
        Phone late = new Phone();
        hand(late, new Process(), doses("lumiel@20", h20), h20 + 45 * MIN);
        expect("past, never armed: none", late.android, "{}");
        hand(late, new Process(), doses("lumiel@20", h20), h20 + 10 * MIN);
        expect("ten minutes past: armed, it rings now", late.android, "{lumiel@20=" + h20 + "}");
        // A process's first hand arms again what is to come (a stop by force forgets Android's alarms).
        Phone stopped = new Phone();
        hand(stopped, new Process(), x, h19);
        stopped.android.clear();
        hand(stopped, new Process(), x, h19 + MIN);
        expect("its first hand: armed again", stopped.android.size(), 2);
        // A force stop at 07:55, a dose at 08:00, Sioul opened at 08:10: armed again, it rings at once;
        // opened past the half hour, left to the question on doses due while Sioul was closed.
        long h0755 = 7 * 60 * MIN + 55 * MIN, h0800 = 8 * 60 * MIN;
        Phone forced = new Phone();
        hand(forced, new Process(), doses("corvan@0800", h0800), h0755);
        forced.android.clear();
        hand(forced, new Process(), doses("corvan@0800", h0800), h0800 + 10 * MIN);
        expect("forced to stop, opened within the half hour: armed, it rings at once", forced.android, "{corvan@0800=" + h0800 + "}");
        Phone longer = new Phone();
        hand(longer, new Process(), doses("corvan@0800", h0800), h0755);
        longer.android.clear();
        hand(longer, new Process(), doses("corvan@0800", h0800), h0800 + 45 * MIN);
        expect("opened past the half hour: none rings at once", longer.android, "{}");
        // Corvan and Lumiel both at 08:00, Sioul closed: both alarms ring in a new process; Corvan's
        // decision shows first and hands (the process's first hand) while Lumiel's is still decided:
        // Lumiel is not armed again (it would be decided twice, its reminder replaced by the fallback).
        Phone both = new Phone();
        hand(both, new Process(), doses("corvan@0800", h0800, "lumiel@0800", h0800), h0755);
        Process fresh = new Process();
        rings(both, "corvan@0800", h0800, fresh);
        rings(both, "lumiel@0800", h0800, fresh);
        hand(both, fresh, doses("lumiel@0800", h0800), h0800 + 5_000);
        expect("rung, decided still: not armed again by a first hand", both.android, "{}");
        expect("rung, kept in the record until reminded", new JSONArray(both.record).length(), 1);
        // Lumiel's decision runs longer than a minute (a slow pull, the exchange's lock): its
        // process is there, and no hand arms it again (the A6 check, L2: it was decided twice).
        hand(both, new Process(), doses("lumiel@0800", h0800), h0800 + 2 * MIN);
        expect("a decision longer than a minute: not decided twice", both.android, "{}");
        // Then its process dies (a crash, a kill): the next hand, a first one or not, arms it
        // again, its mark dropped, and it rings (the A5 check, L1).
        fresh.dies();
        hand(both, new Process(), doses("lumiel@0800", h0800), h0800 + 3 * MIN);
        expect("rung, its decider gone: armed again", both.android.get("lumiel@0800"), h0800);
        expect("its mark dropped", new JSONArray(both.record).getJSONObject(0).has(DoseAlarms.RANG), false);
        // The force stop's dose, never rung, still rings at once at the next opening (above).
        // A correction typed at 14:50 moves Corvan's 14:00 to 14:10, its reminder taken away as gone:
        // corvan@14:10, past the half hour, armed once at once; the next hand arms it no more.
        long h1410 = 14 * 60 * MIN + 10 * MIN, h1452 = 14 * 60 * MIN + 52 * MIN;
        Phone moved = new Phone();
        Process stepsHand = new Process();
        hand(moved, stepsHand, tagged(doses("corvan@1410", h1410, "corvan@2010", h1410 + 6 * 60 * MIN), "corvan@1410", "corvan@1400"), h1452);
        expect("the dose replacing a gone one, past the half hour: armed at once", moved.android.get("corvan@1410"), h1452);
        moved.android.remove("corvan@1410");
        hand(moved, stepsHand, tagged(doses("corvan@1410", h1410, "corvan@2010", h1410 + 6 * 60 * MIN), "corvan@1410", "corvan@1400"), h1452 + MIN);
        expect("armed once: not again at the next hand", moved.android.containsKey("corvan@1410"), false);
        hand(moved, new Process(), doses("corvan@2010", h1410 + 6 * 60 * MIN), h1452 + 2 * MIN);
        expect("reminded since (no longer listed): out of the record", new JSONArray(moved.record).length(), 1);
        aRemindedDoseStillListedKeepsItsAlarmAtItsNextRepeat();
        aDoseNoLongerListedIsCancelledAsBefore();
        aRepeatPastHalfAnHourAndNeverArmedIsArmed();
        aRepeatSoundsAgainAndReplacesTheReminderShown();
        System.out.println(failed == 0 ? "DoseAlarmsCheck: " + checked + " checks passed." : "DoseAlarmsCheck: " + failed + " of " + checked + " failed.");
        System.exit(failed == 0 ? 0 : 1);
    }
}
