package dev.cybercat.companion;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.widget.RemoteViews;
import org.json.JSONArray;
import org.json.JSONObject;
import java.io.File;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;

// Home screen widget: the cat that needs someone most, how it is, and phone time left. Drawn from
// the last status the app or the care job received.
public class CatWidget extends AppWidgetProvider {
    private static final int SIDE = 96;
    static final int PORTRAIT_BYTES = SIDE * SIDE * 2;
    private static final long STALE_MS = 60 * 60_000;

    @Override public void onUpdate(Context context, AppWidgetManager manager, int[] ids) {
        CareJob.schedule(context);
        update(context);
        CareJob.refreshSoon(context);
    }

    @Override public void onDisabled(Context context) { CareJob.schedule(context); }

    static boolean placed(Context context) {
        return AppWidgetManager.getInstance(context).getAppWidgetIds(new ComponentName(context, CatWidget.class)).length > 0;
    }

    // The app keeps its last status in the same file.
    private static File statusFile(Context context) { return new File(context.getFilesDir(), "last-status.json"); }

    static void saveStatus(Context context, String json) throws Exception {
        File next = new File(context.getFilesDir(), "last-status.next");
        Files.write(next.toPath(), json.getBytes(StandardCharsets.UTF_8));
        Files.move(next.toPath(), statusFile(context).toPath(), StandardCopyOption.REPLACE_EXISTING);
    }

    private static JSONObject status(Context context) throws Exception {
        return new JSONObject(new String(Files.readAllBytes(statusFile(context).toPath()), StandardCharsets.UTF_8));
    }

    // RGB565, as the board sends it.
    static void savePortrait(Context context, long id, byte[] pixels) throws Exception {
        if (pixels.length != PORTRAIT_BYTES) return;
        Bitmap portrait = Bitmap.createBitmap(SIDE, SIDE, Bitmap.Config.RGB_565);
        portrait.copyPixelsFromBuffer(ByteBuffer.wrap(pixels));
        try (java.io.OutputStream out = context.openFileOutput("widget-" + id + ".png", Context.MODE_PRIVATE)) {
            portrait.compress(Bitmap.CompressFormat.PNG, 100, out);
        }
    }

    private static Bitmap portrait(Context context, long id) {
        BitmapFactory.Options options = new BitmapFactory.Options();
        Bitmap picture = BitmapFactory.decodeFile(new File(context.getFilesDir(), "widget-" + id + ".png").getPath());
        if (picture == null) {
            // The app's copy is eight times larger.
            options.inSampleSize = 8;
            picture = BitmapFactory.decodeFile(new File(context.getFilesDir(), "portraits/" + id + ".png").getPath(), options);
        }
        return picture == null ? null : Bitmap.createScaledBitmap(picture, SIDE * 3, SIDE * 3, false);
    }

    // What is wrong with a cat, in the app's words, or null.
    private static String trouble(JSONObject cat) {
        if (cat.optBoolean("needsVet")) return "Needs the vet";
        if (cat.optBoolean("sick")) return "Sick";
        String[][] needs = {{"food", "Hungry"}, {"play", "Bored"}, {"energy", "Tired"}, {"health", "Unwell"}, {"love", "Lonely"}};
        String worst = null;
        int least = LOW + 1;
        for (String[] need : needs) {
            int value = cat.optInt(need[0], 100);
            if (value < least) { least = value; worst = need[1]; }
        }
        return worst;
    }
    // design::LOW_ABOVE in the app.
    private static final int LOW = 25;

    // Index of the first cat in trouble, or else the one on the board's screen.
    static int shown(JSONObject status) throws Exception {
        JSONArray cats = status.getJSONArray("cats");
        for (int i = 0; i < cats.length(); i++) if (trouble(cats.getJSONObject(i)) != null) return i;
        return Math.min(status.optInt("selected"), cats.length() - 1);
    }

    static String catName(Context context) {
        try {
            JSONObject status = status(context);
            return status.getJSONArray("cats").getJSONObject(shown(status)).getString("name");
        } catch (Exception error) { return "Your cat"; }
    }

    static void update(Context context) {
        if (!placed(context)) return;
        RemoteViews views = new RemoteViews(context.getPackageName(), R.layout.cat_widget);
        views.setOnClickPendingIntent(R.id.widget, PendingIntent.getActivity(context, 0, new Intent(context, CompanionActivity.class),
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
        String name = "CyberCat", mood = "Tap to set up", left = Limits.left(context);
        try {
            JSONObject status = status(context);
            int index = shown(status);
            JSONObject cat = status.getJSONArray("cats").getJSONObject(index);
            long at = statusFile(context).lastModified(), age = System.currentTimeMillis() - at;
            String trouble = trouble(cat);
            name = cat.getString("name");
            boolean sulking = status.optBoolean("agitated") && age < STALE_MS || age < status.optLong("sulk") * 1000;
            mood = sulking ? "Sulking" : trouble != null ? trouble : cat.optBoolean("sleeping") ? "Asleep" : "Happy";
            if (age > STALE_MS) mood += ", seen " + android.text.format.DateFormat.getTimeFormat(context).format(at);
            Bitmap picture = portrait(context, cat.optLong("id", index));
            if (picture != null) views.setImageViewBitmap(R.id.widget_cat, picture);
        } catch (Exception noStatusYet) { }
        views.setTextViewText(R.id.widget_name, name);
        views.setTextViewText(R.id.widget_mood, mood);
        views.setTextViewText(R.id.widget_left, left);
        views.setViewVisibility(R.id.widget_left, left.isEmpty() ? android.view.View.GONE : android.view.View.VISIBLE);
        AppWidgetManager.getInstance(context).updateAppWidget(new ComponentName(context, CatWidget.class), views);
    }
}
