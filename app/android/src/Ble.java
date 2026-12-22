package dev.cybercat.companion;

import android.Manifest;
import android.bluetooth.BluetoothAdapter;
import android.bluetooth.BluetoothDevice;
import android.bluetooth.BluetoothGatt;
import android.bluetooth.BluetoothGattCallback;
import android.bluetooth.BluetoothGattCharacteristic;
import android.bluetooth.BluetoothGattService;
import android.bluetooth.BluetoothManager;
import android.bluetooth.BluetoothProfile;
import android.bluetooth.le.BluetoothLeScanner;
import android.bluetooth.le.ScanCallback;
import android.bluetooth.le.ScanFilter;
import android.bluetooth.le.ScanRecord;
import android.bluetooth.le.ScanResult;
import android.bluetooth.le.ScanSettings;
import android.content.Context;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.ParcelUuid;
import java.io.ByteArrayOutputStream;
import java.util.Collections;
import java.util.UUID;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

// Blocking Bluetooth LE access to CyberCat's status; each visit also sets its clock. Call off the main thread.
final class Ble {
    static final UUID SERVICE = UUID.fromString("6f1c0001-5a3e-4c7b-9a51-3c1f0e7ad0c1");
    static final UUID CHUNK = UUID.fromString("6f1c0002-5a3e-4c7b-9a51-3c1f0e7ad0c1");
    static final UUID CURSOR = UUID.fromString("6f1c0003-5a3e-4c7b-9a51-3c1f0e7ad0c1");
    static final UUID CLOCK = UUID.fromString("6f1c0005-5a3e-4c7b-9a51-3c1f0e7ad0c1");
    static final UUID OWED = UUID.fromString("6f1c0006-5a3e-4c7b-9a51-3c1f0e7ad0c1");
    static final int CHUNK_SIZE = 480;
    static final int MAX_STATUS = 4096;

    static String[] permissions() {
        return Build.VERSION.SDK_INT >= 31
                ? new String[]{Manifest.permission.BLUETOOTH_SCAN, Manifest.permission.BLUETOOTH_CONNECT}
                : new String[]{Manifest.permission.ACCESS_FINE_LOCATION};
    }

    static boolean allowed(Context context) {
        for (String permission : permissions()) {
            if (context.checkSelfPermission(permission) != PackageManager.PERMISSION_GRANTED) return false;
        }
        return true;
    }

    private static BluetoothAdapter adapter(Context context) throws Exception {
        if (!allowed(context)) throw new Exception("Bluetooth permission not granted");
        BluetoothAdapter adapter = context.getSystemService(BluetoothManager.class).getAdapter();
        if (adapter == null || !adapter.isEnabled()) throw new Exception("Bluetooth is off");
        return adapter;
    }

    // Finds the board advertising as CyberCat-<last four of its device ID>; returns its address.
    static String find(Context context, String deviceId, long timeoutMs) throws Exception {
        BluetoothLeScanner scanner = adapter(context).getBluetoothLeScanner();
        if (scanner == null) throw new Exception("Bluetooth is off");
        String name = "CyberCat-" + deviceId.substring(Math.max(0, deviceId.length() - 4));
        BlockingQueue<String> found = new LinkedBlockingQueue<>();
        ScanCallback callback = new ScanCallback() {
            @Override public void onScanResult(int type, ScanResult result) {
                ScanRecord record = result.getScanRecord();
                if (record != null && name.equals(record.getDeviceName())) found.offer(result.getDevice().getAddress());
            }
            @Override public void onScanFailed(int code) { found.offer(""); }
        };
        ScanFilter filter = new ScanFilter.Builder().setServiceUuid(new ParcelUuid(SERVICE)).build();
        ScanSettings settings = new ScanSettings.Builder().setScanMode(ScanSettings.SCAN_MODE_LOW_LATENCY).build();
        scanner.startScan(Collections.singletonList(filter), settings, callback);
        try {
            String address = found.poll(timeoutMs, TimeUnit.MILLISECONDS);
            if (address == null || address.isEmpty()) throw new Exception("CyberCat not found over Bluetooth");
            return address;
        } finally {
            scanner.stopScan(callback);
        }
    }

    // Connects to a known address, pages through the status JSON, and disconnects.
    // Connects to a known board; the first event on events says when its services are ready.
    private static BluetoothGatt open(Context context, String address, BlockingQueue<Object> events) throws Exception {
        BluetoothDevice device = adapter(context).getRemoteDevice(address);
        BluetoothGattCallback callback = new BluetoothGattCallback() {
            @Override public void onConnectionStateChange(BluetoothGatt gatt, int status, int state) {
                if (status == BluetoothGatt.GATT_SUCCESS && state == BluetoothProfile.STATE_CONNECTED) gatt.discoverServices();
                else events.offer(new Exception("Bluetooth disconnected"));
            }
            @Override public void onServicesDiscovered(BluetoothGatt gatt, int status) {
                events.offer(status == BluetoothGatt.GATT_SUCCESS ? "services" : new Exception("Bluetooth services unavailable"));
            }
            @Override public void onCharacteristicWrite(BluetoothGatt gatt, BluetoothGattCharacteristic characteristic, int status) {
                events.offer(status == BluetoothGatt.GATT_SUCCESS ? "written" : new Exception("Bluetooth write failed"));
            }
            @Override public void onCharacteristicRead(BluetoothGatt gatt, BluetoothGattCharacteristic characteristic, byte[] value, int status) {
                events.offer(status == BluetoothGatt.GATT_SUCCESS ? value : new Exception("Bluetooth read failed"));
            }
            @SuppressWarnings("deprecation")
            @Override public void onCharacteristicRead(BluetoothGatt gatt, BluetoothGattCharacteristic characteristic, int status) {
                events.offer(status == BluetoothGatt.GATT_SUCCESS ? characteristic.getValue() : new Exception("Bluetooth read failed"));
            }
        };
        return device.connectGatt(context, false, callback, BluetoothDevice.TRANSPORT_LE);
    }

    // Hands the board a report ("<minutes over a limit>" or "d<day>,<kept>,<UTC offset>"). True once written.
    static boolean writeReport(Context context, String address, String report, String token, long timeoutMs) throws Exception {
        long deadline = System.currentTimeMillis() + timeoutMs;
        BlockingQueue<Object> events = new LinkedBlockingQueue<>();
        BluetoothGatt gatt = open(context, address, events);
        try {
            next(events, deadline);
            BluetoothGattService service = gatt.getService(SERVICE);
            BluetoothGattCharacteristic owed = service == null ? null : service.getCharacteristic(OWED);
            if (owed == null) return false;  // older firmware
            owed.setValue((report + ":" + token).getBytes("UTF-8"));
            owed.setWriteType(BluetoothGattCharacteristic.WRITE_TYPE_DEFAULT);
            if (!gatt.writeCharacteristic(owed)) return false;
            next(events, deadline);
            return true;
        } finally {
            gatt.disconnect();
            gatt.close();
        }
    }

    static String read(Context context, String address, long timeoutMs) throws Exception {
        long deadline = System.currentTimeMillis() + timeoutMs;
        BlockingQueue<Object> events = new LinkedBlockingQueue<>();
        BluetoothGatt gatt = open(context, address, events);
        try {
            next(events, deadline);
            BluetoothGattService service = gatt.getService(SERVICE);
            if (service == null) throw new Exception("Not a CyberCat");
            BluetoothGattCharacteristic cursor = service.getCharacteristic(CURSOR);
            BluetoothGattCharacteristic chunk = service.getCharacteristic(CHUNK);
            // Give the board the time; it keeps the clock running after the phone leaves.
            // Boards without the clock characteristic (older firmware) are left alone.
            BluetoothGattCharacteristic clock = service.getCharacteristic(CLOCK);
            if (clock != null) {
                long seconds = System.currentTimeMillis() / 1000;
                clock.setValue(new byte[]{(byte) seconds, (byte) (seconds >> 8), (byte) (seconds >> 16), (byte) (seconds >> 24)});
                clock.setWriteType(BluetoothGattCharacteristic.WRITE_TYPE_DEFAULT);
                if (gatt.writeCharacteristic(clock)) next(events, deadline);
            }
            ByteArrayOutputStream data = new ByteArrayOutputStream();
            while (true) {
                int offset = data.size();
                cursor.setValue(new byte[]{(byte) offset, (byte) (offset >> 8)});
                cursor.setWriteType(BluetoothGattCharacteristic.WRITE_TYPE_DEFAULT);
                if (!gatt.writeCharacteristic(cursor)) throw new Exception("Bluetooth write refused");
                next(events, deadline);
                if (!gatt.readCharacteristic(chunk)) throw new Exception("Bluetooth read refused");
                byte[] part = (byte[]) next(events, deadline);
                data.write(part);
                if (part.length < CHUNK_SIZE) break;
                if (data.size() > MAX_STATUS) throw new Exception("Bluetooth status too large");
            }
            return data.toString("UTF-8");
        } finally {
            gatt.disconnect();
            gatt.close();
        }
    }

    private static Object next(BlockingQueue<Object> events, long deadline) throws Exception {
        Object event = events.poll(Math.max(1, deadline - System.currentTimeMillis()), TimeUnit.MILLISECONDS);
        if (event == null) throw new Exception("Bluetooth timed out");
        if (event instanceof Exception) throw (Exception) event;
        return event;
    }
}
