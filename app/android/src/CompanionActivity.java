package dev.cybercat.companion;

import android.Manifest;
import android.content.pm.PackageManager;
import dev.zgui.android.ZguiActivity;
import org.json.JSONObject;

public class CompanionActivity extends ZguiActivity {
    static { System.loadLibrary("cybercat_companion"); }
    public String limits(String command) { return Limits.handle(this, command); }

    // Name of the Wi-Fi the phone is on, or "" (Android needs location permission to tell).
    // Asks for the permission once; the next call after it is granted returns the name.
    private boolean askedLocation;
    public String currentWifi() {
        if (checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) != PackageManager.PERMISSION_GRANTED) {
            if (!askedLocation) {
                askedLocation = true;
                runOnUiThread(() -> requestPermissions(new String[]{Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION}, 411));
            }
            return "";
        }
        android.net.wifi.WifiManager wifi = getApplicationContext().getSystemService(android.net.wifi.WifiManager.class);
        @SuppressWarnings("deprecation")
        String ssid = wifi.getConnectionInfo().getSSID();
        if (ssid == null || ssid.equals("<unknown ssid>")) return "";
        if (ssid.length() >= 2 && ssid.startsWith("\"") && ssid.endsWith("\"")) ssid = ssid.substring(1, ssid.length() - 1);
        return ssid.equals("CyberCat Setup") ? "" : ssid;
    }

    // Shared with the usage monitor (limit reports) and the care job (Bluetooth fallback).
    public void saveBoard(String address, String token, String ble) {
        getSharedPreferences(UsageMonitor.BOARD, MODE_PRIVATE).edit()
                .putString("address", address).putString("token", token).putString("ble", ble).apply();
        // The board keeps local time from the phone's offset; tell it when that changes.
        int offset = Owed.offsetMinutes();
        if (offset == sentOffset || sendingOffset) return;
        sendingOffset = true;
        new Thread(() -> {
            if (UsageMonitor.postToCat(this, "sync=1")) sentOffset = offset;
            sendingOffset = false;
        }, "cat-offset").start();
    }
    private volatile int sentOffset = Integer.MIN_VALUE;
    private volatile boolean sendingOffset = false;

    // Rust reads "ok:<value>" or "error:<message>".
    public String bleFind(String deviceId) {
        try { return "ok:" + Ble.find(this, deviceId, 15000); }
        catch (Exception error) { return "error:" + error.getMessage(); }
    }
    public String bleRead(String address) {
        try { return "ok:" + Ble.read(this, address, 12000); }
        catch (Exception error) { return "error:" + error.getMessage(); }
    }
    public boolean bleAllowed() { return Ble.allowed(this); }
    public void requestBle() {
        runOnUiThread(() -> { if (!Ble.allowed(this)) requestPermissions(Ble.permissions(), 409); });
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

    public void openVideo() {
        startActivity(new android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse("https://youtu.be/cOHjZEVgwPQ")));
    }

    public String installUpdate(String path) {
        try { return Updates.install(this, path); }
        catch (Exception error) { return error.getMessage(); }
    }

    // The signed bundle was downloaded before joining the offline recovery hotspot.
    public String installFirmware(String path, String deviceId) {
        if (android.os.Build.VERSION.SDK_INT < 29) return "firmware-done:Firmware updates require Android 10 or later";
        try {
            java.io.File file = new java.io.File(path).getCanonicalFile();
            java.io.File shared = new java.io.File(getFilesDir(), "zgui-shared").getCanonicalFile();
            if (!file.getParentFile().equals(shared) || !file.getName().equals("cybercat-firmware.bin"))
                return "firmware-done:Invalid firmware file";
            android.net.ConnectivityManager manager = getSystemService(android.net.ConnectivityManager.class);
            android.net.NetworkRequest request = new android.net.NetworkRequest.Builder()
                .addTransportType(android.net.NetworkCapabilities.TRANSPORT_WIFI)
                .removeCapability(android.net.NetworkCapabilities.NET_CAPABILITY_INTERNET)
                .setNetworkSpecifier(new android.net.wifi.WifiNetworkSpecifier.Builder()
                    .setSsid("CyberCat Recovery-" + deviceId).setWpa2Passphrase("cybercat1").build())
                .build();
            manager.requestNetwork(request, new android.net.ConnectivityManager.NetworkCallback() {
                private boolean sent;
                @Override public void onLinkPropertiesChanged(android.net.Network network, android.net.LinkProperties link) {
                    boolean addressed = false;
                    for (android.net.LinkAddress address : link.getLinkAddresses())
                        if (address.getAddress() instanceof java.net.Inet4Address) addressed = true;
                    if (!addressed || sent) return;
                    sent = true;
                    android.net.ConnectivityManager.NetworkCallback self = this;
                    new Thread(() -> {
                        String outcome;
                        try (java.net.Socket socket = network.getSocketFactory().createSocket();
                             java.io.InputStream input = new java.io.FileInputStream(file)) {
                            socket.connect(new java.net.InetSocketAddress("192.168.4.1", 8080), 15000);
                            socket.setSoTimeout(60000);
                            java.io.OutputStream output = socket.getOutputStream();
                            byte[] buffer = new byte[4096];
                            long count = 0;
                            int n;
                            while ((n = input.read(buffer)) != -1) {
                                output.write(buffer, 0, n);
                                count += n;
                                report("Installing firmware: " + count * 100 / file.length() + "% sent");
                            }
                            output.flush();
                            String answer = new java.io.BufferedReader(new java.io.InputStreamReader(socket.getInputStream())).readLine();
                            if (!"OK".equals(answer)) throw new java.io.IOException("Recovery rejected firmware");
                            outcome = "firmware-done:CyberCat updated. Reconnecting…";
                        } catch (Exception failure) {
                            // A VPN that apps may not bypass (Tailscale, for one) blocks the hotspot outright.
                            outcome = "firmware-done:Update failed: " + (String.valueOf(failure.getMessage()).contains("EPERM")
                                    ? "a VPN is blocking the cat's update Wi-Fi. Pause your VPN, or exclude CyberCat from it, then try again."
                                    : failure.getMessage());
                        }
                        manager.unregisterNetworkCallback(self);
                        report(outcome);
                    }).start();
                }
                @Override public void onUnavailable() { report("firmware-done:Could not join CyberCat Recovery. Retry update."); }
            }, 60000);
            return "Joining CyberCat Recovery…";
        } catch (Exception error) { return "firmware-done:" + error.getMessage(); }
    }

    private static final String SETUP_SSID = "CyberCat Setup";
    private static final String SETUP_PASSWORD = "cybercat1";

    // Joins CyberCat's setup hotspot, takes its pairing details, and hands it the home Wi-Fi.
    // Reports "paired:<deviceId>#<token>"; the app then finds the board over Bluetooth.
    public void setupWifi(String ssid, String password) {
        if (android.os.Build.VERSION.SDK_INT < 29) {
            report("Wi-Fi setup needs Android 10 or later");
            return;
        }
        runOnUiThread(() -> {
            if (!Ble.allowed(this)) requestPermissions(Ble.permissions(), 409);
        });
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
            // Start once the phone has an address on the hotspot; onAvailable comes before that.
            @Override public void onLinkPropertiesChanged(android.net.Network network, android.net.LinkProperties link) {
                boolean addressed = false;
                for (android.net.LinkAddress address : link.getLinkAddresses()) {
                    if (address.getAddress() instanceof java.net.Inet4Address) addressed = true;
                }
                android.util.Log.d("CyberCatSetup", "hotspot link " + link.getLinkAddresses() + " network " + network);
                if (!addressed || sent) return;
                sent = true;
                android.net.ConnectivityManager.NetworkCallback self = this;
                new Thread(() -> {
                    String outcome;
                    try {
                        // Android calls this before the phone has an address on the hotspot; retry
                        // until it does.
                        String answer = null;
                        for (int attempt = 0; answer == null; attempt++) {
                            try { answer = fetch(network, "http://192.168.4.1/pair", null); }
                            catch (java.io.IOException notYet) {
                                android.util.Log.w("CyberCatSetup", "pair attempt " + attempt + " failed", notYet);
                                // A VPN that apps may not bypass (Tailscale, for one) blocks the hotspot outright.
                                if (String.valueOf(notYet.getMessage()).contains("EPERM")) throw new Exception(
                                        "a VPN is blocking the cat's setup Wi-Fi. Pause your VPN, or exclude CyberCat from it, then try again.");
                                if (attempt >= 15) throw notYet;
                                Thread.sleep(1000);
                            }
                        }
                        JSONObject pair = new JSONObject(answer);
                        String deviceId = pair.getString("deviceId");
                        String token = pair.getString("token");
                        Thread.sleep(1000);
                        String body = "s=" + java.net.URLEncoder.encode(ssid, "UTF-8")
                                + "&p=" + java.net.URLEncoder.encode(password, "UTF-8");
                        String resultUrl = "http://192.168.4.1/wifi-result";
                        fetch(network, "http://192.168.4.1/wifisave", body);
                        Thread.sleep(1000);
                        String result = fetch(network, resultUrl, null);
                        if ("wrong-password".equals(result)) {
                            throw new Exception("Incorrect password for " + ssid + ". Enter it again.");
                        }
                        if (!"connected".equals(result)) {
                            throw new Exception("CyberCat could not join " + ssid + ".");
                        }
                        outcome = "paired:" + deviceId + "#" + token;
                    } catch (Exception failure) {
                        android.util.Log.w("CyberCatSetup", "setup failed", failure);
                        outcome = "Could not set up CyberCat: " + failure.getMessage();
                    }
                    manager.unregisterNetworkCallback(self);
                    report(outcome);
                }).start();
            }
            @Override public void onLost(android.net.Network network) {
                android.util.Log.w("CyberCatSetup", "hotspot lost " + network);
            }
            @Override public void onUnavailable() {
                report("Could not join " + SETUP_SSID + ". On CyberCat, open Options and tap Set up Wi-Fi first.");
            }
        }, 60000);
    }

    // GET, or POST a form body, over the setup hotspot.
    private static String fetch(android.net.Network network, String url, String form) throws Exception {
        java.net.HttpURLConnection http = (java.net.HttpURLConnection) network.openConnection(new java.net.URL(url));
        try {
            http.setConnectTimeout(5000);
            http.setReadTimeout(url.endsWith("/wifi-result") ? 30000 : 10000);
            if (form != null) {
                http.setRequestMethod("POST");
                http.setDoOutput(true);
                http.setRequestProperty("Content-Type", "application/x-www-form-urlencoded");
                http.getOutputStream().write(form.getBytes(java.nio.charset.StandardCharsets.UTF_8));
            }
            int code = http.getResponseCode();
            if (code != 200) throw new Exception("CyberCat answered " + code + (code == 404 ? "; update its firmware" : ""));
            java.io.ByteArrayOutputStream data = new java.io.ByteArrayOutputStream();
            try (java.io.InputStream input = http.getInputStream()) {
                byte[] block = new byte[512];
                int count;
                while ((count = input.read(block)) != -1 && data.size() < 8192) data.write(block, 0, count);
            }
            return data.toString("UTF-8");
        } finally {
            http.disconnect();
        }
    }

    private String result;

    public synchronized String takeReport() {
        String value = result;
        result = null;
        return value;
    }

    private synchronized void report(String value) { result = value; }

    private volatile boolean foreground;

    // Read from Rust: the board is polled only while the app is in front.
    public boolean isForeground() { return foreground; }

    @Override protected void onResume() {
        super.onResume();
        foreground = true;
    }

    @Override protected void onPause() {
        foreground = false;
        // The widget shows what the app just showed.
        CareJob.refreshSoon(this);
        super.onPause();
    }
}
