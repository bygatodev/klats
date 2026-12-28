package io.github.bygatodev.klats;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/** Після ввімкнення телефона зв'язок відновлюється сам. */
public final class Boot extends BroadcastReceiver {
    @Override public void onReceive(Context c, Intent i) { String a = i.getAction(); if ((Intent.ACTION_BOOT_COMPLETED.equals(a) || Intent.ACTION_MY_PACKAGE_REPLACED.equals(a)) && !App.me.links.isEmpty()) Keep.start(c); }
}
