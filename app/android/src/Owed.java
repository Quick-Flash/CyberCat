package dev.cybercat.companion;

import android.content.Context;
import android.content.SharedPreferences;

import org.json.JSONObject;
import java.util.TimeZone;

// What the cat could not hear about yet, kept on the phone and handed over at the next contact,
// over Wi-Fi or Bluetooth: minutes spent over an app limit, and whether each finished day was good.
final class Owed {
    private static final String PREFS = "owed";
    private static final long MAX_MS = 24 * 60 * 60_000L;

    static synchronized void add(Context context, long ms) {
        if (ms <= 0) return;
        SharedPreferences prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        prefs.edit().putLong("ms", Math.min(MAX_MS, prefs.getLong("ms", 0) + ms)).apply();
    }

    static synchronized long minutes(Context context) {
        return context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getLong("ms", 0) / 60_000;
    }

    private static synchronized void remove(Context context, long minutes) {
        SharedPreferences prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        prefs.edit().putLong("ms", Math.max(0, prefs.getLong("ms", 0) - minutes * 60_000)).apply();
    }

    static int offsetMinutes() { return TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 60_000; }

    private static JSONObject days(SharedPreferences prefs) {
        try { return new JSONObject(prefs.getString("days", "{}")); }
        catch (Exception error) { return new JSONObject(); }
    }

    // One finished day, as days since 1970 on the phone's calendar.
    static synchronized void addDay(Context context, long day, boolean kept) throws Exception {
        SharedPreferences prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        JSONObject days = days(prefs).put(String.valueOf(day), kept);
        while (days.length() > 14) days.remove(String.valueOf(firstDay(days)));
        prefs.edit().putString("days", days.toString()).apply();
    }

    private static long firstDay(JSONObject days) {
        long first = 0;
        for (java.util.Iterator<String> keys = days.keys(); keys.hasNext();) {
            long day = Long.parseLong(keys.next());
            if (first == 0 || day < first) first = day;
        }
        return first;
    }

    private static synchronized void removeDay(Context context, long day) {
        SharedPreferences prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        JSONObject days = days(prefs);
        days.remove(String.valueOf(day));
        prefs.edit().putString("days", days.toString()).apply();
    }

    static synchronized boolean waiting(Context context) {
        return minutes(context) > 0 || days(context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)).length() > 0;
    }

    // Blocks; call off the main thread. One caller at a time, so minutes are never counted twice.
    static void deliver(Context context) {
        synchronized (DELIVERY) {
            deliverDays(context);
            deliverMinutes(context);
        }
    }

    private static final Object DELIVERY = new Object();

    // Oldest first: the streak depends on the order, and the cat ignores a day it has already heard.
    private static void deliverDays(Context context) {
        while (true) {
            JSONObject days = days(context.getSharedPreferences(PREFS, Context.MODE_PRIVATE));
            long day = firstDay(days);
            if (day == 0) return;
            int kept = days.optBoolean(String.valueOf(day)) ? 1 : 0;
            if (!UsageMonitor.postToCat(context, "day=" + day + "&ok=" + kept)
                    && !overBluetooth(context, "d" + day + "," + kept + "," + offsetMinutes())) return;
            removeDay(context, day);
        }
    }

    private static void deliverMinutes(Context context) {
        long minutes = minutes(context);
        if (minutes < 1) return;
        if (UsageMonitor.postToCat(context, "owed=" + minutes) || overBluetooth(context, String.valueOf(minutes)))
            remove(context, minutes);
    }

    private static boolean overBluetooth(Context context, String report) {
        SharedPreferences board = context.getSharedPreferences(UsageMonitor.BOARD, Context.MODE_PRIVATE);
        String ble = board.getString("ble", "");
        String token = board.getString("token", "");
        if (ble.isEmpty() || token.isEmpty() || !Ble.allowed(context)) return false;
        try {
            return Ble.writeReport(context, ble, report, token, 12000);
        } catch (Exception error) {
            android.util.Log.d("CyberCatUsage", "report not delivered: " + error.getMessage());
            return false;
        }
    }
}
