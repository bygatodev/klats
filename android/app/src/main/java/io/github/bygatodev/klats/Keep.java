package io.github.bygatodev.klats;

import android.app.*;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.net.ConnectivityManager;
import android.net.LinkProperties;
import android.net.Network;
import android.os.IBinder;
import org.json.JSONArray;
import org.json.JSONObject;
import java.util.*;

/** Тримає зв'язок, коли вікно закрите, і показує сповіщення про нові завдання. */
public final class Keep extends Service {
    private static final int ID = 1; private static Keep me;
    private final ConnectivityManager.NetworkCallback net = new ConnectivityManager.NetworkCallback() {
        @Override public void onAvailable(Network n) { poke(); }
        @Override public void onLinkPropertiesChanged(Network n, LinkProperties p) { poke(); }
    };
    static void poke() { App.me.main.post(() -> { for (Link l : App.me.links) if (!l.on) l.poke(); }); }
    static void start(Context c) { if (!App.me.back()) return; try { c.startForegroundService(new Intent(c, Keep.class)); } catch (IllegalStateException e) { /* система не дала з фону: запуститься з вікном */ } }
    static void end() { if (me != null) { me.stopForeground(STOP_FOREGROUND_REMOVE); me.stopSelf(); } }
    @Override public IBinder onBind(Intent i) { return null; }
    @Override public void onCreate() { super.onCreate(); me = this; getSystemService(ConnectivityManager.class).registerDefaultNetworkCallback(net); }
    @Override public int onStartCommand(Intent i, int f, int id) { startForeground(ID, state(this), ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE); if (i != null && "off".equals(i.getAction())) App.me.back(false); if (App.me.links.isEmpty() || !App.me.back()) { stopForeground(STOP_FOREGROUND_REMOVE); stopSelf(); return START_NOT_STICKY; } return START_STICKY; }
    @Override public void onDestroy() { me = null; getSystemService(ConnectivityManager.class).unregisterNetworkCallback(net); super.onDestroy(); }
    static void note(Context c) { if (me != null && App.me.back()) c.getSystemService(NotificationManager.class).notify(ID, state(c)); }
    private static Notification state(Context c) {
        List<String> on = new ArrayList<>(); for (Link l : App.me.links) if (l.on) on.add(l.name());
        return new Notification.Builder(c, "link").setSmallIcon(R.drawable.note).setContentTitle(on.isEmpty() ? App.me.say(R.string.searching) : App.me.say(R.string.with, String.join(", ", on))).setOngoing(true).setShowWhen(false).setContentIntent(go(c, null, null))
            .addAction(new Notification.Action.Builder(null, App.me.say(R.string.off), PendingIntent.getService(c, 0, new Intent(c, Keep.class).setAction("off"), PendingIntent.FLAG_IMMUTABLE)).build()).build();
    }
    private static PendingIntent go(Context c, Link l, String id) { Intent i = new Intent(c, Main.class).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP); if (id != null) i.putExtra("pc", l.pc.optString("f")).putExtra("id", id); return PendingIntent.getActivity(c, id == null ? 0 : (l.pc.optString("f") + id).hashCode(), i, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT); }
    static String tag(Link l, String id) { return l.pc.optString("f") + "/" + id; }
    private static void say(Link l, JSONObject t, String text, String sub) {
        Context c = App.me; Notification.Builder b = new Notification.Builder(c, "tasks").setSmallIcon(R.drawable.note).setColor(0xFF25C98B).setContentTitle(text).setContentText(t.optString("title")).setSubText(App.me.links.size() > 1 ? l.name() : null).setAutoCancel(true).setContentIntent(go(c, l, t.optString("id")));
        if (!sub.isEmpty()) b.setStyle(new Notification.BigTextStyle().bigText(t.optString("title") + "\n" + sub));
        // На заблокованому екрані без назви завдання.
        b.setPublicVersion(new Notification.Builder(c, "tasks").setSmallIcon(R.drawable.note).setContentTitle(text).build()); c.getSystemService(NotificationManager.class).notify(tag(l, t.optString("id")), 2, b.build());
    }
    /** Про кожну нову версію застосунку раз. */
    static void fresh() {
        App c = App.me; String v = c.newer(); if (v.isEmpty()) { c.getSystemService(NotificationManager.class).cancel("new", 3); return; }
        if (c.shown != null || c.prefs().getString("told_new", "").equals(v)) return; c.prefs().edit().putString("told_new", v).apply();
        c.getSystemService(NotificationManager.class).notify("new", 3, new Notification.Builder(c, "news").setSmallIcon(R.drawable.note).setColor(0xFF25C98B).setContentTitle(App.me.say(R.string.new_ver, v)).setContentText(App.me.say(R.string.new_tap)).setAutoCancel(true).setContentIntent(go(c, null, null)).build());
    }
    static void lost(Link l) { /* завдання лишаються на екрані з позначкою, що зв'язку немає */ }
    /** Порівнює черги: нове чекає на людину, запущене закінчилося, зникле прибирає сповіщення. */
    static void tasks(Link l, JSONArray was) {
        NotificationManager n = App.me.getSystemService(NotificationManager.class); Map<String, JSONObject> old = new HashMap<>(); for (int i = 0; i < was.length(); i++) old.put(was.optJSONObject(i).optString("id"), was.optJSONObject(i));
        Set<String> seen = new HashSet<>(App.me.prefs().getStringSet("seen", new HashSet<>())), now = new HashSet<>(); String pre = tag(l, "");
        for (int i = 0; i < l.tasks.length(); i++) {
            JSONObject t = l.tasks.optJSONObject(i), o = old.remove(t.optString("id")); String id = t.optString("id"), st = t.optString("status"), k = tag(l, id) + "@" + t.optLong("time"); now.add(k);
            boolean here = App.me.shown != null && (App.me.shown.showing(l, id) || App.me.shown.listing());
            if (st.equals("not-run")) { if (!seen.contains(k) && !here) say(l, t, App.me.say(R.string.new_task), t.optString("about")); }
            else if (o != null && o.optString("status").equals("running") && !st.equals("running")) { if (!here) say(l, t, App.me.say(st.equals("ok") ? R.string.st_ok : st.equals("partial") ? R.string.st_partial : R.string.st_failed), ""); }
            else if (o != null && o.optString("status").equals("not-run")) n.cancel(tag(l, id), 2);
        }
        for (String id : old.keySet()) n.cancel(tag(l, id), 2);
        Set<String> all = new HashSet<>(now); for (String s : seen) if (!s.startsWith(pre)) all.add(s); if (!all.equals(seen)) App.me.prefs().edit().putStringSet("seen", all).apply();
    }
}
