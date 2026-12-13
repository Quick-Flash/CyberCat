package dev.cybercat.companion;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

public class BootReceiver extends BroadcastReceiver {
    @Override public void onReceive(Context context, Intent intent) {
        if (Intent.ACTION_BOOT_COMPLETED.equals(intent.getAction())) {
            try { UsageMonitor.apply(context); }
            catch (RuntimeException ignored) { }
        }
    }
}
