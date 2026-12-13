package dev.cybercat.companion;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;
import java.io.File;
import java.util.Arrays;

/** Installer handoff for downloaded updates. Ported from Roamlog's Updates.java. */
public final class Updates {
    private static long version(PackageInfo info) {
        return Build.VERSION.SDK_INT >= 28 ? info.getLongVersionCode() : info.versionCode;
    }

    @SuppressWarnings("deprecation")
    public static long installedVersion(Activity activity) throws Exception {
        return version(activity.getPackageManager().getPackageInfo(activity.getPackageName(), PackageManager.GET_SIGNATURES));
    }

    /** Returns a user-facing message; throws when the file is not a newer, same-key build. */
    @SuppressWarnings("deprecation")
    public static String install(Activity activity, String path) throws Exception {
        PackageManager pm = activity.getPackageManager();
        PackageInfo installed = pm.getPackageInfo(activity.getPackageName(), PackageManager.GET_SIGNATURES);
        File apk = new File(path).getCanonicalFile();
        File shared = new File(activity.getFilesDir(), "zgui-shared").getCanonicalFile();
        if (!apk.getParentFile().equals(shared) || !apk.getName().equals("cybercat-update.apk"))
            throw new Exception("Invalid update file");
        PackageInfo incoming = pm.getPackageArchiveInfo(apk.getPath(), PackageManager.GET_SIGNATURES);
        if (incoming == null || !installed.packageName.equals(incoming.packageName))
            throw new Exception("Update package does not match this app");
        if (version(incoming) <= version(installed)) throw new Exception("Update is not newer");
        if (installed.signatures == null || incoming.signatures == null || installed.signatures.length == 0
                || !Arrays.equals(installed.signatures, incoming.signatures))
            throw new Exception("Update signing certificate does not match; existing data kept");
        if (Build.VERSION.SDK_INT >= 26 && !pm.canRequestPackageInstalls()) {
            activity.runOnUiThread(() -> activity.startActivity(new Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + activity.getPackageName()))));
            return "Allow updates from CyberCat, then tap Install update again.";
        }
        Uri uri = Uri.parse("content://" + activity.getPackageName() + ".zgui.files/" + apk.getName());
        activity.runOnUiThread(() -> activity.startActivity(new Intent(Intent.ACTION_INSTALL_PACKAGE, uri)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)));
        return "Confirm the update in Android's installer. Cats and limits stay on this device.";
    }
}
