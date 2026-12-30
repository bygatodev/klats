package io.github.bygatodev.klats;

import android.os.Build;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.security.*;
import java.security.cert.CertificateException;
import java.security.cert.X509Certificate;
import java.util.*;
import java.util.concurrent.*;
import javax.net.ssl.*;

/** Пряме з'єднання з одним комп'ютером. Комп'ютер упізнається за відбитком його ключа, а не за адресою. */
final class Link {
    static final int MOST = 8 * 1024 * 1024;
    /** n назва, p порт, f відбиток, a адреси, x адреса, яку додала людина. */
    final JSONObject pc;
    private final String token;
    private volatile boolean alive = true, paired, resting;
    /** Чи вміє цей комп'ютер передати оновлення застосунку: старіші за 0.11.3 не вміють. */
    volatile boolean gives;
    volatile boolean on; volatile String trouble = "", nonce = "";
    volatile JSONArray tasks = new JSONArray(); volatile JSONObject task; volatile String open = "";
    private long count; private volatile OutputStream out; private volatile SSLSocket sock;
    private final Object nap = new Object(); private boolean poked;
    private final ExecutorService send = Executors.newSingleThreadExecutor();
    interface Done { void done(boolean ok, String why); }
    private final Map<Integer, Done> wait = new ConcurrentHashMap<>(); private int next;

    Link(JSONObject pc, String token) { this.pc = pc; this.token = token; paired = token == null; resting = paired && !App.me.back(); Thread t = new Thread(this::run, "klats"); t.setDaemon(true); t.start(); }
    boolean pairing() { return !paired; }
    /** Назва, яку дала людина, або назва комп'ютера. Двоє однакових відрізняються адресою. */
    String name() { String s = plain(); for (Link l : App.me.links) if (l != this && l.plain().equals(s) && !pc.optString("last").isEmpty()) return s + " (" + pc.optString("last") + ")"; return s; }
    private String plain() { return pc.optString("nick").isEmpty() ? pc.optString("n", "Klats") : pc.optString("nick"); }
    int waits() { int n = 0; for (int i = 0; i < tasks.length(); i++) if (tasks.optJSONObject(i).optString("status").equals("not-run")) n++; return n; }
    void close() { alive = false; poke(); SSLSocket s = sock; if (s != null) new Thread(() -> quiet(s)).start(); send.shutdown(); }
    /** Мережа змінилася або людина відкрила вікно: пробуємо одразу. */
    void poke() { synchronized (nap) { poked = true; nap.notifyAll(); } }
    /** Фон вимкнено, а вікно закрите: з'єднання рветься, потік спить без жодного будильника. */
    void rest(boolean on) { if (resting == on) return; resting = on; if (on) { SSLSocket s = sock; if (s != null) new Thread(() -> quiet(s)).start(); } else poke(); }
    static void quiet(Closeable c) { try { if (c != null) c.close(); } catch (IOException e) { /* уже закрито */ } }

    private void run() {
        int[] rest = {2, 4, 8, 15, 30, 60}; int n = 0;
        while (alive) {
            synchronized (nap) { while (resting && alive) { n = 0; if (!"unknown".equals(trouble)) trouble = ""; try { nap.wait(); } catch (InterruptedException e) { return; } } }
            long t = System.currentTimeMillis();
            try { SSLSocket s = connect(); if (s != null) { sock = s; if (resting || !alive) continue; talk(s); } else if (trouble.isEmpty()) trouble = "far"; }
            catch (Refused e) { trouble = e.getMessage(); if (!paired) alive = false; }
            catch (Exception e) { if (!"unknown".equals(trouble)) trouble = "far"; }
            finally { boolean was = on; on = gives = false; App.me.renew.lost(this); task = null; quiet(sock); sock = null; out = null; for (Integer k : new ArrayList<>(wait.keySet())) { Done d = wait.remove(k); if (d != null) App.me.main.post(() -> d.done(false, "far")); } if (was) App.me.main.post(() -> Keep.lost(this)); }
            App.me.changed(); if (!alive) break;
            if (System.currentTimeMillis() - t > 20_000) n = 0;
            synchronized (nap) { if (!poked) try { nap.wait(rest[Math.min(n, rest.length - 1)] * 1000L); } catch (InterruptedException e) { return; } if (poked) n = 0; else n++; poked = false; }
        }
    }
    private static final class Refused extends IOException { Refused(String s) { super(s); } }
    private SSLSocket connect() {
        LinkedHashSet<String> v = new LinkedHashSet<>(); int port = pc.optInt("p", 53351);
        if (!pc.optString("last").isEmpty()) v.add(pc.optString("last")); JSONArray a = pc.optJSONArray("a"); if (a != null) for (int i = 0; i < a.length(); i++) v.add(a.optString(i)); if (!pc.optString("x").isEmpty()) v.add(pc.optString("x"));
        for (String h : v) { SSLSocket s = dial(h, port, 1800); if (s != null) return s; }
        InetSocketAddress f = find(port); return f == null ? null : dial(f.getAddress().getHostAddress(), f.getPort(), 2500);
    }
    private SSLSocket dial(String host, int port, int ms) {
        Socket raw = new Socket(); if (!alive || resting) return null;
        try {
            raw.connect(new InetSocketAddress(host, port), ms); raw.setTcpNoDelay(true); raw.setSoTimeout(10_000);
            SSLContext c = SSLContext.getInstance("TLSv1.3"); c.init(new KeyManager[]{new Mine()}, new TrustManager[]{new Known(Keys.url(pc.optString("f")))}, null);
            SSLSocket s = (SSLSocket) c.getSocketFactory().createSocket(raw, "klats", port, true); s.setEnabledProtocols(new String[]{"TLSv1.3"}); s.startHandshake(); pc.put("last", host); pc.put("p", port); return s;
        } catch (Exception e) { quiet(raw); return null; }
    }
    /** Лише той, чий відбиток показав QR-код: суворіше за звичайну перевірку сертифіката, а не м'якше. */
    @android.annotation.SuppressLint("CustomX509TrustManager") private static final class Known implements X509TrustManager {
        private final byte[] f; Known(byte[] f) { this.f = f; }
        public void checkClientTrusted(X509Certificate[] c, String a) throws CertificateException { throw new CertificateException(); }
        public void checkServerTrusted(X509Certificate[] c, String a) throws CertificateException { if (f.length != 32 || c.length == 0 || !MessageDigest.isEqual(f, Keys.sha(c[0].getEncoded()))) throw new CertificateException("pin"); }
        public X509Certificate[] getAcceptedIssuers() { return new X509Certificate[0]; }
    }
    private static final class Mine extends X509ExtendedKeyManager {
        public String chooseClientAlias(String[] t, Principal[] i, Socket s) { return Keys.LINK; }
        public String chooseEngineClientAlias(String[] t, Principal[] i, SSLEngine e) { return Keys.LINK; }
        public String[] getClientAliases(String t, Principal[] i) { return new String[]{Keys.LINK}; }
        public X509Certificate[] getCertificateChain(String a) { try { return new X509Certificate[]{Keys.cert()}; } catch (Exception e) { return null; } }
        public PrivateKey getPrivateKey(String a) { try { return Keys.key(); } catch (Exception e) { return null; } }
        public String chooseServerAlias(String t, Principal[] i, Socket s) { return null; }
        public String[] getServerAliases(String t, Principal[] i) { return null; }
    }
    /** Адреса комп'ютера змінилася: питаємо всіх у мережі так, що зрозуміє лише він. */
    private InetSocketAddress find(int port) {
        try (DatagramSocket u = new DatagramSocket()) {
            u.setBroadcast(true); u.setSoTimeout(700); byte[] n = new byte[16]; new SecureRandom().nextBytes(n); byte[] f = Keys.url(pc.optString("f"));
            byte[] ask = join("KLATSF01".getBytes(StandardCharsets.US_ASCII), n, Arrays.copyOf(Keys.sha("klats-find".getBytes(StandardCharsets.US_ASCII), f, n), 16)), want = join("KLATSR01".getBytes(StandardCharsets.US_ASCII), Arrays.copyOf(Keys.sha("klats-here".getBytes(StandardCharsets.US_ASCII), f, n), 16));
            Set<InetAddress> to = new LinkedHashSet<>(); to.add(InetAddress.getByName("255.255.255.255"));
            for (NetworkInterface i : Collections.list(NetworkInterface.getNetworkInterfaces())) if (i.isUp() && !i.isLoopback()) for (InterfaceAddress a : i.getInterfaceAddresses()) if (a.getBroadcast() != null) to.add(a.getBroadcast());
            for (int k = 0; k < 3 && alive && !resting; k++) { for (InetAddress a : to) try { u.send(new DatagramPacket(ask, ask.length, a, port)); } catch (IOException e) { /* інша мережа */ }
                try { byte[] b = new byte[64]; DatagramPacket p = new DatagramPacket(b, b.length); u.receive(p); if (p.getLength() == 26 && Arrays.equals(Arrays.copyOf(b, 24), want)) return new InetSocketAddress(p.getAddress(), (b[24] & 255) << 8 | b[25] & 255); } catch (SocketTimeoutException e) { /* ще раз */ } }
        } catch (IOException | IllegalArgumentException e) { /* немає мережі */ }
        return null;
    }
    static byte[] join(byte[]... v) { ByteArrayOutputStream o = new ByteArrayOutputStream(); for (byte[] b : v) o.write(b, 0, b.length); return o.toByteArray(); }

    private void talk(SSLSocket s) throws Exception {
        DataInputStream in = new DataInputStream(new BufferedInputStream(s.getInputStream())); out = s.getOutputStream();
        JSONObject hi = new JSONObject().put("hi", 1); if (!paired) hi.put("pair", token).put("name", Build.MANUFACTURER.equalsIgnoreCase("google") ? Build.MODEL : Build.MANUFACTURER + " " + Build.MODEL).put("key", Keys.open()); write(hi);
        while (alive) {
            int n = in.readInt(); if (n < 0 || n > MOST) throw new IOException("big"); byte[] b = new byte[n]; in.readFully(b); JSONObject v = new JSONObject(new String(b, StandardCharsets.UTF_8));
            switch (v.optString("t")) {
                case "no": throw new Refused(v.optString("why"));
                case "hello":
                    s.setSoTimeout(130_000); nonce = v.getString("nonce"); count = 0; pc.put("n", v.optString("pc")); pc.put("a", v.optJSONArray("addrs")); pc.put("p", v.optInt("port", pc.optInt("p"))); pc.put("v", v.optString("version")); pc.remove("new"); gives = v.optBoolean("app"); paired = true; on = true; trouble = ""; App.me.save(); App.me.changed(); App.me.main.post(Keep::fresh);
                    if (!open.isEmpty()) write(new JSONObject().put("t", "open").put("id", open)); break;
                case "tasks": JSONArray was = tasks; tasks = v.getJSONArray("tasks"); App.me.main.post(() -> Keep.tasks(this, was)); App.me.changed(); break;
                case "new": pc.put("new", v.optString("v")); App.me.save(); App.me.main.post(Keep::fresh); App.me.changed(); break;
                case "task": if (v.optString("id").equals(open)) { task = v; App.me.changed(); } break;
                case "gone": if (v.optString("id").equals(open)) { task = v; App.me.changed(); } break;
                case "app": App.me.renew.heard(this, v); break;
                case "ping": post(new JSONObject().put("t", "pong")); break;
                case "ack": Done d = wait.remove(v.optInt("n", -1)); if (d != null) App.me.main.post(() -> d.done(v.optBoolean("ok"), v.optString("why"))); break;
                default: break;
            }
        }
    }
    private void write(JSONObject v) throws IOException { byte[] b = v.toString().getBytes(StandardCharsets.UTF_8); OutputStream o = out; if (o == null) throw new IOException("closed"); byte[] h = {(byte) (b.length >> 24), (byte) (b.length >> 16), (byte) (b.length >> 8), (byte) b.length}; synchronized (this) { o.write(join(h, b)); o.flush(); } }
    void post(JSONObject v) { try { send.execute(() -> { try { write(v); } catch (IOException e) { SSLSocket s = sock; quiet(s); } }); } catch (RejectedExecutionException e) { /* пару прибрано */ } }
    void look(String id) { open = id; task = null; if (on) try { post(new JSONObject().put("t", "open").put("id", id)); } catch (JSONException e) { throw new IllegalStateException(e); } }
    void ask(JSONObject v, Done d) { int n = ++next; try { v.put("n", n); } catch (JSONException e) { throw new IllegalStateException(e); } if (!on) { d.done(false, "far"); return; } wait.put(n, d); post(v); }
    /** Дія, яку підписує ключ підтвердження. Перед викликом людина щойно приклала палець. */
    void act(JSONObject a, Done d) throws Exception { a.put("count", ++count); String s = a.toString(); ask(new JSONObject().put("t", a.getString("t")).put("act", s).put("sig", Keys.sign("klats-act\n" + nonce + "\n" + s)), d); }
}
