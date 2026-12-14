package dev.cybercat.companion;

import android.content.Context;
import android.content.SharedPreferences;

// Minutes spent over an app limit while the cat could not hear about it, banked on the phone
// and handed over at the next contact, over Wi-Fi or Bluetooth, so the cat sulks for them later.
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

    // Blocks; call off the main thread. Tries Wi-Fi, then Bluetooth.
    static void deliver(Context context) {
        long minutes = minutes(context);
        if (minutes < 1) return;
        if (UsageMonitor.postToCat(context, "owed=" + minutes)) {
            remove(context, minutes);
            return;
        }
        SharedPreferences board = context.getSharedPreferences(UsageMonitor.BOARD, Context.MODE_PRIVATE);
        String ble = board.getString("ble", "");
        String token = board.getString("token", "");
        if (ble.isEmpty() || token.isEmpty() || !Ble.allowed(context)) return;
        try {
            if (Ble.writeOwed(context, ble, minutes, token, 12000)) remove(context, minutes);
        } catch (Exception error) {
            android.util.Log.d("CyberCatUsage", "owed minutes not delivered: " + error.getMessage());
        }
    }
}
