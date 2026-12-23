package dev.cybercat.companion;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.job.JobInfo;
import android.app.job.JobParameters;
import android.app.job.JobScheduler;
import android.app.job.JobService;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.net.ConnectivityManager;
import android.net.NetworkCapabilities;
import org.json.JSONArray;
import org.json.JSONObject;
import java.net.HttpURLConnection;
import java.net.URL;
import java.io.ByteArrayOutputStream;
import java.util.HashSet;
import java.util.Set;

public class CareJob extends JobService {
    private static final int JOB_ID = 19834;
    private static final String CHANNEL = "cat-care";

    public static void configure(Context context, boolean enabled, String address, String deviceId) {
        SharedPreferences prefs = context.getSharedPreferences("care", MODE_PRIVATE);
        prefs.edit().putBoolean("enabled", enabled).putString("address", address)
                .putString("deviceId", deviceId).apply();
        schedule(context);
    }

    // Checks the cats every 15 minutes while anything needs it: care alerts, the widget, or the
    // coins a good phone day earns.
    static void schedule(Context context) {
        SharedPreferences prefs = context.getSharedPreferences("care", MODE_PRIVATE);
        JobScheduler scheduler = (JobScheduler) context.getSystemService(JOB_SCHEDULER_SERVICE);
        boolean wanted = !prefs.getString("deviceId", "").isEmpty() && (prefs.getBoolean("enabled", false)
                || CatWidget.placed(context)
                || context.getSharedPreferences(UsageMonitor.PREFS, MODE_PRIVATE).getBoolean("enabled", false));
        if (wanted == (scheduler.getPendingJob(JOB_ID) != null)) return;
        if (wanted) {
            scheduler.schedule(new JobInfo.Builder(JOB_ID, new ComponentName(context, CareJob.class))
                    .setPeriodic(15 * 60 * 1000L)
                    .setPersisted(true).build());
        } else {
            scheduler.cancel(JOB_ID);
        }
    }

    // For the widget, right after the app was open. Whatever is wrong was on screen, so no alerts.
    static void refreshSoon(Context context) {
        Context app = context.getApplicationContext();
        if (CatWidget.placed(app)) new Thread(() -> check(app, false), "cat-widget").start();
    }

    @Override public boolean onStartJob(JobParameters params) {
        new Thread(() -> {
            try { Owed.deliver(this); check(this, true); } finally { jobFinished(params, false); }
        }, "cat-care-check").start();
        return true;
    }

    @Override public boolean onStopJob(JobParameters params) { return false; }

    private static byte[] get(String address, String path, int most) throws Exception {
        String host = address.startsWith("http://") ? address : "http://" + address;
        HttpURLConnection connection = (HttpURLConnection) new URL(host + path).openConnection();
        try {
            connection.setConnectTimeout(4000);
            connection.setReadTimeout(4000);
            ByteArrayOutputStream data = new ByteArrayOutputStream();
            byte[] block = new byte[1024];
            try (java.io.InputStream input = connection.getInputStream()) {
                int count;
                while ((count = input.read(block)) != -1) {
                    data.write(block, 0, count);
                    if (data.size() > most) throw new java.io.IOException("Reply too long");
                }
            }
            return data.toByteArray();
        } finally {
            connection.disconnect();
        }
    }

    // Blocks; call off the main thread.
    private static synchronized void check(Context context, boolean tell) {
        SharedPreferences prefs = context.getSharedPreferences("care", MODE_PRIVATE);
        ConnectivityManager manager = (ConnectivityManager) context.getSystemService(CONNECTIVITY_SERVICE);
        NetworkCapabilities network = manager.getNetworkCapabilities(manager.getActiveNetwork());
        boolean onWifi = network != null && network.hasTransport(NetworkCapabilities.TRANSPORT_WIFI);
        String address = prefs.getString("address", "");
        String deviceId = prefs.getString("deviceId", "");
        String ble = context.getSharedPreferences(UsageMonitor.BOARD, MODE_PRIVATE).getString("ble", "");
        if (deviceId.isEmpty()) return;
        try {
            String json;
            if (onWifi && !address.isEmpty()) {
                json = new String(get(address, "/status", 4096), "UTF-8");
            } else if (!ble.isEmpty()) {
                // Off Wi-Fi: one short Bluetooth connection to the known address, no scan.
                json = Ble.read(context, ble, 12000);
            } else {
                return;
            }
            JSONObject status = new JSONObject(json);
            if (!deviceId.equals(status.optString("deviceId"))) return;
            if (CatWidget.placed(context)) {
                CatWidget.saveStatus(context, json);
                int cat = CatWidget.shown(status);
                // Portraits come over Wi-Fi only.
                if (onWifi) try {
                    CatWidget.savePortrait(context, status.getJSONArray("cats").getJSONObject(cat).optLong("id", cat),
                            get(address, "/portrait/" + cat, CatWidget.PORTRAIT_BYTES));
                } catch (Exception keepOldPortrait) { }
            }
            if (tell) tellCoins(context, prefs, status);
            if (!prefs.getBoolean("enabled", false)) return;
            Set<String> active = new HashSet<>();
            JSONArray cats = status.getJSONArray("cats");
            for (int i = 0; i < cats.length(); i++) {
                JSONObject cat = cats.getJSONObject(i);
                String id = String.valueOf(cat.optLong("id", i));
                java.util.List<String> alerts = new java.util.ArrayList<>();
                if (cat.optBoolean("needsVet")) alerts.add("vet");
                else if (cat.optBoolean("sick")) alerts.add("sick");
                // Low needs, in percent; each alerts once until it recovers.
                if (cat.optInt("food", 100) < 25) alerts.add("food");
                if (cat.optInt("play", 100) < 25) alerts.add("play");
                if (cat.optInt("energy", 100) < 20) alerts.add("energy");
                if (cat.optInt("health", 100) < 30) alerts.add("health");
                if (cat.optInt("love", 100) < 30) alerts.add("love");
                for (String alert : alerts) {
                    String key = id + ":" + alert;
                    active.add(key);
                    if (tell && !prefs.getStringSet("alerts", java.util.Collections.emptySet()).contains(key)) {
                        notifyCare(context, id, cat.optString("name", "Cat"), alert);
                    }
                }
            }
            prefs.edit().putStringSet("alerts", active).apply();
        } catch (Exception ignored) {
            // Stale or unreachable board never creates a new care alert.
        } finally {
            CatWidget.update(context);
        }
    }

    // Once a morning: the coins for yesterday are on the board.
    private static void tellCoins(Context context, SharedPreferences prefs, JSONObject status) {
        int coins = status.optInt("pending"), streak = status.optInt("streak"), day = status.optInt("day");
        int hour = java.util.Calendar.getInstance().get(java.util.Calendar.HOUR_OF_DAY);
        if (coins == 0 || streak == 0 || hour < 6 || hour >= 12 || prefs.getInt("coinsDay", 0) == day) return;
        prefs.edit().putInt("coinsDay", day).apply();
        notify(context, "coins", "Good phone days", 442, "Day " + streak + "! " + coins + " coins are waiting",
                "Visit " + CatWidget.catName(context) + " on CyberCat to collect them.");
    }

    private static void notifyCare(Context context, String id, String name, String alert) {
        // Same words as the board, plus what to do there.
        String title, action;
        switch (alert) {
            case "vet": title = name + " needs the vet"; action = "On CyberCat, tap Check and book the vet."; break;
            case "sick": title = name + " is sick"; action = "On CyberCat, tap Check to find out what is wrong."; break;
            case "food": title = name + " is hungry"; action = "Feed " + name + " on CyberCat. Games earn coins if you are short."; break;
            case "play": title = name + " is bored"; action = "Play a game, or tease " + name + " with the laser or feather."; break;
            case "energy": title = name + " is exhausted"; action = "Put " + name + " to bed on CyberCat."; break;
            case "health": title = name + "'s health is low"; action = "Keep food, play, and energy up, and watch for signs of illness."; break;
            default: title = name + " is lonely"; action = "Pet " + name + " or brush them on CyberCat."; break;
        }
        notify(context, CHANNEL, "Cat care", (id + alert).hashCode(), title, action);
    }

    private static void notify(Context context, String channel, String channelName, int id, String title, String text) {
        NotificationManager manager = (NotificationManager) context.getSystemService(NOTIFICATION_SERVICE);
        manager.createNotificationChannel(new NotificationChannel(channel, channelName, NotificationManager.IMPORTANCE_DEFAULT));
        PendingIntent tap = PendingIntent.getActivity(context, 0, new Intent(context, CompanionActivity.class),
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        manager.notify(id, new Notification.Builder(context, channel)
                .setSmallIcon(android.R.drawable.ic_dialog_info).setContentTitle(title)
                .setContentText(text).setStyle(new Notification.BigTextStyle().bigText(text))
                .setContentIntent(tap).setAutoCancel(true).build());
    }
}
