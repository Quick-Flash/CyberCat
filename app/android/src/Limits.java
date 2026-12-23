package dev.cybercat.companion;

import android.Manifest;
import android.app.AppOpsManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.os.Process;
import android.provider.Settings;
import org.json.JSONArray;
import org.json.JSONObject;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;

// App limits for the Limits screen. Rust sends one JSON command and gets the new state back:
// {"op":"get"|"apps"|"access"|"enable","on":bool|"set","package","session","daily"|"goal","package","daily"|"remove","package"}
// A limit warns and makes the cat sulk; a goal (a good app) makes the cat happier once a day when met.
// {"op":"bedtime","on","start","end"}: limited apps count as over limit between those hours.
final class Limits {
    static String handle(CompanionActivity activity, String command) {
        try {
            JSONObject request = new JSONObject(command);
            SharedPreferences prefs = activity.getSharedPreferences(UsageMonitor.PREFS, Context.MODE_PRIVATE);
            JSONObject limits = new JSONObject(prefs.getString("limits", "{}"));
            switch (request.getString("op")) {
                case "apps":
                    return apps(activity).toString();
                case "access":
                    activity.startActivity(new Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS));
                    break;
                case "enable": {
                    boolean on = request.getBoolean("on");
                    if (on && !hasAccess(activity)) {
                        activity.startActivity(new Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS));
                        break;
                    }
                    if (on && android.os.Build.VERSION.SDK_INT >= 33 &&
                            activity.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                        activity.runOnUiThread(() -> activity.requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, 410));
                    }
                    prefs.edit().putBoolean("enabled", on).apply();
                    UsageMonitor.apply(activity);
                    break;
                }
                case "set": {
                    int session = request.getInt("session");
                    int daily = request.getInt("daily");
                    if (session < 1 || daily < 1 || session > 1440 || daily > 1440) throw new IllegalArgumentException("Enter 1–1440 minutes for each limit");
                    limits.put(request.getString("package"), new JSONObject().put("session", session).put("daily", daily));
                    prefs.edit().putString("limits", limits.toString()).apply();
                    UsageMonitor.apply(activity);
                    break;
                }
                case "goal": {
                    int daily = request.getInt("daily");
                    if (daily < 1 || daily > 1440) throw new IllegalArgumentException("Enter 1–1440 minutes for the daily goal");
                    limits.put(request.getString("package"), new JSONObject().put("goal", daily));
                    prefs.edit().putString("limits", limits.toString()).apply();
                    UsageMonitor.apply(activity);
                    break;
                }
                case "bedtime": {
                    int start = request.getInt("start"), end = request.getInt("end");
                    if (start < 0 || start > 23 || end < 0 || end > 23) throw new IllegalArgumentException("Enter hours from 0 to 23");
                    prefs.edit().putBoolean("bedtime", request.getBoolean("on")).putInt("bedStart", start).putInt("bedEnd", end).apply();
                    break;
                }
                case "remove":
                    limits.remove(request.getString("package"));
                    prefs.edit().putString("limits", limits.toString()).apply();
                    UsageMonitor.apply(activity);
                    break;
                case "get":
                    break;
                default:
                    throw new IllegalArgumentException("Unknown limits command");
            }
            return state(activity, prefs).toString();
        } catch (Exception error) {
            try { return new JSONObject().put("error", String.valueOf(error.getMessage())).toString(); }
            catch (Exception ignored) { return "{\"error\":\"App limits failed\"}"; }
        }
    }

    private static JSONObject state(Context context, SharedPreferences prefs) throws Exception {
        JSONObject limits = new JSONObject(prefs.getString("limits", "{}"));
        boolean today = prefs.getLong("day", 0) == UsageMonitor.todayStart();
        JSONObject daily = today ? new JSONObject(prefs.getString("daily", "{}")) : new JSONObject();
        JSONObject rewarded = UsageMonitor.rewardedToday(prefs);
        List<JSONObject> apps = new ArrayList<>();
        Iterator<String> keys = limits.keys();
        while (keys.hasNext()) {
            String name = keys.next();
            JSONObject limit = limits.getJSONObject(name);
            boolean goal = limit.has("goal");
            apps.add(new JSONObject().put("package", name).put("label", label(context, name)).put("goal", goal)
                    .put("session", limit.optInt("session", 20)).put("daily", goal ? limit.optInt("goal") : limit.optInt("daily", 60))
                    .put("used", daily.optLong(name) / 60_000).put("met", rewarded.optBoolean(name)));
        }
        apps.sort((a, b) -> a.optString("label").compareToIgnoreCase(b.optString("label")));
        return new JSONObject().put("enabled", prefs.getBoolean("enabled", false))
                .put("bedtime", prefs.getBoolean("bedtime", false))
                .put("bedStart", prefs.getInt("bedStart", 22)).put("bedEnd", prefs.getInt("bedEnd", 7))
                .put("history", UsageMonitor.history(prefs))
                .put("today", UsageMonitor.calendarDay(System.currentTimeMillis()))
                .put("bedNow", UsageMonitor.bedtime(prefs, System.currentTimeMillis()))
                .put("overMs", today ? prefs.getLong("overMs", 0) : 0)
                .put("access", hasAccess(context)).put("apps", new JSONArray(apps));
    }

    private static JSONArray apps(Context context) throws Exception {
        PackageManager packages = context.getPackageManager();
        Intent launcher = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
        List<JSONObject> apps = new ArrayList<>();
        java.util.Set<String> seen = new java.util.HashSet<>();
        for (ResolveInfo app : packages.queryIntentActivities(launcher, 0)) {
            String name = app.activityInfo.packageName;
            if (name.equals(context.getPackageName()) || !seen.add(name)) continue;
            apps.add(new JSONObject().put("package", name).put("label", app.loadLabel(packages).toString()));
        }
        apps.sort((a, b) -> a.optString("label").compareToIgnoreCase(b.optString("label")));
        return new JSONArray(apps);
    }

    private static boolean hasAccess(Context context) {
        AppOpsManager ops = (AppOpsManager) context.getSystemService(Context.APP_OPS_SERVICE);
        return ops.checkOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), context.getPackageName()) == AppOpsManager.MODE_ALLOWED;
    }

    // The limit that runs out first today, for the widget. Empty when nothing is tracked.
    static String left(Context context) {
        try {
            JSONObject state = state(context, context.getSharedPreferences(UsageMonitor.PREFS, Context.MODE_PRIVATE));
            if (!state.getBoolean("enabled") || !state.getBoolean("access")) return "";
            JSONArray apps = state.getJSONArray("apps");
            String first = "";
            long least = Long.MAX_VALUE;
            for (int i = 0; i < apps.length(); i++) {
                JSONObject app = apps.getJSONObject(i);
                long left = Math.max(0, app.getInt("daily") - app.getLong("used"));
                if (app.getBoolean("goal") || left >= least) continue;
                least = left;
                first = app.getString("label");
            }
            if (first.isEmpty()) return "";
            if (state.getBoolean("bedNow")) return "It's bedtime";
            return least == 0 ? first + " is used up today" : least + " min of " + first + " left";
        } catch (Exception error) { return ""; }
    }

    static String label(Context context, String name) {
        try { return context.getPackageManager().getApplicationLabel(context.getPackageManager().getApplicationInfo(name, 0)).toString(); }
        catch (Exception ignored) { return name; }
    }
}
