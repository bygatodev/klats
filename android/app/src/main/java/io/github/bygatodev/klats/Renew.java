package io.github.bygatodev.klats;

import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.*;
import android.os.Build;
import android.util.Base64;
import org.json.JSONException;
import org.json.JSONObject;
import java.io.*;
import java.security.MessageDigest;

/** Оновлення застосунку. Файл завантажує й перевіряє комп'ютер, телефон перевіряє його ще раз, а встановлює Android, коли людина погодиться. */
final class Renew {
    /** Застосунок менший за мегабайт, більше за це не беремо. */
    private static final int MOST = 16 * 1024 * 1024;
    /** Порожньо: нічого не відбувається; load: вантажить комп'ютер; get: передає сюди; check: перевіряємо; wait: чекаємо на згоду у вікні Android; bad: не вийшло. */
    private String st = "", why = "", version = "", sha = ""; private int part, have; private byte[] data; private Link from, failed; private Intent ask;

    synchronized String state() { return st; }
    synchronized String why() { return why; }
    synchronized int part() { return part; }
    synchronized boolean busy() { return st.equals("load") || st.equals("get") || st.equals("check"); }
    /** Комп'ютер, який може передати цю версію; null, якщо такого зараз немає. Після невдачі спершу пробуємо інший. */
    synchronized Link giver(String v) { Link r = null; for (Link l : App.me.links) if (l.on && l.gives && App.number(v) >= 0 && Math.max(App.number(l.pc.optString("v")), App.number(l.pc.optString("new"))) >= App.number(v)) { if (l != failed) return l; r = l; } return r; }
    synchronized void start(Link l) {
        if (busy()) return; from = l; if (!l.on) { bad("far"); return; } clear("load", "");
        try { l.post(new JSONObject().put("t", "app").put("have", App.me.mine())); } catch (JSONException e) { throw new IllegalStateException(e); } App.me.changed();
    }
    private void clear(String s, String w) { st = s; why = w; part = have = 0; data = null; version = sha = ""; ask = null; }
    private void bad(String w) { failed = from; clear("bad", w); App.me.changed(); }
    /** Зв'язок обірвався посеред передачі: наступна спроба починається спочатку. */
    synchronized void lost(Link l) { if (l == from && (st.equals("load") || st.equals("get"))) bad("far"); }
    /** Відповідь комп'ютера. Приймаємо лише те, про що самі щойно просили. */
    synchronized void heard(Link l, JSONObject v) throws JSONException {
        if (l != from || !st.equals("load") && !st.equals("get")) return;
        switch (v.optString("st")) {
            case "load": if (st.equals("load")) { part = Math.max(0, Math.min(100, v.optInt("p"))); App.me.changed(); } break;
            case "start":
                if (!st.equals("load")) return; int n = v.optInt("size"); version = v.optString("v"); sha = v.optString("sha");
                if (App.number(version) <= App.number(App.me.mine())) { bad("latest"); return; } if (n < 1 || n > MOST) { bad("file"); return; } data = new byte[n]; have = part = 0; st = "get"; next(); break;
            case "part":
                if (!st.equals("get") || v.optInt("at", -1) != have) return; byte[] b; try { b = Base64.decode(v.optString("data"), Base64.NO_WRAP); } catch (IllegalArgumentException e) { bad("file"); return; }
                if (b.length == 0 || b.length > data.length - have) { bad("file"); return; } System.arraycopy(b, 0, data, have, b.length); have += b.length; part = (int) (have * 100L / data.length);
                if (have < data.length) { next(); break; } st = "check"; App.me.changed(); byte[] all = data; String want = version, sum = sha; data = null; new Thread(() -> put(all, want, sum), "klats-new").start(); break;
            case "no": bad(v.optString("why")); break;
            default: break;
        }
    }
    private void next() throws JSONException { from.post(new JSONObject().put("t", "app").put("at", have)); App.me.changed(); }

    /** Перевіряє файл і передає його Android. */
    private void put(byte[] b, String v, String sum) { String w; try { w = check(b, v, sum); if (w.isEmpty()) hand(b); } catch (IOException | PackageManager.NameNotFoundException | RuntimeException e) { w = "put"; } if (!w.isEmpty()) synchronized (this) { bad(w); } }
    /** Той самий застосунок, той самий автор і новіша версія. Android звірить це ще раз, але тут можна пояснити, що не так.
     * GET_SIGNATURES потрібен для Android 10: без нього сертифіката файла система не читає. Порівнюємо не його, а signingInfo. */
    @SuppressWarnings("deprecation") @android.annotation.SuppressLint("PackageManagerGetSignatures") private static String check(byte[] b, String v, String sum) throws IOException, PackageManager.NameNotFoundException {
        if (!Keys.hex(Keys.sha(b)).equals(sum)) return "file"; Context c = App.me; PackageManager m = c.getPackageManager(); File f = File.createTempFile("new", ".apk", c.getCacheDir());
        try {
            try (FileOutputStream o = new FileOutputStream(f)) { o.write(b); } PackageInfo p = m.getPackageArchiveInfo(f.getPath(), PackageManager.GET_SIGNING_CERTIFICATES | PackageManager.GET_SIGNATURES), me = m.getPackageInfo(c.getPackageName(), PackageManager.GET_SIGNING_CERTIFICATES);
            if (p == null) return "file"; if (!c.getPackageName().equals(p.packageName)) return "sign"; SigningInfo x = p.signingInfo, y = me.signingInfo;
            if (x == null || y == null || x.hasMultipleSigners() || y.hasMultipleSigners() || x.getApkContentsSigners().length != 1 || y.getApkContentsSigners().length != 1 || !MessageDigest.isEqual(x.getApkContentsSigners()[0].toByteArray(), y.getApkContentsSigners()[0].toByteArray())) return "sign";
            return p.getLongVersionCode() > me.getLongVersionCode() && v.equals(p.versionName) ? "" : "latest";
        } finally { if (!f.delete()) f.deleteOnExit(); }
    }
    private static void hand(byte[] b) throws IOException {
        Context c = App.me; PackageInstaller i = c.getPackageManager().getPackageInstaller(); for (PackageInstaller.SessionInfo s : i.getMySessions()) try { i.abandonSession(s.getSessionId()); } catch (SecurityException e) { /* уже завершено */ }
        PackageInstaller.SessionParams p = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL); p.setAppPackageName(c.getPackageName()); p.setSize(b.length);
        // Навіть якщо система могла б оновити мовчки, вирішує людина.
        if (Build.VERSION.SDK_INT >= 31) p.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_REQUIRED);
        int id = i.createSession(p); try (PackageInstaller.Session s = i.openSession(id)) {
            try (OutputStream o = s.openWrite("klats.apk", 0, b.length)) { o.write(b); s.fsync(o); }
            s.commit(PendingIntent.getBroadcast(c, id, new Intent(c, Said.class).setAction("said"), PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0)).getIntentSender());
        } catch (IOException | RuntimeException e) { try { i.abandonSession(id); } catch (SecurityException x) { /* уже завершено */ } throw e; }
    }
    /** Вікно Android з питанням про встановлення. Показуємо, лише коли наш застосунок на екрані. */
    synchronized void show(Main m) { if (st.equals("wait") && ask != null) try { m.startActivity(ask); } catch (android.content.ActivityNotFoundException | SecurityException e) { bad("put"); } }

    /** Відповідь системи на встановлення. Не exported: надіслати її може лише сама система через наш PendingIntent. */
    public static final class Said extends BroadcastReceiver {
        @Override public void onReceive(Context c, Intent i) { App.me.renew.said(i); }
    }
    @SuppressWarnings("deprecation") private synchronized void said(Intent i) {
        int s = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        switch (s) {
            case PackageInstaller.STATUS_PENDING_USER_ACTION: Intent a = i.getParcelableExtra(Intent.EXTRA_INTENT); if (a == null) { bad("put"); return; } clear("wait", ""); ask = a; if (App.me.shown != null) show(App.me.shown); break;
            case PackageInstaller.STATUS_SUCCESS: case PackageInstaller.STATUS_FAILURE_ABORTED: clear("", ""); break;
            case PackageInstaller.STATUS_FAILURE_CONFLICT: case PackageInstaller.STATUS_FAILURE_INVALID: bad("sign"); break;
            case PackageInstaller.STATUS_FAILURE_STORAGE: bad("room"); break;
            default: bad("put"); break;
        }
        App.me.changed();
    }
}
