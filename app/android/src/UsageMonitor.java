package dev.cybercat.companion;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.AppOpsManager;
import android.app.Service;
import android.app.usage.UsageEvents;
import android.app.usage.UsageStatsManager;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.SharedPreferences;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.os.Process;
import org.json.JSONObject;
import java.util.Calendar;

public class UsageMonitor extends Service {
    static final String CHANNEL = "app-limits";
    static final String PREFS = "app-limits";
    static final String BOARD = "board";
    private boolean reportedOver = false;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable poll = new Runnable() {
        @Override public void run() {
            checkUsage();
            if (interactive()) handler.postDelayed(this, 15_000);
        }
    };
    private final BroadcastReceiver screen = new BroadcastReceiver() {
        @Override public void onReceive(Context context, Intent intent) {
            handler.removeCallbacks(poll);
            checkUsage();
            if (interactive()) handler.post(poll);
        }
    };

    private boolean interactive() {
        return ((PowerManager) getSystemService(POWER_SERVICE)).isInteractive();
    }

    static void apply(Context context) {
        SharedPreferences prefs = context.getSharedPreferences(PREFS, MODE_PRIVATE);
        Intent intent = new Intent(context, UsageMonitor.class);
        if (prefs.getBoolean("enabled", false) && !prefs.getString("limits", "{}").equals("{}")) {
            context.startForegroundService(intent);
        } else {
            context.stopService(intent);
        }
    }

    @Override public void onCreate() {
        super.onCreate();
        NotificationManager notifications = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
        notifications.createNotificationChannel(new NotificationChannel(CHANNEL, "App limits", NotificationManager.IMPORTANCE_DEFAULT));
        Notification ongoing = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(android.R.drawable.ic_lock_idle_alarm).setContentTitle("App limits active")
                .setContentText("Tracking selected apps while screen is on").setOngoing(true).build();
        startForeground(441, ongoing);
        IntentFilter filter = new IntentFilter();
        filter.addAction(Intent.ACTION_SCREEN_ON);
        filter.addAction(Intent.ACTION_SCREEN_OFF);
        registerReceiver(screen, filter);
        if (interactive()) handler.post(poll);
    }

    @Override public int onStartCommand(Intent intent, int flags, int startId) { return START_STICKY; }
    @Override public IBinder onBind(Intent intent) { return null; }
    @Override public void onDestroy() {
        handler.removeCallbacks(poll);
        unregisterReceiver(screen);
        super.onDestroy();
    }

    private static long todayStart() {
        Calendar calendar = Calendar.getInstance();
        calendar.set(Calendar.HOUR_OF_DAY, 0);
        calendar.set(Calendar.MINUTE, 0);
        calendar.set(Calendar.SECOND, 0);
        calendar.set(Calendar.MILLISECOND, 0);
        return calendar.getTimeInMillis();
    }

    private void checkUsage() {
        SharedPreferences prefs = getSharedPreferences(PREFS, MODE_PRIVATE);
        if (!prefs.getBoolean("enabled", false)) return;
        AppOpsManager ops = (AppOpsManager) getSystemService(APP_OPS_SERVICE);
        if (ops.checkOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), getPackageName()) != AppOpsManager.MODE_ALLOWED) return;
        UsageStatsManager usage = (UsageStatsManager) getSystemService(USAGE_STATS_SERVICE);
        long now = System.currentTimeMillis();
        long day = todayStart();
        long savedDay = prefs.getLong("day", 0);
        JSONObject daily;
        try {
            daily = savedDay == day ? new JSONObject(prefs.getString("daily", "{}")) : new JSONObject();
            JSONObject limits = new JSONObject(prefs.getString("limits", "{}"));
            long cursor = savedDay == day ? prefs.getLong("cursor", day - 1) : day - 1;
            String active = prefs.getString("active", "");
            long sessionStart = prefs.getLong("sessionStart", 0);
            long accountedUntil = savedDay == day ? prefs.getLong("accountedUntil", day) : day;
            boolean sessionNotified = prefs.getBoolean("sessionNotified", false);
            JSONObject dailyNotified = savedDay == day ? new JSONObject(prefs.getString("dailyNotified", "{}")) : new JSONObject();
            UsageEvents events = usage.queryEvents(Math.max(day, cursor + 1), now);
            if (events == null) return;
            UsageEvents.Event event = new UsageEvents.Event();
            while (events.hasNextEvent()) {
                events.getNextEvent(event);
                int type = event.getEventType();
                if (type == UsageEvents.Event.ACTIVITY_RESUMED) {
                    String next = event.getPackageName();
                    if (!next.equals(active)) {
                        account(daily, active, accountedUntil, event.getTimeStamp(), day);
                        sessionNotified = checkLimits(limits, daily, dailyNotified, active, sessionStart, event.getTimeStamp(), sessionNotified);
                        active = next;
                        sessionStart = event.getTimeStamp();
                        accountedUntil = event.getTimeStamp();
                        sessionNotified = false;
                    }
                } else if (type == UsageEvents.Event.SCREEN_NON_INTERACTIVE) {
                    account(daily, active, accountedUntil, event.getTimeStamp(), day);
                    sessionNotified = checkLimits(limits, daily, dailyNotified, active, sessionStart, event.getTimeStamp(), sessionNotified);
                    active = "";
                    accountedUntil = event.getTimeStamp();
                    sessionStart = 0;
                    sessionNotified = false;
                }
            }
            account(daily, active, accountedUntil, now, day);
            accountedUntil = now;
            sessionNotified = checkLimits(limits, daily, dailyNotified, active, sessionStart, now, sessionNotified);
            reportToCat(overLimit(limits, daily, active, sessionStart, now));
            android.util.Log.d("CyberCatUsage", "active=" + active + " sessionMs=" + (now - sessionStart) + " dailyMs=" + daily.optLong(active));
            prefs.edit().putLong("day", day).putLong("cursor", now)
                    .putString("active", active).putLong("sessionStart", sessionStart)
                    .putLong("accountedUntil", accountedUntil)
                    .putBoolean("sessionNotified", sessionNotified)
                    .putString("daily", daily.toString())
                    .putString("dailyNotified", dailyNotified.toString()).apply();
        } catch (Exception error) { android.util.Log.e("CyberCatUsage", "usage check failed", error); }
    }

    private boolean checkLimits(JSONObject limits, JSONObject daily, JSONObject dailyNotified, String active,
                                long sessionStart, long now, boolean sessionNotified) throws Exception {
        if (!limits.has(active)) return sessionNotified;
        JSONObject limit = limits.getJSONObject(active);
        long sessionLimit = limit.optLong("session", 0) * 60_000;
        long dailyLimit = limit.optLong("daily", 0) * 60_000;
        if (sessionLimit > 0 && !sessionNotified && now - sessionStart >= sessionLimit) {
            notifyLimit(active, "session");
            sessionNotified = true;
        }
        if (dailyLimit > 0 && !dailyNotified.optBoolean(active) && daily.optLong(active) >= dailyLimit) {
            notifyLimit(active, "daily");
            dailyNotified.put(active, true);
        }
        return sessionNotified;
    }

    private static boolean overLimit(JSONObject limits, JSONObject daily, String active, long sessionStart, long now) {
        JSONObject limit = limits.optJSONObject(active);
        if (limit == null) return false;
        long sessionLimit = limit.optLong("session", 0) * 60_000;
        long dailyLimit = limit.optLong("daily", 0) * 60_000;
        return (sessionLimit > 0 && sessionStart > 0 && now - sessionStart >= sessionLimit)
                || (dailyLimit > 0 && daily.optLong(active) >= dailyLimit);
    }

    // Tells the paired cat while an app is over its limit. The board forgets after two minutes,
    // so repeat while over and send one "clear" when it ends.
    private void reportToCat(boolean over) {
        if (!over && !reportedOver) return;
        SharedPreferences board = getSharedPreferences(BOARD, MODE_PRIVATE);
        String address = board.getString("address", "");
        String token = board.getString("token", "");
        if (address.isEmpty() || token.isEmpty()) return;
        reportedOver = over;
        new Thread(() -> {
            java.net.HttpURLConnection connection = null;
            try {
                String host = address.startsWith("http://") ? address : "http://" + address;
                connection = (java.net.HttpURLConnection) new java.net.URL(host + "/limit").openConnection();
                connection.setConnectTimeout(3000);
                connection.setReadTimeout(3000);
                connection.setRequestMethod("POST");
                connection.setDoOutput(true);
                connection.setRequestProperty("Content-Type", "application/x-www-form-urlencoded");
                byte[] body = ("token=" + java.net.URLEncoder.encode(token, "UTF-8") + "&over=" + (over ? "1" : "0")).getBytes("UTF-8");
                try (java.io.OutputStream output = connection.getOutputStream()) { output.write(body); }
                int code = connection.getResponseCode();
                if (code != 204) android.util.Log.w("CyberCatUsage", "cat limit report answered " + code);
            } catch (Exception error) {
                android.util.Log.d("CyberCatUsage", "cat unreachable: " + error.getMessage());
            } finally {
                if (connection != null) connection.disconnect();
            }
        }, "cat-limit-report").start();
    }

    private static void account(JSONObject daily, String active, long from, long to, long day) throws Exception {
        long start = Math.max(from, day);
        if (!active.isEmpty() && to > start) {
            daily.put(active, daily.optLong(active) + to - start);
        }
    }

    private void notifyLimit(String app, String kind) {
        String label = app;
        try { label = getPackageManager().getApplicationLabel(getPackageManager().getApplicationInfo(app, 0)).toString(); }
        catch (Exception ignored) { }
        Intent open = new Intent(this, CompanionActivity.class);
        PendingIntent tap = PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        String message = kind.equals("session") ? "Session limit reached in " + label : "Daily limit reached in " + label;
        Notification alert = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(android.R.drawable.ic_dialog_info).setContentTitle("App limit reached")
                .setContentText(message).setContentIntent(tap).setAutoCancel(true).build();
        ((NotificationManager) getSystemService(NOTIFICATION_SERVICE)).notify((app + kind).hashCode(), alert);
    }
}
