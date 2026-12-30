package io.github.bygatodev.klats;

import android.app.Activity;
import android.app.Application;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.content.Context;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Спільний стан: комп'ютери, з якими є пара, і зв'язок із ними. */
public final class App extends Application {
    static App me;
    final List<Link> links = new java.util.concurrent.CopyOnWriteArrayList<>();
    final Handler main = new Handler(Looper.getMainLooper());
    /** Відкрите вікно, якщо воно на екрані. */
    Main shown;

    /** Мова, яку вибрала людина; порожньо означає мову системи: з українською або російською буде українська, з рештою англійська. */
    static Context tongue(Context c) {
        String l = c.getSharedPreferences("klats", MODE_PRIVATE).getString("lang", ""); if (l.isEmpty() && android.content.res.Resources.getSystem().getConfiguration().getLocales().get(0).getLanguage().equals("ru")) l = "uk"; if (l.isEmpty()) return c;
        Configuration f = new Configuration(c.getResources().getConfiguration()); f.setLocale(Locale.forLanguageTag(l)); return c.createConfigurationContext(f);
    }
    /** Тексти сповіщень: сам застосунок живе довше за зміну мови. */
    private Context said;
    String say(int id, Object... v) { if (said == null) said = tongue(this); return said.getString(id, v); }
    void speak(String l) { prefs().edit().putString("lang", l).commit(); said = null; channels(); changed(); }
    @Override public void onConfigurationChanged(Configuration c) { super.onConfigurationChanged(c); said = null; channels(); }

    private void channels() {
        NotificationManager n = getSystemService(NotificationManager.class);
        NotificationChannel a = new NotificationChannel("tasks", say(R.string.ch_tasks), NotificationManager.IMPORTANCE_HIGH), b = new NotificationChannel("link", say(R.string.ch_link), NotificationManager.IMPORTANCE_MIN);
        a.setLockscreenVisibility(android.app.Notification.VISIBILITY_PRIVATE); b.setShowBadge(false); n.createNotificationChannel(a); n.createNotificationChannel(b); n.createNotificationChannel(new NotificationChannel("news", say(R.string.ch_news), NotificationManager.IMPORTANCE_LOW));
    }
    @Override public void onCreate() {
        super.onCreate(); me = this; channels();
        for (JSONObject o : pcs()) links.add(new Link(o, null));
        registerActivityLifecycleCallbacks(new ActivityLifecycleCallbacks() {
            @Override public void onActivityStarted(Activity a) { up++; main.removeCallbacks(sleep); for (Link l : links) l.rest(false); }
            // Невеликий запас: поворот екрана або вікно з PIN-кодом зв'язку не рвуть.
            @Override public void onActivityStopped(Activity a) { up--; if (up == 0 && !back()) main.postDelayed(sleep, asking ? 120_000 : 5_000); }
            @Override public void onActivityCreated(Activity a, Bundle b) { }
            @Override public void onActivityResumed(Activity a) { }
            @Override public void onActivityPaused(Activity a) { }
            @Override public void onActivitySaveInstanceState(Activity a, Bundle b) { }
            @Override public void onActivityDestroyed(Activity a) { }
        });
    }
    private int up; boolean asking;
    /** Вікно закрите, а фон вимкнено: жодного з'єднання й жодного старого сповіщення. */
    private void doze() { for (Link l : links) l.rest(true); getSystemService(NotificationManager.class).cancelAll(); }
    private final Runnable sleep = () -> { if (up == 0 && !back()) doze(); };
    /** Чи тримати зв'язок, коли вікно закрите. */
    boolean back() { return prefs().getBoolean("back", true); }
    void back(boolean on) { prefs().edit().putBoolean("back", on).apply(); if (on) { main.removeCallbacks(sleep); if (!links.isEmpty()) Keep.start(this); } else { Keep.end(); if (up == 0) sleep.run(); } changed(); }
    /** Кнопка «Вимкнути»: одразу, поки вікно ще закривається. */
    void quit() { back(false); doze(); }
    static final String PAGE = "https://github.com/bygatodev/klats/releases/latest";
    static final Pattern VERSION = Pattern.compile("(\\d{1,4})\\.(\\d{1,4})\\.(\\d{1,4})");
    /** Номер версії або -1, якщо це не версія: рядок приходить з комп'ютера й далі йде на екран. */
    static long number(String s) { Matcher m = VERSION.matcher(s); return m.matches() ? (Long.parseLong(m.group(1)) * 10_000 + Long.parseLong(m.group(2))) * 10_000 + Long.parseLong(m.group(3)) : -1; }
    /** Власна версія, без позначки пробної збірки. */
    String mine() { try { return getPackageManager().getPackageInfo(getPackageName(), 0).versionName.replaceFirst("-.*", ""); } catch (PackageManager.NameNotFoundException e) { return ""; } }
    final Renew renew = new Renew();
    /** Новіша версія, про яку знає котрийсь із комп'ютерів; порожньо, якщо ця найновіша. */
    String newer() {
        String best = ""; long top = number(mine()); for (Link l : links) for (String s : new String[]{l.pc.optString("v"), l.pc.optString("new")}) if (number(s) > top) { top = number(s); best = s; } return best;
    }
    SharedPreferences prefs() { return getSharedPreferences("klats", MODE_PRIVATE); }
    List<JSONObject> pcs() {
        List<JSONObject> v = new ArrayList<>();
        try { JSONArray a = new JSONArray(prefs().getString("pcs", "[]")); for (int i = 0; i < a.length(); i++) v.add(a.getJSONObject(i)); } catch (JSONException e) { /* порожній список */ }
        return v;
    }
    synchronized void save() { JSONArray a = new JSONArray(); for (Link l : links) if (!l.pairing()) a.put(l.pc); prefs().edit().putString("pcs", a.toString()).apply(); }
    /** Нова пара з тим самим комп'ютером замінює стару. */
    Link add(JSONObject pc, String token) { for (Link l : links) if (l.pc.optString("f").equals(pc.optString("f"))) { try { pc.put("nick", l.pc.optString("nick")).put("x", l.pc.optString("x")); } catch (JSONException e) { /* рядки кладуться завжди */ } l.close(); links.remove(l); } Link l = new Link(pc, token); links.add(l); Keep.start(this); return l; }
    void drop(Link l) { l.close(); links.remove(l); save(); if (links.isEmpty()) stopService(new android.content.Intent(this, Keep.class)); changed(); }
    void changed() { main.post(() -> { if (shown != null) shown.refresh(); Keep.note(this); }); }
}
