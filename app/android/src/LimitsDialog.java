package dev.cybercat.companion;

import android.Manifest;
import android.app.AlertDialog;
import android.app.AppOpsManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.os.Process;
import android.provider.Settings;
import android.text.InputType;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.Toast;
import org.json.JSONObject;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

final class LimitsDialog {
    private final CompanionActivity activity;
    private final android.content.SharedPreferences prefs;

    LimitsDialog(CompanionActivity activity) {
        this.activity = activity;
        this.prefs = activity.getSharedPreferences(UsageMonitor.PREFS, Context.MODE_PRIVATE);
    }

    void show() {
        if (android.os.Build.VERSION.SDK_INT >= 33 &&
                activity.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            activity.requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, 409);
        }
        try {
            JSONObject limits = new JSONObject(prefs.getString("limits", "{}"));
            List<String> packages = new ArrayList<>();
            java.util.Iterator<String> keys = limits.keys();
            while (keys.hasNext()) packages.add(keys.next());
            Collections.sort(packages);
            List<String> rows = new ArrayList<>();
            rows.add("Usage Access settings");
            rows.add(prefs.getBoolean("enabled", false) ? "Pause reminders" : "Start reminders");
            rows.add("Add app");
            for (String name : packages) {
                JSONObject limit = limits.getJSONObject(name);
                JSONObject daily = new JSONObject(prefs.getString("daily", "{}"));
                long used = daily.optLong(name) / 60_000;
                rows.add(label(name) + " · " + used + " min today · " + limit.optInt("session") + " min/session · " + limit.optInt("daily") + " min/day");
            }
            new AlertDialog.Builder(activity).setTitle("App limits").setItems(rows.toArray(new String[0]), (dialog, which) -> {
                if (which == 0) activity.startActivity(new Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS));
                else if (which == 1) toggle();
                else if (which == 2) chooseApp();
                else edit(packages.get(which - 3));
            }).setNegativeButton("Close", null).show();
        } catch (Exception error) {
            Toast.makeText(activity, "Could not read app limits", Toast.LENGTH_SHORT).show();
        }
    }

    private void toggle() {
        boolean enabled = !prefs.getBoolean("enabled", false);
        if (enabled && !hasUsageAccess()) {
            activity.startActivity(new Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS));
            return;
        }
        prefs.edit().putBoolean("enabled", enabled).apply();
        UsageMonitor.apply(activity);
        show();
    }

    private boolean hasUsageAccess() {
        AppOpsManager ops = (AppOpsManager) activity.getSystemService(Context.APP_OPS_SERVICE);
        return ops.checkOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), activity.getPackageName()) == AppOpsManager.MODE_ALLOWED;
    }

    private String label(String name) {
        try { return activity.getPackageManager().getApplicationLabel(activity.getPackageManager().getApplicationInfo(name, 0)).toString(); }
        catch (Exception ignored) { return name; }
    }

    private void chooseApp() {
        Intent launcher = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
        List<ResolveInfo> apps = activity.getPackageManager().queryIntentActivities(launcher, 0);
        apps.sort((a, b) -> a.loadLabel(activity.getPackageManager()).toString().compareToIgnoreCase(b.loadLabel(activity.getPackageManager()).toString()));
        List<ResolveInfo> choices = new ArrayList<>();
        List<String> labels = new ArrayList<>();
        for (ResolveInfo app : apps) {
            String name = app.activityInfo.packageName;
            if (name.equals(activity.getPackageName())) continue;
            choices.add(app);
            labels.add(app.loadLabel(activity.getPackageManager()).toString());
        }
        new AlertDialog.Builder(activity).setTitle("Choose app").setItems(labels.toArray(new String[0]),
                (dialog, which) -> edit(choices.get(which).activityInfo.packageName)).setNegativeButton("Back", null).show();
    }

    private void edit(String name) {
        JSONObject limits;
        try { limits = new JSONObject(prefs.getString("limits", "{}")); }
        catch (Exception error) { limits = new JSONObject(); }
        JSONObject old = limits.optJSONObject(name);
        EditText session = minutes(old == null ? 20 : old.optInt("session", 20));
        EditText daily = minutes(old == null ? 60 : old.optInt("daily", 60));
        LinearLayout form = new LinearLayout(activity);
        form.setPadding(40, 20, 40, 0);
        form.setOrientation(LinearLayout.VERTICAL);
        session.setHint("Minutes per session");
        daily.setHint("Minutes per day");
        form.addView(session);
        form.addView(daily);
        JSONObject values = limits;
        AlertDialog.Builder builder = new AlertDialog.Builder(activity).setTitle(label(name)).setView(form)
                .setPositiveButton("Save", (dialog, which) -> {
                    try {
                        int perSession = Integer.parseInt(session.getText().toString());
                        int perDay = Integer.parseInt(daily.getText().toString());
                        if (perSession < 1 || perDay < 1 || perSession > 1440 || perDay > 1440) throw new NumberFormatException();
                        values.put(name, new JSONObject().put("session", perSession).put("daily", perDay));
                        prefs.edit().putString("limits", values.toString()).apply();
                        UsageMonitor.apply(activity);
                    } catch (Exception error) { Toast.makeText(activity, "Enter 1–1440 minutes for each limit", Toast.LENGTH_LONG).show(); }
                }).setNegativeButton("Cancel", null);
        if (old != null) builder.setNeutralButton("Remove", (dialog, which) -> {
            values.remove(name);
            prefs.edit().putString("limits", values.toString()).apply();
            UsageMonitor.apply(activity);
        });
        builder.show();
    }

    private EditText minutes(int value) {
        EditText input = new EditText(activity);
        input.setInputType(InputType.TYPE_CLASS_NUMBER);
        input.setText(String.valueOf(value));
        return input;
    }
}
