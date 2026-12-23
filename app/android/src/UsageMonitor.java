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
    // Heads-up: a reminder you can miss is no reminder.
    static final String ALERTS = "app-limit-alerts";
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
        CareJob.schedule(context);
        CatWidget.update(context);
    }

    @Override public void onCreate() {
        super.onCreate();
        NotificationManager notifications = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
        notifications.createNotificationChannel(new NotificationChannel(CHANNEL, "App limits", NotificationManager.IMPORTANCE_DEFAULT));
        notifications.createNotificationChannel(new NotificationChannel(ALERTS, "App limit reminders", NotificationManager.IMPORTANCE_HIGH));
        Notification ongoing = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(android.R.drawable.ic_lock_idle_alarm).setContentTitle("App limits and goals active")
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

    static long todayStart() {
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
            if (savedDay != day) finishDay(prefs, savedDay, limits);
            long cursor = savedDay == day ? prefs.getLong("cursor", day - 1) : day - 1;
            String active = prefs.getString("active", "");
            long sessionStart = prefs.getLong("sessionStart", 0);
            long accountedUntil = savedDay == day ? prefs.getLong("accountedUntil", day) : day;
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
                        active = next;
                        sessionStart = event.getTimeStamp();
                        accountedUntil = event.getTimeStamp();
                    }
                } else if (type == UsageEvents.Event.SCREEN_NON_INTERACTIVE) {
                    account(daily, active, accountedUntil, event.getTimeStamp(), day);
                    active = "";
                    accountedUntil = event.getTimeStamp();
                    sessionStart = 0;
                }
            }
            account(daily, active, accountedUntil, now, day);
            accountedUntil = now;
            String reason = overReason(prefs, limits, daily, active, sessionStart, now);
            remind(active, reason, now);
            if (reason == null) warn(prefs, limits, daily, active, sessionStart, now);
            if (reason != null && overAt > 0)
                prefs.edit().putLong("overMs", prefs.getLong("overMs", 0) + Math.min(now - overAt, 60_000)).apply();
            reportToCat(reason != null, now);
            // A good app in use wears down the cats' grudge; nothing to bank if the cat is away.
            JSONObject good = limits.optJSONObject(active);
            if (good != null && good.has("goal")) new Thread(() -> postToCat(this, "good=1"), "cat-good-report").start();
            checkGoals(prefs, limits, daily);
            android.util.Log.d("CyberCatUsage", "active=" + active + " sessionMs=" + (now - sessionStart) + " dailyMs=" + daily.optLong(active));
            prefs.edit().putLong("day", day).putLong("cursor", now)
                    .putString("active", active).putLong("sessionStart", sessionStart)
                    .putLong("accountedUntil", accountedUntil)
                    .putString("daily", daily.toString()).apply();
            CatWidget.update(this);
        } catch (Exception error) { android.util.Log.e("CyberCatUsage", "usage check failed", error); }
    }

    // A minute over any limit makes it a bad day: enough time to put the phone down first.
    static final long BAD_DAY_MS = 60_000;

    static boolean hasLimits(JSONObject limits) {
        for (java.util.Iterator<String> keys = limits.keys(); keys.hasNext();) {
            JSONObject limit = limits.optJSONObject(keys.next());
            if (limit != null && !limit.has("goal")) return true;
        }
        return false;
    }

    // The first check of a new day tells the cat how the last one went. No limits, no report.
    private void finishDay(SharedPreferences prefs, long start, JSONObject limits) throws Exception {
        if (start != 0 && hasLimits(limits)) {
            Owed.addDay(this, calendarDay(start), prefs.getLong("overMs", 0) < BAD_DAY_MS);
        }
        if (start != 0) keepDay(prefs, start, limits);
        prefs.edit().putLong("overMs", 0).putLong("day", todayStart()).putString("daily", "{}")
                .putLong("cursor", todayStart() - 1).putLong("accountedUntil", todayStart()).apply();
    }

    // The last six finished days, for the week view: minutes in each tracked app, and whether every
    // limit was kept (absent when there were none). Today's come from "daily".
    private static final int HISTORY_DAYS = 6;
    private static void keepDay(SharedPreferences prefs, long start, JSONObject limits) throws Exception {
        JSONObject daily = new JSONObject(prefs.getString("daily", "{}")), apps = new JSONObject();
        for (java.util.Iterator<String> keys = limits.keys(); keys.hasNext();) {
            String app = keys.next();
            apps.put(app, daily.optLong(app) / 60_000);
        }
        JSONObject day = new JSONObject().put("day", calendarDay(start)).put("apps", apps);
        if (hasLimits(limits)) day.put("good", prefs.getLong("overMs", 0) < BAD_DAY_MS);
        org.json.JSONArray days = history(prefs).put(day);
        while (days.length() > HISTORY_DAYS) days.remove(0);
        prefs.edit().putString("history", days.toString()).apply();
    }

    static org.json.JSONArray history(SharedPreferences prefs) throws Exception {
        return new org.json.JSONArray(prefs.getString("history", "[]"));
    }

    // Days since 1970 on the phone's calendar.
    static long calendarDay(long time) { return (time + java.util.TimeZone.getDefault().getOffset(time)) / 86_400_000; }

    // Five minutes before the open app reaches a limit, once per day or sitting. Limits of five
    // minutes or less get no warning: it would come the moment the app opens.
    private static final long WARN_MS = 5 * 60_000;
    private void warn(SharedPreferences prefs, JSONObject limits, JSONObject daily, String active, long sessionStart, long now) throws Exception {
        JSONObject limit = limits.optJSONObject(active);
        if (limit == null || limit.has("goal")) return;
        long dailyLimit = limit.optLong("daily", 0) * 60_000, sessionLimit = limit.optLong("session", 0) * 60_000;
        long dailyLeft = dailyLimit > WARN_MS ? dailyLimit - daily.optLong(active) : Long.MAX_VALUE;
        long sessionLeft = sessionLimit > WARN_MS && sessionStart > 0 ? sessionLimit - (now - sessionStart) : Long.MAX_VALUE;
        long left = Math.min(dailyLeft, sessionLeft);
        if (left > WARN_MS) return;
        // What each app was last warned about.
        JSONObject warned = new JSONObject(prefs.getString("warned", "{}"));
        String about = dailyLeft <= sessionLeft ? "day " + todayStart() : "sitting " + sessionStart;
        if (about.equals(warned.optString(active))) return;
        prefs.edit().putString("warned", warned.put(active, about).toString()).apply();
        long minutes = (left + 59_999) / 60_000;
        String title = minutes + (minutes == 1 ? " minute of " : " minutes of ") + Limits.label(this, active) + " left";
        String text = CatWidget.catName(this) + " is watching. " + (dailyLeft <= sessionLeft ? "That's all for today." : "Then it's time for a break.");
        show(active.hashCode(), ALERTS, title, text);
    }

    private void show(int id, String channel, String title, String text) {
        PendingIntent tap = PendingIntent.getActivity(this, 0, new Intent(this, CompanionActivity.class),
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        ((NotificationManager) getSystemService(NOTIFICATION_SERVICE)).notify(id, new Notification.Builder(this, channel)
                .setSmallIcon(android.R.drawable.ic_dialog_info).setContentTitle(title)
                .setContentText(text).setContentIntent(tap).setAutoCancel(true).build());
    }

    // While a limited app is over its limit, or open at bedtime: a reminder straight away and then
    // once a minute until it is closed.
    private String remindedApp = "";
    private long remindedAt = 0;
    private void remind(String active, String reason, long now) {
        if (reason == null) {
            remindedApp = "";
            return;
        }
        if (active.equals(remindedApp) && now - remindedAt < 60_000) return;
        remindedApp = active;
        remindedAt = now;
        notifyLimit(active, reason);
    }

    // Why the open app counts as over its limit: "bedtime", "daily", "session", or null.
    private static String overReason(SharedPreferences prefs, JSONObject limits, JSONObject daily, String active,
                                     long sessionStart, long now) {
        JSONObject limit = limits.optJSONObject(active);
        if (limit == null || limit.has("goal")) return null;
        if (bedtime(prefs, now)) return "bedtime";
        long sessionLimit = limit.optLong("session", 0) * 60_000;
        long dailyLimit = limit.optLong("daily", 0) * 60_000;
        if (dailyLimit > 0 && daily.optLong(active) >= dailyLimit) return "daily";
        if (sessionLimit > 0 && sessionStart > 0 && now - sessionStart >= sessionLimit) return "session";
        return null;
    }

    // Bedtime hours, when on: from "bedStart" to "bedEnd" (hours, local), possibly past midnight.
    static boolean bedtime(SharedPreferences prefs, long now) {
        if (!prefs.getBoolean("bedtime", false)) return false;
        Calendar calendar = Calendar.getInstance();
        calendar.setTimeInMillis(now);
        int hour = calendar.get(Calendar.HOUR_OF_DAY);
        int start = prefs.getInt("bedStart", 22), end = prefs.getInt("bedEnd", 7);
        return start <= end ? hour >= start && hour < end : hour >= start || hour < end;
    }

    // Goals already rewarded today, as {"package": true}.
    static JSONObject rewardedToday(SharedPreferences prefs) {
        try {
            return prefs.getLong("rewardedDay", 0) == todayStart() ? new JSONObject(prefs.getString("rewarded", "{}")) : new JSONObject();
        } catch (Exception error) { return new JSONObject(); }
    }

    // A good app used for its daily goal makes the cat happier, once a day. Marked only once the
    // cat has heard it, so an unreachable cat is told on a later check.
    private boolean sendingGoal = false;
    private void checkGoals(SharedPreferences prefs, JSONObject limits, JSONObject daily) throws Exception {
        if (sendingGoal) return;
        JSONObject rewarded = rewardedToday(prefs);
        java.util.Iterator<String> keys = limits.keys();
        while (keys.hasNext()) {
            String app = keys.next();
            long goal = limits.getJSONObject(app).optLong("goal", 0) * 60_000;
            if (goal <= 0 || rewarded.optBoolean(app) || daily.optLong(app) < goal) continue;
            sendingGoal = true;
            new Thread(() -> {
                boolean heard = postToCat(this, "goal=1");
                handler.post(() -> {
                    sendingGoal = false;
                    if (!heard) return;
                    try {
                        JSONObject marked = rewardedToday(prefs).put(app, true);
                        prefs.edit().putLong("rewardedDay", todayStart()).putString("rewarded", marked.toString()).apply();
                    } catch (Exception ignored) { }
                    notifyGoal(app);
                });
            }, "cat-goal-report").start();
            return;
        }
    }

    // Tells the paired cat while an app is over its limit. The board forgets after two minutes,
    // so repeat while over and send one "clear" when it ends.
    // Time over a limit the cat did not hear about live is banked (see Owed) and handed over
    // at the next contact.
    private long overAt = 0;
    private long owedTriedAt = 0;
    private void reportToCat(boolean over, long now) {
        long overMs = over && overAt > 0 ? Math.min(now - overAt, 60_000) : 0;
        overAt = over ? now : 0;
        boolean tryOwed = !over && Owed.waiting(this) && now - owedTriedAt > 120_000;
        if (tryOwed) owedTriedAt = now;
        if (!over && !reportedOver && !tryOwed) return;
        boolean report = over || reportedOver;
        reportedOver = over;
        Context context = this;
        new Thread(() -> {
            if (report && !postToCat(context, "over=" + (over ? "1" : "0"))) Owed.add(context, overMs);
            else Owed.deliver(context);
        }, "cat-limit-report").start();
    }

    // POST /limit to the paired cat. Blocks; true when the cat accepted it.
    static boolean postToCat(Context context, String fields) {
        SharedPreferences board = context.getSharedPreferences(BOARD, MODE_PRIVATE);
        String address = board.getString("address", "");
        String token = board.getString("token", "");
        if (address.isEmpty() || token.isEmpty()) return false;
        java.net.HttpURLConnection connection = null;
        try {
            String host = address.startsWith("http://") ? address : "http://" + address;
            connection = (java.net.HttpURLConnection) new java.net.URL(host + "/limit").openConnection();
            connection.setConnectTimeout(3000);
            connection.setReadTimeout(3000);
            connection.setRequestMethod("POST");
            connection.setDoOutput(true);
            connection.setRequestProperty("Content-Type", "application/x-www-form-urlencoded");
            byte[] body = ("token=" + java.net.URLEncoder.encode(token, "UTF-8") + "&offset=" + Owed.offsetMinutes() + "&" + fields).getBytes("UTF-8");
            try (java.io.OutputStream output = connection.getOutputStream()) { output.write(body); }
            int code = connection.getResponseCode();
            if (code != 204) android.util.Log.w("CyberCatUsage", "cat answered " + code);
            return code == 204;
        } catch (Exception error) {
            android.util.Log.d("CyberCatUsage", "cat unreachable: " + error.getMessage());
            return false;
        } finally {
            if (connection != null) connection.disconnect();
        }
    }

    private void notifyGoal(String app) {
        show((app + "goal").hashCode(), CHANNEL, "Goal met: " + Limits.label(this, app), "Your cat is proud of you.");
    }

    private static void account(JSONObject daily, String active, long from, long to, long day) throws Exception {
        long start = Math.max(from, day);
        if (!active.isEmpty() && to > start) {
            daily.put(active, daily.optLong(active) + to - start);
        }
    }

    private void notifyLimit(String app, String kind) {
        String label = Limits.label(this, app);
        String message = (kind.equals("bedtime") ? "It's bedtime, and " + label + " is a limited app"
                : (kind.equals("session") ? "Session limit reached in " : "Daily limit reached in ") + label)
                + ". Your cat sulks until you stop.";
        show((app + kind).hashCode(), ALERTS, "Time to put " + label + " down", message);
    }
}
