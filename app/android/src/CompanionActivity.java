package dev.cybercat.companion;

import android.Manifest;
import android.app.Dialog;
import android.content.pm.PackageManager;
import android.hardware.Camera;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import dev.zgui.android.ZguiActivity;

public class CompanionActivity extends ZguiActivity {
    static { System.loadLibrary("cybercat_companion"); }
    public void openLimits() {
        runOnUiThread(() -> new LimitsDialog(this).show());
    }

    public void saveBoard(String address, String token) {
        getSharedPreferences(UsageMonitor.BOARD, MODE_PRIVATE).edit()
                .putString("address", address).putString("token", token).apply();
    }

    public void setCare(boolean enabled, String address, String deviceId) {
        runOnUiThread(() -> {
            if (enabled && android.os.Build.VERSION.SDK_INT >= 33 &&
                    checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, 408);
            }
            CareJob.configure(this, enabled, address, deviceId);
        });
    }

    public long installedVersion() throws Exception { return Updates.installedVersion(this); }

    public String installUpdate(String path) {
        try { return Updates.install(this, path); }
        catch (Exception error) { return error.getMessage(); }
    }

    private static final String SETUP_SSID = "CyberCat Setup";
    private static final String SETUP_PASSWORD = "cybercat1";

    // Joins CyberCat's setup hotspot, hands it the home Wi-Fi, then opens the QR scanner.
    public void setupWifi(String ssid, String password) {
        if (android.os.Build.VERSION.SDK_INT < 29) {
            report("Wi-Fi setup needs Android 10 or later");
            return;
        }
        report("Joining " + SETUP_SSID + "…");
        android.net.ConnectivityManager manager = getSystemService(android.net.ConnectivityManager.class);
        android.net.NetworkRequest request = new android.net.NetworkRequest.Builder()
                .addTransportType(android.net.NetworkCapabilities.TRANSPORT_WIFI)
                .removeCapability(android.net.NetworkCapabilities.NET_CAPABILITY_INTERNET)
                .setNetworkSpecifier(new android.net.wifi.WifiNetworkSpecifier.Builder()
                        .setSsid(SETUP_SSID).setWpa2Passphrase(SETUP_PASSWORD).build())
                .build();
        manager.requestNetwork(request, new android.net.ConnectivityManager.NetworkCallback() {
            private boolean sent;
            @Override public void onAvailable(android.net.Network network) {
                if (sent) return;
                sent = true;
                android.net.ConnectivityManager.NetworkCallback self = this;
                new Thread(() -> {
                    String error = null;
                    try {
                        java.net.HttpURLConnection http = (java.net.HttpURLConnection)
                                network.openConnection(new java.net.URL("http://192.168.4.1/wifisave"));
                        http.setConnectTimeout(5000);
                        http.setReadTimeout(10000);
                        http.setRequestMethod("POST");
                        http.setDoOutput(true);
                        http.setRequestProperty("Content-Type", "application/x-www-form-urlencoded");
                        String body = "s=" + java.net.URLEncoder.encode(ssid, "UTF-8")
                                + "&p=" + java.net.URLEncoder.encode(password, "UTF-8");
                        http.getOutputStream().write(body.getBytes(java.nio.charset.StandardCharsets.UTF_8));
                        int code = http.getResponseCode();
                        http.disconnect();
                        if (code != 200) error = "CyberCat answered " + code;
                    } catch (Exception failure) {
                        error = "Could not reach CyberCat: " + failure.getMessage();
                    }
                    manager.unregisterNetworkCallback(self);
                    if (error != null) report(error);
                    else {
                        report("Wi-Fi sent. Scan the code CyberCat shows once it connects.");
                        scan();
                    }
                }).start();
            }
            @Override public void onUnavailable() {
                report("Could not join " + SETUP_SSID + ". On CyberCat, open Options and tap Set up Wi-Fi first.");
            }
        }, 60000);
    }

    private Dialog scanner;
    private Camera camera;
    private String result;
    private long lastFrame;
    private static native String decode(int width, int height, byte[] frame);

    public void scan() {
        runOnUiThread(() -> {
            if (scanner != null) return;
            if (checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
                requestPermissions(new String[]{Manifest.permission.CAMERA}, 407);
            } else openScanner();
        });
    }

    public synchronized String takeScan() {
        String value = result;
        result = null;
        return value;
    }

    private synchronized void report(String value) { result = value; }

    @Override public void onRequestPermissionsResult(int request, String[] names, int[] grants) {
        super.onRequestPermissionsResult(request, names, grants);
        if (request != 407) return;
        if (grants.length > 0 && grants[0] == PackageManager.PERMISSION_GRANTED) openScanner();
        else report("Camera permission denied");
    }

    private void openScanner() {
        Dialog dialog = new Dialog(this, android.R.style.Theme_Material_NoActionBar);
        scanner = dialog;
        SurfaceView preview = new SurfaceView(this);
        dialog.setContentView(preview);
        dialog.setOnDismissListener(ignored -> {
            closeCamera();
            scanner = null;
        });
        preview.getHolder().addCallback(new SurfaceHolder.Callback() {
            public void surfaceCreated(SurfaceHolder holder) {
                try {
                    camera = Camera.open();
                    camera.setDisplayOrientation(90);
                    Camera.Parameters settings = camera.getParameters();
                    if (settings.getSupportedFocusModes().contains(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE)) {
                        settings.setFocusMode(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE);
                        camera.setParameters(settings);
                    }
                    Camera.Size size = camera.getParameters().getPreviewSize();
                    camera.setPreviewDisplay(holder);
                    camera.setPreviewCallback((frame, source) -> {
                        long now = android.os.SystemClock.elapsedRealtime();
                        if (now - lastFrame < 250) return;
                        lastFrame = now;
                        String ip = decode(size.width, size.height, frame);
                        if (!ip.isEmpty()) {
                            report("cybercat:" + ip);
                            dialog.dismiss();
                        }
                    });
                    camera.startPreview();
                } catch (Exception error) {
                    report("Could not open camera");
                    dialog.dismiss();
                }
            }
            public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {}
            public void surfaceDestroyed(SurfaceHolder holder) { closeCamera(); }
        });
        dialog.show();
    }

    private void closeCamera() {
        if (camera == null) return;
        camera.setPreviewCallback(null);
        camera.release();
        camera = null;
    }

    private volatile boolean foreground;

    // Read from Rust: the board is polled only while the app is in front.
    public boolean isForeground() { return foreground; }

    @Override protected void onResume() {
        super.onResume();
        foreground = true;
    }

    @Override protected void onPause() {
        foreground = false;
        if (scanner != null) scanner.dismiss();
        super.onPause();
    }
}
