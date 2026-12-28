package io.github.bygatodev.klats;

import android.app.Application;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.content.SharedPreferences;
import android.os.Handler;
import android.os.Looper;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;
import java.util.ArrayList;
import java.util.List;

/** Спільний стан: комп'ютери, з якими є пара, і зв'язок із ними. */
public final class App extends Application {
    static App me;
    final List<Link> links = new ArrayList<>();
    final Handler main = new Handler(Looper.getMainLooper());
    /** Відкрите вікно, якщо воно на екрані. */
    Main shown;

    @Override public void onCreate() {
        super.onCreate(); me = this;
        NotificationManager n = getSystemService(NotificationManager.class);
        NotificationChannel a = new NotificationChannel("tasks", getString(R.string.ch_tasks), NotificationManager.IMPORTANCE_HIGH), b = new NotificationChannel("link", getString(R.string.ch_link), NotificationManager.IMPORTANCE_MIN);
        a.setLockscreenVisibility(android.app.Notification.VISIBILITY_PRIVATE); b.setShowBadge(false); n.createNotificationChannel(a); n.createNotificationChannel(b);
        for (JSONObject o : pcs()) links.add(new Link(o, null));
    }
    SharedPreferences prefs() { return getSharedPreferences("klats", MODE_PRIVATE); }
    List<JSONObject> pcs() {
        List<JSONObject> v = new ArrayList<>();
        try { JSONArray a = new JSONArray(prefs().getString("pcs", "[]")); for (int i = 0; i < a.length(); i++) v.add(a.getJSONObject(i)); } catch (JSONException e) { /* порожній список */ }
        return v;
    }
    synchronized void save() { JSONArray a = new JSONArray(); for (Link l : links) if (!l.pairing()) a.put(l.pc); prefs().edit().putString("pcs", a.toString()).apply(); }
    /** Нова пара з тим самим комп'ютером замінює стару. */
    Link add(JSONObject pc, String token) { for (Link l : new ArrayList<>(links)) if (l.pc.optString("f").equals(pc.optString("f"))) { l.close(); links.remove(l); } Link l = new Link(pc, token); links.add(l); Keep.start(this); return l; }
    void drop(Link l) { l.close(); links.remove(l); save(); if (links.isEmpty()) stopService(new android.content.Intent(this, Keep.class)); changed(); }
    void changed() { main.post(() -> { if (shown != null) shown.refresh(); Keep.note(this); }); }
}
