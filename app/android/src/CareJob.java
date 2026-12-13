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
import android.os.Build;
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
        JobScheduler scheduler = (JobScheduler) context.getSystemService(JOB_SCHEDULER_SERVICE);
        boolean unchanged = prefs.getBoolean("enabled", false) == enabled &&
                prefs.getString("address", "").equals(address) && prefs.getString("deviceId", "").equals(deviceId);
        if (unchanged && (enabled ? scheduler.getPendingJob(JOB_ID) != null : scheduler.getPendingJob(JOB_ID) == null)) return;
        prefs.edit().putBoolean("enabled", enabled).putString("address", address)
                .putString("deviceId", deviceId).apply();
        scheduler.cancel(JOB_ID);
        if (enabled && !address.isEmpty() && !deviceId.isEmpty()) {
            JobInfo job = new JobInfo.Builder(JOB_ID, new ComponentName(context, CareJob.class))
                    .setPeriodic(15 * 60 * 1000L)
                    .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                    .setPersisted(true).build();
            scheduler.schedule(job);
        }
    }

    @Override public boolean onStartJob(JobParameters params) {
        new Thread(() -> {
            try { checkCare(); } finally { jobFinished(params, false); }
        }, "cat-care-check").start();
        return true;
    }

    @Override public boolean onStopJob(JobParameters params) { return false; }

    private void checkCare() {
        SharedPreferences prefs = getSharedPreferences("care", MODE_PRIVATE);
        if (!prefs.getBoolean("enabled", false)) return;
        ConnectivityManager manager = (ConnectivityManager) getSystemService(CONNECTIVITY_SERVICE);
        NetworkCapabilities network = manager.getNetworkCapabilities(manager.getActiveNetwork());
        if (network == null || !network.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)) return;
        String address = prefs.getString("address", "");
        String deviceId = prefs.getString("deviceId", "");
        if (address.isEmpty() || deviceId.isEmpty()) return;
        HttpURLConnection connection = null;
        try {
            String host = address.startsWith("http://") ? address : "http://" + address;
            connection = (HttpURLConnection) new URL(host + "/status").openConnection();
            connection.setConnectTimeout(4000);
            connection.setReadTimeout(4000);
            ByteArrayOutputStream data = new ByteArrayOutputStream();
            byte[] block = new byte[1024];
            try (java.io.InputStream input = connection.getInputStream()) {
                int count;
                while ((count = input.read(block)) != -1) {
                    data.write(block, 0, count);
                    if (data.size() > 4096) return;
                }
            }
            JSONObject status = new JSONObject(data.toString("UTF-8"));
            if (!deviceId.equals(status.optString("deviceId"))) return;
            Set<String> active = new HashSet<>();
            JSONArray cats = status.getJSONArray("cats");
            for (int i = 0; i < cats.length(); i++) {
                JSONObject cat = cats.getJSONObject(i);
                String id = String.valueOf(cat.optLong("id", i));
                String alert = cat.optBoolean("needsVet") ? "vet" : cat.optBoolean("sick") ? "sick" : "";
                if (alert.isEmpty()) continue;
                String key = id + ":" + alert;
                active.add(key);
                if (!prefs.getStringSet("alerts", java.util.Collections.emptySet()).contains(key)) {
                    notifyCare(id, cat.optString("name", "Cat"), alert);
                }
            }
            prefs.edit().putStringSet("alerts", active).apply();
        } catch (Exception ignored) {
            // Stale or unreachable board never creates a new care alert.
        } finally {
            if (connection != null) connection.disconnect();
        }
    }

    private void notifyCare(String id, String name, String alert) {
        NotificationManager manager = (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
        manager.createNotificationChannel(new NotificationChannel(CHANNEL, "Cat care", NotificationManager.IMPORTANCE_DEFAULT));
        Intent open = new Intent(this, CompanionActivity.class);
        PendingIntent tap = PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        String message = alert.equals("vet") ? name + " needs a vet" : name + " is sick";
        Notification notification = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(android.R.drawable.ic_dialog_alert).setContentTitle("CyberCat needs care")
                .setContentText(message).setContentIntent(tap).setAutoCancel(true).build();
        manager.notify((id + alert).hashCode(), notification);
    }
}
