package io.github.bygatodev.klats;

import android.app.*;
import android.app.KeyguardManager;
import android.annotation.SuppressLint;
import android.content.*;
import android.content.pm.PackageManager;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.Insets;
import android.graphics.Typeface;
import android.graphics.drawable.*;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.net.Uri;
import android.os.*;
import android.provider.Settings;
import android.security.keystore.UserNotAuthenticatedException;
import android.text.InputFilter;
import android.text.InputType;
import android.text.TextUtils;
import android.view.*;
import android.widget.*;
import org.json.*;
import java.nio.charset.StandardCharsets;
import java.util.*;

/** Одне вікно: список завдань, завдання з кодом, пара з комп'ютером, налаштування. */
public final class Main extends Activity {
    static final int BG = 0xFF17181A, PANEL = 0xFF212326, SOFT = 0xFF33363B, EDGE = 0xFF6B6F77, TEXT = 0xFFF3F4F5, DIM = 0xFFB0B4BB, BLUE = 0xFF5AA2F5, GREEN = 0xFF25C98B, RED = 0xFFFF7A85, GOLD = 0xFFF5A65B, CODE = 0xFF101113;
    private LinearLayout page, bottom, top; private ImageButton home; private ScrollView scroll; private TextView title; private ImageButton gear, power; private String screen = "list";
    private Link link; private String id = "", body = ""; private JSONObject view; private boolean warned, typing; private long fresh; private int asked = -2;
    private final Map<String, EditText> fields = new HashMap<>(); private final Map<String, String> picks = new HashMap<>(); private final List<LinearLayout> spots = new ArrayList<>(); private LinearLayout head; private final List<Card> cards = new ArrayList<>(); private final Map<Integer, Boolean> wish = new HashMap<>(); private final Set<Integer> unfold = new HashSet<>(); private final Map<Integer, String> drawn = new HashMap<>();

    @Override protected void attachBaseContext(Context c) { super.attachBaseContext(App.tongue(c)); }
    /** Мова: система, українська, англійська, як у Клаці на комп'ютері. */
    private void tongues() {
        say(page, getString(R.string.lang), 14, DIM, 18); LinearLayout r = row(); String now = App.me.prefs().getString("lang", ""); String[][] v = {{"", getString(R.string.lang_sys)}, {"uk", "Українська"}, {"en", "English"}};
        for (String[] l : v) { Button b = btn(l[1], now.equals(l[0]) ? 1 : 2, () -> { if (!now.equals(l[0])) { App.me.speak(l[0]); recreate(); } }); b.setSingleLine(true); b.setPadding(dp(4), dp(12), dp(4), dp(12)); b.setTextSize(14); LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, -2, 1); if (l != v[0]) p.leftMargin = dp(8); r.addView(b, p); }
        add(page, r, 8);
    }
    @Override protected void onSaveInstanceState(Bundle b) { super.onSaveInstanceState(b); b.putString("screen", screen.equals("settings") ? "settings" : "list"); }
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b); if (Build.VERSION.SDK_INT >= 31) getWindow().setHideOverlayWindows(true);
        LinearLayout root = col(); root.setBackgroundColor(BG); LinearLayout bar = row(); bar.setPadding(dp(4), dp(4), dp(4), 0); home = new ImageButton(this); home.setImageResource(R.drawable.back); home.setBackground(null); home.setDefaultFocusHighlightEnabled(false); home.setContentDescription(getString(R.string.back)); home.setPadding(dp(12), dp(12), dp(12), dp(12)); home.setOnClickListener(v -> back()); bar.addView(home, dp(48), dp(48)); title = text("", 19, TEXT, true); title.setPadding(dp(8), 0, 0, 0); bar.addView(title, new LinearLayout.LayoutParams(0, -2, 1));
        power = new ImageButton(this); power.setImageResource(R.drawable.power); power.setBackground(null); power.setDefaultFocusHighlightEnabled(false); power.setContentDescription(getString(R.string.off)); power.setPadding(dp(12), dp(12), dp(12), dp(12)); power.setOnClickListener(v -> off()); bar.addView(power, dp(48), dp(48));
        gear = new ImageButton(this); gear.setImageResource(R.drawable.gear); gear.setBackground(null); gear.setDefaultFocusHighlightEnabled(false); gear.setContentDescription(getString(R.string.settings)); gear.setPadding(dp(12), dp(12), dp(12), dp(12)); gear.setOnClickListener(v -> go("settings")); bar.addView(gear, dp(48), dp(48)); root.addView(bar); top = col(); top.setPadding(dp(12), 0, dp(12), dp(8)); root.addView(top);
        scroll = new ScrollView(this); scroll.setFillViewport(false); scroll.setClipToPadding(false); page = col(); page.setFocusableInTouchMode(true); page.setDescendantFocusability(ViewGroup.FOCUS_BEFORE_DESCENDANTS); page.setDefaultFocusHighlightEnabled(false); page.setPadding(dp(12), dp(2), dp(12), dp(12)); scroll.addView(page); root.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1)); bottom = col(); bottom.setPadding(dp(12), dp(7), dp(12), dp(9)); root.addView(bottom); setContentView(root);
        root.setOnApplyWindowInsetsListener((v, i) -> { if (Build.VERSION.SDK_INT >= 30) { Insets s = i.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime()); v.setPadding(s.left, s.top, s.right, s.bottom); } else v.setPadding(i.getSystemWindowInsetLeft(), i.getSystemWindowInsetTop(), i.getSystemWindowInsetRight(), i.getSystemWindowInsetBottom()); return i; });
        if (Build.VERSION.SDK_INT >= 33) getOnBackInvokedDispatcher().registerOnBackInvokedCallback(0, this::back);
        if (!App.me.links.isEmpty()) Keep.start(this); if (b != null) screen = b.getString("screen", "list"); draw(); if (b == null) take(getIntent());
    }
    @Override protected void onNewIntent(Intent i) { super.onNewIntent(i); take(i); }
    private void take(Intent i) {
        if (i == null || (i.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) return;
        if (Intent.ACTION_VIEW.equals(i.getAction()) && i.getData() != null) { pair(i.getDataString()); return; }
        String pc = i.getStringExtra("pc"), t = i.getStringExtra("id"); if (pc != null && t != null) for (Link l : App.me.links) if (l.pc.optString("f").equals(pc)) { show(l, t); return; }
    }
    @Override protected void onResume() { super.onResume(); App.me.shown = this; Keep.poke(); if (!App.me.links.isEmpty()) Keep.start(this); refresh(); }
    @Override protected void onPause() { super.onPause(); App.me.shown = null; }
    @Override protected void onDestroy() { super.onDestroy(); if (isFinishing() && link != null) link.look(""); }
    @SuppressLint("GestureBackNavigation") @Override public void onBackPressed() { back(); }
    private void leave(Link l, String t) { if (showing(l, t)) back(); }
    private void back() { if (screen.equals("list")) moveTaskToBack(true); else { if (link != null) { link.look(""); link = null; id = ""; } go("list"); } }
    boolean listing() { return screen.equals("list"); }
    boolean showing(Link l, String t) { return screen.equals("task") && link == l && id.equals(t); }
    private void go(String s) { screen = s; hideKeys(); draw(); scroll.scrollTo(0, 0); }
    private void hideKeys() { View f = getCurrentFocus(); if (f != null) { getSystemService(android.view.inputmethod.InputMethodManager.class).hideSoftInputFromWindow(f.getWindowToken(), 0); f.clearFocus(); } }

    // ---- вигляд
    private int dp(float v) { return Math.round(v * getResources().getDisplayMetrics().density); }
    private LinearLayout col() { LinearLayout l = new LinearLayout(this); l.setOrientation(LinearLayout.VERTICAL); return l; }
    private LinearLayout row() { LinearLayout l = new LinearLayout(this); l.setGravity(Gravity.CENTER_VERTICAL); return l; }
    private GradientDrawable shape(int fill, int line, float r) { GradientDrawable g = new GradientDrawable(); g.setColor(fill); g.setCornerRadius(dp(r)); if (line != 0) g.setStroke(dp(1), line); return g; }
    /** Рядок у стилі черги на ПК: легкий відтінок стану й смужка зліва. Сіре лишається без смужки. */
    private Drawable strip(int c, boolean lit, int k) {
        if (!lit) return shape(PANEL, 0, 10); int m = Color.rgb((Color.red(PANEL) * (255 - k) + Color.red(c) * k) / 255, (Color.green(PANEL) * (255 - k) + Color.green(c) * k) / 255, (Color.blue(PANEL) * (255 - k) + Color.blue(c) * k) / 255);
        LayerDrawable l = new LayerDrawable(new Drawable[]{shape(m, 0, 10), shape(c, 0, 2)}); l.setLayerGravity(1, Gravity.START | Gravity.FILL_VERTICAL); l.setLayerWidth(1, dp(3)); l.setLayerInset(1, 0, dp(9), 0, dp(9)); return l;
    }
    private View dot(int c) { View d = new View(this); d.setBackground(shape(c, 0, 5)); LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(dp(9), dp(9)); p.rightMargin = dp(10); d.setLayoutParams(p); return d; }
    private TextView text(String s, float z, int c, boolean bold) { TextView t = new TextView(this); t.setText(s); t.setTextSize(z); t.setTextColor(c); t.setTypeface(getResources().getFont(bold ? R.font.ui_bold : R.font.ui)); t.setLineSpacing(0, 1.08f); return t; }
    private void add(LinearLayout to, View v, float top) { LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2); p.topMargin = dp(top); to.addView(v, p); }
    private void say(LinearLayout to, String s, float z, int c, float top) { if (s != null && !s.isEmpty()) add(to, text(s, z, c, false), top); }
    private LinearLayout card(LinearLayout to) { LinearLayout l = col(); l.setBackground(shape(PANEL, 0, 8)); l.setPadding(dp(11), dp(7), dp(11), dp(9)); add(to, l, 6); return l; }
    private Button btn(String s, int kind, Runnable r) {
        Button b = new Button(this, null, 0); b.setText(s); b.setAllCaps(false); b.setTextSize(15); b.setTypeface(getResources().getFont(R.font.ui_bold)); b.setGravity(Gravity.CENTER); b.setMinHeight(dp(48)); b.setPadding(dp(14), dp(8), dp(14), dp(8)); b.setClickable(true); b.setFocusable(true);
        int fill = kind == 0 ? 0xFFE9EBED : kind == 1 ? SOFT : kind == 3 ? 0xFF8E2F3A : Color.TRANSPARENT; b.setTextColor(kind == 0 ? BG : TEXT); b.setBackground(new RippleDrawable(ColorStateList.valueOf(0x33808890), shape(fill, kind == 2 ? EDGE : 0, 10), shape(Color.WHITE, 0, 10)));
        // Чуже вікно зверху не може підставити натискання.
        b.setFilterTouchesWhenObscured(true); b.setOnClickListener(v -> r.run()); return b;
    }
    private void pair2(LinearLayout to, Button a, Button b) { LinearLayout l = row(); LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, -2, 1); p.rightMargin = dp(8); l.addView(a, p); l.addView(b, new LinearLayout.LayoutParams(0, -2, 1)); add(to, l, 8); }
    private TextView chip(String s, int c) { TextView t = text(s, 11.5f, c, false); t.setSingleLine(true); t.setBackground(shape(SOFT, 0, 5)); t.setPadding(dp(6), dp(1), dp(6), dp(2)); return t; }
    private LinearLayout chips(LinearLayout to, Object... v) { LinearLayout l = new Flow(this, dp(6)); for (int i = 0; i < v.length; i += 2) if (v[i] != null && !((String) v[i]).isEmpty()) l.addView(chip((String) v[i], (Integer) v[i + 1])); if (l.getChildCount() > 0) add(to, l, 6); return l; }
    /** Рядок, який переносить те, що не вмістилося. */
    private static final class Flow extends LinearLayout {
        private final int gap; Flow(Context c, int g) { super(c); gap = g; }
        private int put(int w, boolean set) { int y = 0, i = 0, n = getChildCount(); while (i < n) { int x = 0, h = 0, j = i; while (j < n && (j == i || x + getChildAt(j).getMeasuredWidth() <= w)) { x += getChildAt(j).getMeasuredWidth() + gap; h = Math.max(h, getChildAt(j).getMeasuredHeight()); j++; } if (set) for (int k = i, l = 0; k < j; k++) { View v = getChildAt(k); int t = y + (h - v.getMeasuredHeight()) / 2; v.layout(l, t, l + v.getMeasuredWidth(), t + v.getMeasuredHeight()); l += v.getMeasuredWidth() + gap; } y += h + (j < n ? gap : 0); i = j; } return y; }
        @Override protected void onMeasure(int a, int b) { int w = MeasureSpec.getSize(a); for (int i = 0; i < getChildCount(); i++) getChildAt(i).measure(MeasureSpec.makeMeasureSpec(w, MeasureSpec.AT_MOST), MeasureSpec.UNSPECIFIED); setMeasuredDimension(w, put(w, false)); }
        @Override protected void onLayout(boolean c, int l, int t, int r, int b) { put(r - l, true); }
    }
    private EditText field(String hint, String v, boolean secret) { EditText e = new EditText(this); e.setHint(hint); e.setText(v); e.setTextColor(TEXT); e.setHintTextColor(0xFF868A92); e.setTextSize(15); e.setTypeface(getResources().getFont(R.font.ui)); e.setBackground(shape(CODE, EDGE, 10)); e.setPadding(dp(12), dp(11), dp(12), dp(11)); e.setInputType(secret ? InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD : InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS); if (secret) e.setSaveEnabled(false); return e; }
    /** Код і вивід: не переноситься, прокручується вбік. */
    private View mono(String s, int c, int most) { TextView t = plain(s, 11.5f, c); t.setBackground(shape(CODE, SOFT, 8)); t.setPadding(dp(9), dp(6), dp(9), dp(7)); return t; }
    private TextView plain(String s, float z, int c) { TextView t = text(s, z, c, false); t.setTypeface(getResources().getFont(R.font.mono)); t.setTextIsSelectable(true); t.setDefaultFocusHighlightEnabled(false); t.setLineSpacing(0, 1.05f); return t; }
    /** Вивід із рискою зліва, без рамки. Звичайний текст переноситься, таблиці прокручуються вбік. */
    private View output(String s, int most) {
        TextView t = plain(s, 12, 0xFFCDD1D6); t.setPadding(dp(9), dp(1), 0, dp(1)); View in = t; if (s.contains("   ")) { HorizontalScrollView h = new HorizontalScrollView(this); h.setDefaultFocusHighlightEnabled(false); h.setHorizontalScrollBarEnabled(false); h.addView(t); in = h; }
        FrameLayout f = new FrameLayout(this); View line = new View(this); line.setBackground(shape(EDGE, 0, 1)); final View body = in; if (s.length() >= 500 || s.split("\n", -1).length > 8) { ScrollView v = new ScrollView(this) { @Override protected void onMeasure(int a, int b) { super.onMeasure(a, MeasureSpec.makeMeasureSpec(most, MeasureSpec.AT_MOST)); } @Override public boolean onInterceptTouchEvent(MotionEvent e) { if (canScrollVertically(1) || canScrollVertically(-1)) getParent().requestDisallowInterceptTouchEvent(true); return super.onInterceptTouchEvent(e); } }; v.setDefaultFocusHighlightEnabled(false); v.addView(body, new FrameLayout.LayoutParams(-1, -2)); v.post(() -> v.fullScroll(View.FOCUS_DOWN)); in = v; }
        f.addView(in, new FrameLayout.LayoutParams(-1, -2)); f.addView(line, new FrameLayout.LayoutParams(dp(2), -1)); return f;
    }
    /** Смужка поступу. */
    private static final class Bar extends View { private final float part; private final android.graphics.Paint p = new android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG); private final int col; Bar(Context c, float part, int col) { super(c); this.part = part; this.col = col; }
        @Override protected void onMeasure(int a, int b) { setMeasuredDimension(MeasureSpec.getSize(a), Math.round(4 * getResources().getDisplayMetrics().density)); }
        @Override protected void onDraw(android.graphics.Canvas c) { float h = getHeight(), w = getWidth(); p.setColor(SOFT); c.drawRoundRect(0, 0, w, h, h / 2, h / 2, p); if (part > 0) { p.setColor(col); c.drawRoundRect(0, 0, Math.max(h, w * part), h, h / 2, h / 2, p); } } }
    private String ago(long t) { long m = (System.currentTimeMillis() / 1000 - t) / 60; return m < 1 ? "" : m < 60 ? getString(R.string.min, m) : m < 1440 ? getString(R.string.hour, m / 60) : getString(R.string.day, m / 1440); }
    private void toast(String s) { Toast.makeText(this, s, Toast.LENGTH_LONG).show(); }
    private int hue(String st) { switch (st) { case "ok": return GREEN; case "running": case "question": return BLUE; case "not-run": return TEXT; case "partial": case "stopped": case "declined": return GOLD; case "skipped": return DIM; default: return RED; } }
    private String word(String st) { switch (st) { case "ok": return getString(R.string.st_ok); case "running": return getString(R.string.st_running); case "question": return getString(R.string.st_question); case "not-run": return getString(R.string.st_new); case "partial": return getString(R.string.st_partial); case "stopped": return getString(R.string.st_stopped); case "timeout": return getString(R.string.st_timeout); case "skipped": return getString(R.string.st_skipped); case "declined": return getString(R.string.st_declined); default: return getString(R.string.st_failed); } }
    private String level(String l) { switch (l) { case "reads": return getString(R.string.lv_reads); case "files": return getString(R.string.lv_files); case "system": return getString(R.string.lv_system); default: return ""; } }
    private int levelHue(String l) { return l.equals("reads") ? GREEN : l.equals("files") ? GOLD : RED; }
    private String why(String s) { switch (s) { case "changed": return getString(R.string.w_changed); case "sign": case "key": return getString(R.string.w_sign); case "busy": return getString(R.string.w_busy); case "gone": return getString(R.string.w_gone); case "far": return getString(R.string.w_far); case "code": return getString(R.string.w_code); case "unknown": return getString(R.string.w_unknown); case "started": return getString(R.string.w_started); case "risk": return getString(R.string.w_risk); default: return s.isEmpty() ? getString(R.string.w_far) : s; } }

    // ---- екрани
    private void draw() { drawn.clear(); body = ""; spots.clear(); fields.clear(); picks.clear(); unfold.clear(); page.removeAllViews(); top.removeAllViews(); top.setVisibility(screen.equals("task") ? View.VISIBLE : View.GONE); power.setVisibility(View.GONE); home.setVisibility(screen.equals("list") ? View.GONE : View.VISIBLE); bottom.removeAllViews(); bottom.setVisibility(View.GONE); gear.setVisibility(screen.equals("list") ? View.VISIBLE : View.GONE); refresh(); }
    /** Повністю вимикає: зв'язок закрито, сповіщень немає, доки вікно не відкриють знову. */
    private void off() { ask(getString(R.string.off_q), getString(R.string.off_text)).setNegativeButton(R.string.no, null).setPositiveButton(R.string.off, (d, w) -> { if (link != null) { link.look(""); link = null; id = ""; } App.me.quit(); finishAndRemoveTask(); }).show(); }
    /** Нова версія. Її передає комп'ютер, а якщо він цього не вміє або не на зв'язку, лишається браузер. Ставить Android, лише за згодою людини. */
    private void newCard(boolean later) {
        String v = App.me.newer(); Renew r = App.me.renew; String st = r.state(); if (v.isEmpty() || later && st.isEmpty() && App.me.prefs().getString("later", "").equals(v)) return;
        LinearLayout c = card(page); c.addView(text(getString(R.string.new_ver, v), 15.5f, TEXT, true)); Runnable web = () -> open(App.PAGE + "/download/klats.apk"); Link l = r.giver(v);
        if (r.busy()) { say(c, st.equals("load") ? getString(R.string.new_load, r.part()) : st.equals("get") ? getString(R.string.new_part, r.part()) : getString(R.string.new_check), 13.5f, DIM, 3); add(c, new Bar(this, st.equals("check") ? 1 : r.part() / 100f, BLUE), 8); return; }
        if (st.equals("wait")) { say(c, getString(R.string.new_wait), 13.5f, DIM, 3); add(c, btn(getString(R.string.new_show), 0, () -> r.show(this)), 8); return; }
        if (st.equals("bad")) { say(c, whyNot(r.why()), 13.5f, GOLD, 3); if (l == null) add(c, btn(getString(R.string.new_web), 0, web), 8); else pair2(c, btn(getString(R.string.new_web), 2, web), btn(getString(R.string.again), 0, () -> renew(l))); return; }
        say(c, getString(l == null ? R.string.new_how : R.string.new_pc), 13.5f, DIM, 3); Button get = l == null ? btn(getString(R.string.new_get), 0, web) : btn(getString(R.string.new_put), 0, () -> renew(l));
        if (later) pair2(c, btn(getString(R.string.new_later), 2, () -> { App.me.prefs().edit().putString("later", v).apply(); refresh(); }), get); else pair2(c, btn(getString(R.string.new_what), 2, () -> open(App.PAGE)), get);
    }
    private String whyNot(String s) { switch (s) { case "far": return getString(R.string.n_far); case "net": return getString(R.string.n_net); case "release": return getString(R.string.n_release); case "sign": return getString(R.string.n_sign); case "latest": return getString(R.string.n_latest); case "room": return getString(R.string.n_room); case "put": return getString(R.string.n_put); default: return getString(R.string.n_file); } }
    /** Дозвіл ставити застосунки Android дає окремо. Питаємо до завантаження, щоб не качати дарма. */
    private void renew(Link l) {
        if (getPackageManager().canRequestPackageInstalls()) { App.me.renew.start(l); return; }
        ask(getString(R.string.new_allow), getString(R.string.new_allow_text)).setNegativeButton(R.string.no, null).setNeutralButton(R.string.new_web, (d, w) -> open(App.PAGE + "/download/klats.apk")).setPositiveButton(R.string.new_allow_go, (d, w) -> { try { startActivityForResult(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + getPackageName())), 3); } catch (ActivityNotFoundException e) { toast(getString(R.string.n_put)); } }).show();
    }
    private void open(String u) { try { startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(u))); } catch (ActivityNotFoundException e) { toast(getString(R.string.no_browser)); } }
    private void backCard() { if (App.me.back()) return; LinearLayout c = card(page); say(c, getString(R.string.back_off), 13.5f, DIM, 0); add(c, btn(getString(R.string.back_on), 1, () -> App.me.back(true)), 8); }
    /** Нові дані від комп'ютера. */
    void refresh() { switch (screen) { case "task": task(); break; case "settings": settings(); break; default: list(); } }
    private void list() {
        title.setText(R.string.app); title.setTextSize(21); title.setTextColor(TEXT); title.setPadding(dp(8), 0, 0, 0); page.removeAllViews(); List<Link> v = App.me.links; power.setVisibility(v.isEmpty() || !App.me.back() ? View.GONE : View.VISIBLE); if (v.isEmpty()) { welcome(); return; } int n = 0; newCard(true); backCard();
        // Спершу комп'ютери, де щось чекає на людину, далі решта на зв'язку, наприкінці ті, яких немає.
        v = new ArrayList<>(v); v.sort(Comparator.comparingInt(l -> l.on ? l.waits() > 0 ? 0 : 1 : 2)); boolean many = v.size() > 1;
        for (Link l : v) {
            LinearLayout r = row(); r.addView(dot(l.on ? GREEN : 0xFF868A92)); r.addView(text(l.name() + (l.on ? "" : ", " + (l.trouble.equals("unknown") ? getString(R.string.removed) : getString(R.string.looking))), many ? 15 : 14, many && l.on ? TEXT : DIM, many && l.on)); add(page, r, many ? 14 : 8);
            if (l.trouble.equals("unknown")) { add(page, btn(getString(R.string.forget), 1, () -> { App.me.drop(l); draw(); }), 8); continue; }
            for (int i = 0; i < l.tasks.length(); i++) {
                JSONObject t = l.tasks.optJSONObject(i); n++; String st = t.optString("status"); int hue = hue(st), all = t.optInt("steps"); LinearLayout c = col(); add(page, c, 6); c.setPadding(dp(14), dp(11), dp(14), dp(11)); c.setBackground(new RippleDrawable(ColorStateList.valueOf(0x33808890), strip(hue, true, 34), null)); c.setAlpha(l.on ? 1f : .55f); c.setOnClickListener(x -> show(l, t.optString("id")));
                LinearLayout h = row(); h.addView(dot(hue)); TextView name = text(t.optString("title"), 15.5f, TEXT, st.equals("not-run")); name.setSingleLine(true); name.setEllipsize(TextUtils.TruncateAt.END); h.addView(name, new LinearLayout.LayoutParams(0, -2, 1)); TextView when = text(ago(t.optLong("time")), 12.5f, 0xFF868A92, false); when.setPadding(dp(8), 0, 0, 0); h.addView(when); c.addView(h);
                List<String> sub = new ArrayList<>(); sub.add(word(st)); if (all > 1) sub.add(t.optBoolean("touched") ? getString(R.string.of, t.optInt("done"), all) : getString(R.string.steps, all)); String lv = level(t.optString("level")); if (!lv.isEmpty()) sub.add(lv); android.text.SpannableString ss = new android.text.SpannableString(String.join("  ·  ", sub)); if (!lv.isEmpty()) ss.setSpan(new android.text.style.ForegroundColorSpan(levelHue(t.optString("level"))), ss.length() - lv.length(), ss.length(), 0);
                TextView u = text("", 13, DIM, false); u.setText(ss); u.setPadding(dp(19), dp(3), 0, 0); c.addView(u);
            }
        }
        boolean on = false; for (Link l : v) on |= l.on; if (n == 0 && !on) say(page, getString(R.string.far_help), 13.5f, DIM, 10); if (n == 0 && on) { say(page, getString(R.string.empty), 15, DIM, 24); } if (asked != 1) { asked = 1; rights(); }
    }
    private void welcome() {
        say(page, getString(R.string.hello), 15, DIM, 8); LinearLayout c = card(page); say(c, getString(R.string.how), 15, TEXT, 0);
        if (!getSystemService(KeyguardManager.class).isDeviceSecure()) { say(page, getString(R.string.need_lock), 14, GOLD, 12); add(page, btn(getString(R.string.open_lock), 0, () -> startActivity(new Intent(Settings.ACTION_SECURITY_SETTINGS))), 10); return; }
        add(page, btn(getString(R.string.scan), 0, this::scan), 14); add(page, btn(getString(R.string.paste), 2, this::paste), 8);
    }
    private void rights() { if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission("android.permission.POST_NOTIFICATIONS") != PackageManager.PERMISSION_GRANTED && !App.me.prefs().getBoolean("told", false)) { App.me.prefs().edit().putBoolean("told", true).apply(); requestPermissions(new String[]{"android.permission.POST_NOTIFICATIONS"}, 2); } }
    private void scan() { if (checkSelfPermission("android.permission.CAMERA") == PackageManager.PERMISSION_GRANTED) startActivityForResult(new Intent(this, Scan.class), 1); else requestPermissions(new String[]{"android.permission.CAMERA"}, 1); }
    private void paste() { ClipData d = getSystemService(ClipboardManager.class).getPrimaryClip(); CharSequence s = d == null || d.getItemCount() == 0 ? null : d.getItemAt(0).getText(); if (s != null && s.toString().trim().startsWith("klats://pair?")) pair(s.toString().trim()); else toast(getString(R.string.no_paste)); }
    @Override public void onRequestPermissionsResult(int c, String[] p, int[] g) { if (c == 1) { if (g.length > 0 && g[0] == PackageManager.PERMISSION_GRANTED) scan(); else toast(getString(R.string.no_camera)); } }
    @Override protected void onActivityResult(int c, int r, Intent i) { if (c == 3 && getPackageManager().canRequestPackageInstalls()) { Link l = App.me.renew.giver(App.me.newer()); if (l != null) App.me.renew.start(l); } if (c == 1) { if (r == RESULT_OK && i != null) pair(i.getStringExtra("code")); else if (r == RESULT_FIRST_USER) toast(getString(R.string.no_camera)); } }
    private AlertDialog.Builder ask(String t, String m) { return new AlertDialog.Builder(this, android.R.style.Theme_Material_Dialog_Alert).setTitle(t).setMessage(m); }
    private void pair(String s) {
        try {
            Uri u = Uri.parse(s); String f = u.getQueryParameter("f"), t = u.getQueryParameter("t"), n = u.getQueryParameter("n"), a = u.getQueryParameter("a"); int p = Integer.parseInt(u.getQueryParameter("p")); if (!"pair".equals(u.getHost()) || Keys.url(f).length != 32 || t == null || t.isEmpty() || p < 1 || p > 65535) throw new IllegalArgumentException();
            if (!getSystemService(KeyguardManager.class).isDeviceSecure()) { toast(getString(R.string.need_lock)); return; } String name = n == null || n.isEmpty() ? "Klats" : n.length() > 40 ? n.substring(0, 40) : n;
            ask(getString(R.string.pair_with, name), getString(R.string.pair_text)).setNegativeButton(R.string.no, null).setPositiveButton(R.string.connect, (d, w) -> {
                try { Keys.make(); JSONArray v = new JSONArray(); if (a != null) for (String x : a.split(",")) if (x.matches("[0-9.]{7,15}")) v.put(x); Link l = App.me.add(new JSONObject().put("n", name).put("p", p).put("f", f).put("a", v), t); go("list"); follow(l, 0); }
                catch (Exception e) { toast(getString(R.string.w_sign)); }
            }).show();
        } catch (RuntimeException e) { toast(getString(R.string.w_code)); }
    }
    /** Поки йде пара, кажемо, чим вона закінчилася. */
    private void follow(Link l, int n) { if (!l.pairing()) { toast(getString(R.string.paired, l.name())); return; } if (!l.trouble.isEmpty() && !l.trouble.equals("far") || n > 40) { String w = l.trouble; App.me.drop(l); if (!isFinishing()) ask(getString(R.string.pair_bad), why(w)).setPositiveButton(R.string.ok, null).show(); return; } App.me.main.postDelayed(() -> follow(l, n + 1), 500); }

    private void settings() {
        View f = getCurrentFocus(); if (f instanceof EditText) return; title.setText(R.string.settings); title.setTextSize(19); title.setTextColor(TEXT); title.setPadding(0, 0, 0, 0); page.removeAllViews();
        for (Link l : App.me.links) { LinearLayout c = card(page); c.addView(text(l.name(), 16, TEXT, true)); say(c, l.on ? getString(R.string.near, l.pc.optString("last"), l.pc.optString("v")) : why(l.trouble), 13.5f, l.on ? GREEN : DIM, 3);
            say(c, getString(R.string.nick), 13.5f, DIM, 10); EditText nick = field(l.pc.optString("n", "Klats"), l.pc.optString("nick"), false); nick.setFilters(new InputFilter[]{new InputFilter.LengthFilter(30)}); add(c, nick, 6);
            say(c, getString(R.string.extra), 13.5f, DIM, 10); EditText e = field("100.64.0.5", l.pc.optString("x"), false); e.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI); add(c, e, 6);
            pair2(c, btn(getString(R.string.save), 1, () -> { String s = e.getText().toString().trim(); if (!s.isEmpty() && !s.matches("[A-Za-z0-9._:-]{1,100}")) { toast(getString(R.string.bad_addr)); return; } try { l.pc.put("x", s).put("nick", nick.getText().toString().trim()); } catch (JSONException x) { return; } App.me.save(); hideKeys(); l.poke(); App.me.changed(); toast(getString(R.string.saved)); }), btn(getString(R.string.forget), 2, () -> ask(getString(R.string.forget_q, l.name()), getString(R.string.forget_text)).setNegativeButton(R.string.no, null).setPositiveButton(R.string.forget, (d, w) -> { App.me.drop(l); if (App.me.links.isEmpty()) go("list"); else { page.removeAllViews(); settings(); } }).show())); }
        add(page, btn(getString(R.string.scan_more), 1, this::scan), 14); add(page, btn(getString(R.string.paste), 2, this::paste), 8);
        if (App.me.back()) { if (!App.me.links.isEmpty()) { say(page, getString(R.string.back_text), 14, DIM, 16); add(page, btn(getString(R.string.off), 1, this::off), 8); } } else backCard();
        if (App.me.back() && !getSystemService(NotificationManager.class).areNotificationsEnabled()) { say(page, getString(R.string.no_notes), 14, GOLD, 16); add(page, btn(getString(R.string.allow_notes), 1, () -> startActivity(new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, getPackageName()))), 8); }
        if (App.me.back() && !getSystemService(PowerManager.class).isIgnoringBatteryOptimizations(getPackageName())) { say(page, getString(R.string.sleepy), 14, DIM, 16); add(page, btn(getString(R.string.allow_sleep), 1, () -> { try { startActivity(new Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)); } catch (ActivityNotFoundException e) { startActivity(new Intent(Settings.ACTION_SETTINGS)); } }), 8); }
        newCard(false); tongues();
        String v = ""; try { v = getPackageManager().getPackageInfo(getPackageName(), 0).versionName; } catch (PackageManager.NameNotFoundException e) { /* себе завжди знайдемо */ } say(page, getString(R.string.about, v), 13, DIM, 22);
    }

    // ---- завдання
    private void show(Link l, String t) { leaving = false; if (link != null && link != l) link.look(""); link = l; id = t; warned = false; view = null; moved = -1; cards.clear(); wish.clear(); l.look(t); go("task"); }
    private void task() {
        title.setText(link == null ? "" : link.name()); title.setTextSize(15); title.setTextColor(DIM); title.setPadding(0, 0, 0, 0); if (link == null) { go("list"); return; } JSONObject v = link.task;
        if (v != null && v.optString("t").equals("gone")) { if (!leaving) toast(getString(R.string.w_gone)); leaving = false; back(); return; }
        if (v == null) { if (view == null && page.getChildCount() == 0) say(page, getString(link.on ? R.string.loading : R.string.w_far), 15, DIM, 20); if (view != null) state(view.optJSONObject("state"), view); return; }
        try { String b = v.getString("body"); if (!b.equals(body)) { boolean first = body.isEmpty(); layout(new JSONObject(b), v.getJSONObject("state")); body = b; if (!first) { fresh = SystemClock.elapsedRealtime(); warned = false; toast(getString(R.string.renewed)); App.me.main.postDelayed(this::refresh, 1600); } } view = v; state(v.getJSONObject("state"), v); } catch (JSONException e) { toast(getString(R.string.w_far)); }
    }
    private void layout(JSONObject b, JSONObject st) throws JSONException {
        page.removeAllViews(); top.removeAllViews(); spots.clear(); cards.clear(); fields.clear(); picks.clear(); drawn.clear(); TextView name = text(b.optString("title"), 17, TEXT, true); name.setMaxLines(2); name.setEllipsize(TextUtils.TruncateAt.END); LinearLayout first = row(); first.addView(name, new LinearLayout.LayoutParams(0, -2, 1)); mood = text("", 13, DIM, false); mood.setPadding(dp(10), 0, 0, 0); first.addView(mood); top.addView(first); head = col(); add(top, head, 0); most = 0; JSONArray every = b.getJSONArray("steps"); for (int i = 0; i < every.length(); i++) { JSONObject x = every.getJSONObject(i); if (x.optBoolean("hand")) continue; String l = x.optString("level"); int w = l.equals("reads") ? 1 : l.isEmpty() ? 2 : l.equals("files") ? 3 : 4; most = Math.max(most, w); } say(page, b.optString("about"), 13, DIM, 0);
        JSONArray q = b.getJSONArray("asks"); JSONObject had = st.optJSONObject("values"); if (q.length() + b.getJSONArray("sudo").length() > 0) { LinearLayout c = card(page);
            for (int i = 0; i < q.length(); i++) { JSONObject a = q.getJSONObject(i); String k = a.getString("id"), val = had == null ? a.optString("default") : had.optString(k, a.optString("default")); say(c, a.optString("label"), 13.5f, DIM, i == 0 ? 0 : 10);
                if (a.optString("kind").equals("choice")) { RadioGroup g = new RadioGroup(this); JSONArray o = a.getJSONArray("options"); for (int j = 0; j < o.length(); j++) { RadioButton r = new RadioButton(this); r.setText(o.getString(j)); r.setTextColor(TEXT); r.setMinHeight(dp(44)); r.setId(View.generateViewId()); String s = o.getString(j); r.setOnCheckedChangeListener((x, on) -> { if (on) picks.put(k, s); }); g.addView(r); if (s.equals(val)) { r.setChecked(true); picks.put(k, s); } } c.addView(g); }
                else { EditText e = field(a.optBoolean("optional") ? getString(R.string.may_empty) : "", val, a.optString("kind").equals("secret")); fields.put(k, e); add(c, e, 5); } }
            JSONArray s = b.getJSONArray("sudo"); for (int i = 0; i < s.length(); i++) { say(c, getString(R.string.sudo, s.getString(i)), 13.5f, DIM, 10); EditText e = field("", "", true); fields.put("sudo:" + s.getString(i), e); add(c, e, 5); } }
        JSONArray fs = b.getJSONArray("files"); for (int i = 0; i < fs.length(); i++) { JSONObject f = fs.getJSONObject(i); LinearLayout c = card(page); fold(c, getString(R.string.file, f.optString("name")), f.optString("text")); }
        JSONArray v = b.getJSONArray("steps"); for (int i = 0; i < v.length(); i++) step(v.getJSONObject(i), i, v.length());
    }
    private void fold(LinearLayout c, String name, String code) { TextView b = text(getString(R.string.show_code, name, code.split("\n", -1).length).trim(), 14, BLUE, false); b.setPadding(0, dp(7), dp(24), dp(7)); b.setFilterTouchesWhenObscured(true); b.setOnClickListener(x -> { int at = c.indexOfChild(b); c.removeViewAt(at); LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2); p.topMargin = dp(8); c.addView(mono(code, TEXT, 0), at, p); }); add(c, b, 0); }
    private static String lines(JSONArray a) { StringBuilder s = new StringBuilder(); for (int i = 0; a != null && i < a.length(); i++) { if (i > 0) s.append('\n'); s.append(a.optString(i)); } return s.toString(); }
    /** Крок: рядок із крапкою стану, під ним опис і код. Виконаний згортається до рядка й виводу. */
    private static final class Card { LinearLayout box, more; View dot, spin; TextView side; boolean risky; }
    private void step(JSONObject s, int i, int n) throws JSONException {
        LinearLayout c = card(page); Card k = new Card(); k.box = c; LinearLayout h = row(); h.setMinimumHeight(dp(32)); FrameLayout f = new FrameLayout(this); k.dot = new View(this); f.addView(k.dot, new FrameLayout.LayoutParams(dp(9), dp(9), Gravity.CENTER)); ProgressBar z = new ProgressBar(this); z.setIndeterminateTintList(ColorStateList.valueOf(GREEN)); k.spin = z; f.addView(z, new FrameLayout.LayoutParams(dp(15), dp(15), Gravity.CENTER)); LinearLayout.LayoutParams w = new LinearLayout.LayoutParams(dp(15), dp(15)); w.rightMargin = dp(7); h.addView(f, w);
        String dev = s.optString("device"), lv = s.optString("level"); boolean hand = s.optBoolean("hand"); Flow g = new Flow(this, dp(6)); g.addView(text(n > 1 ? (i + 1) + ". " + s.optString("title") : s.optString("title"), 14, TEXT, true)); g.addView(chip(dev.isEmpty() ? s.optString("shell") : dev, dev.isEmpty() ? DIM : BLUE)); if (s.optBoolean("admin")) g.addView(chip(getString(R.string.admin), GOLD)); if (!hand && !level(lv).isEmpty()) g.addView(chip(level(lv), levelHue(lv)));
        h.addView(g, new LinearLayout.LayoutParams(0, -2, 1)); k.side = text("", 12.5f, DIM, false); k.side.setPadding(dp(8), 0, 0, 0); h.addView(k.side); c.addView(h);
        h.setOnClickListener(v -> { wish.put(i, k.more.getVisibility() != View.VISIBLE); drawn.remove(i); refresh(); });
        LinearLayout m = k.more = col(); c.addView(m); say(m, s.optString("about"), 13, hand ? TEXT : DIM, 1); say(m, s.optString("host"), 12.5f, DIM, 2); say(m, s.optString("cwd"), 12.5f, DIM, 2);
        String t = lines(s.optJSONArray("backup")); if (!t.isEmpty()) say(m, getString(R.string.backup, t), 13, DIM, 3); t = lines(s.optJSONArray("upload")); if (!t.isEmpty()) say(m, getString(R.string.upload, t), 13, DIM, 3); t = lines(s.optJSONArray("download")); if (!t.isEmpty()) say(m, getString(R.string.download, t), 13, DIM, 3);
        JSONArray r = s.getJSONArray("risks"); k.risky = r.length() > 0; if (k.risky) say(m, getString(R.string.careful, lines(r).replace("\n", "; ")), 13, GOLD, 3); if (s.optBoolean("terminal")) say(m, getString(R.string.terminal), 13.5f, GOLD, 5);
        String code = s.optString("code"); boolean calm = !k.risky && !s.optBoolean("admin") && !lv.equals("system") && !s.optString("about").isEmpty() && code.split("\n", -1).length > 3; if (!hand && !code.trim().isEmpty()) { if (calm) fold(m, "", code); else add(m, mono(code, TEXT, 0), 6); }
        if (s.optBoolean("shot")) say(m, getString(R.string.at_pc), 13.5f, GOLD, 6); LinearLayout o = col(); add(c, o, 0); spots.add(o); cards.add(k);
    }
    /** Те, що змінюється під час роботи. Поля й код не перебудовуються, щоб не збити людину. */
    private void state(JSONObject s, JSONObject v) {
        if (s == null || spots.isEmpty()) return; String st = s.optString("status"); JSONArray runs = s.optJSONArray("runs"), steps; JSONObject b; try { b = new JSONObject(v.getString("body")); steps = b.getJSONArray("steps"); } catch (JSONException e) { return; } if (runs == null) return; int n = runs.length(), at = s.isNull("at") ? -1 : s.optInt("at"); boolean running = s.optBoolean("running"), done = s.optBoolean("finished"), touched = !st.equals("not-run") && !st.equals("question") || s.optInt("done") > 0;
        String q = s.optString("question"); int did = s.optInt("done"); String line = running && n > 1 ? getString(R.string.step_of, Math.min(at < 0 ? n : at + 1, n), n) : touched && !done && at >= 0 && steps.optJSONObject(at).optBoolean("hand") ? getString(R.string.your_step, at + 1) : touched && n > 1 && !done ? word(st) + ", " + getString(R.string.of, did, n) : word(st), note = !link.on ? getString(R.string.w_far) : !q.isEmpty() ? getString(s.optBoolean("seen") ? R.string.asked_seen : R.string.asked, q) : running || !touched ? "" : getString(s.optBoolean("seen") ? R.string.claude_knows : R.string.claude_later);
        String hs = line + note + did + st; if (!hs.equals(drawn.get(-2))) { drawn.put(-2, hs); head.removeAllViews(); mood.setText(running && n > 1 || touched && !done && at >= 0 && steps.optJSONObject(at).optBoolean("hand") ? word(running ? "running" : "not-run") : word(st)); mood.setTextColor(hue(st)); String lv = most == 1 ? "reads" : most == 3 ? "files" : most == 4 ? "system" : ""; Flow l = new Flow(this, dp(8)); if (!lv.isEmpty()) l.addView(chip(level(lv), levelHue(lv))); if (n > 1) l.addView(text(!touched ? getString(R.string.steps_big, n) : running || at >= 0 && !done ? line : getString(R.string.did_of, did, n), 13, touched && at >= 0 && !done && !running ? hue(st) : DIM, false)); if (l.getChildCount() > 0) add(head, l, 4); say(head, note, 12.5f, link.on && q.isEmpty() ? DIM : link.on ? BLUE : GOLD, 3); if (n > 1) add(head, new Bar(this, done ? 1 : touched ? (float) did / n : 0, st.equals("failed") || st.equals("error") || st.equals("timeout") ? GOLD : GREEN), 6); }
        for (int i = 0; i < n && i < spots.size(); i++) {
            JSONObject r = runs.optJSONObject(i), p = steps.optJSONObject(i); LinearLayout o = spots.get(i); boolean mine = i == at && !running && p.optBoolean("hand"); Card k = cards.get(i); String x = r.optString("st"); boolean over = x.equals("ok") || x.equals("skipped"), now = i == at && touched && !done; boolean open = warned && k.risky && !over || wish.getOrDefault(i, !over); String sig = x0(r) + mine + link.on + open + now;
            // Щосекунди змінюється лише час: поле з уже набраною відповіддю лишається на місці.
            if (sig.equals(drawn.get(i))) { if (!x.equals("not-run") && o.getTag() instanceof TextView) ((TextView) o.getTag()).setText(spent(r, p, x)); continue; }
            drawn.put(i, sig); o.removeAllViews(); o.setTag(k.side); k.more.setVisibility(open ? View.VISIBLE : View.GONE); boolean spin = x.equals("running"); k.spin.setVisibility(spin ? View.VISIBLE : View.GONE); k.dot.setVisibility(spin ? View.GONE : View.VISIBLE); k.dot.setBackground(shape(x.equals("not-run") ? 0xFF868A92 : hue(x), 0, 5)); k.side.setTextColor(x.equals("not-run") ? DIM : hue(x)); k.side.setText(x.equals("not-run") ? "" : spent(r, p, x));
            JSONObject h = r.optJSONObject("help"); if (h != null) { LinearLayout e = col(); e.setBackground(shape(0xFF2E1E1F, 0, 8)); e.setPadding(dp(9), dp(6), dp(9), dp(7)); e.addView(text(h.optString("what"), 13.5f, TEXT, true)); say(e, h.optString("changed"), 13, DIM, 1); say(e, h.optString("next"), 13, TEXT, 1); add(o, e, 6); }
            String out = r.optString("out").trim(); if (!out.isEmpty()) { if (r.optBoolean("cut")) say(o, getString(R.string.cut), 12.5f, DIM, 6); add(o, output(out, over && !wish.getOrDefault(i, false) ? dp(130) : dp(260)), 5); }
            if (r.optBoolean("asks")) { EditText e = field(getString(R.string.answer), "", r.optBoolean("secret")); Runnable tell = () -> approve("say", -1, e.getText().toString(), r.optBoolean("secret")); e.setImeOptions(android.view.inputmethod.EditorInfo.IME_ACTION_SEND); e.setOnEditorActionListener((w, act, ev) -> { boolean key = ev != null && ev.getKeyCode() == KeyEvent.KEYCODE_ENTER; if (act != android.view.inputmethod.EditorInfo.IME_ACTION_SEND && !key) return false; if (!key || ev.getAction() == KeyEvent.ACTION_DOWN && ev.getRepeatCount() == 0) tell.run(); return true; });
                LinearLayout l = row(); LinearLayout.LayoutParams q1 = new LinearLayout.LayoutParams(0, -2, 1); q1.rightMargin = dp(8); l.addView(e, q1); l.addView(btn(getString(R.string.send), 0, tell)); add(o, l, 8); e.requestFocus(); reveal(l); }
            else if (x.equals("running") && moved != i) { moved = i; reveal(o); }
            if (mine) { int j = i; if (moved != i) { moved = i; reveal(o); } Button skip = btn(getString(R.string.skip), 2, () -> mark("skip", j)); if (p.optBoolean("shot")) add(o, skip, 10); else pair2(o, btn(getString(R.string.done), 0, () -> mark("done", j)), skip); }
        }
        // Нижні кнопки завжди на одному місці.
        String key = "bar" + st + running + done + at + link.on + warned + (SystemClock.elapsedRealtime() - fresh < 1500); if (key.equals(drawn.get(-1))) return; drawn.put(-1, key); bottom.removeAllViews(); bottom.setVisibility(View.VISIBLE);
        if (!link.on) { bottom.setVisibility(View.GONE); return; } boolean hand = at >= 0 && steps.optJSONObject(at).optBoolean("hand"); boolean hold = SystemClock.elapsedRealtime() - fresh < 1500;
        if (running) { bottom.addView(btn(getString(R.string.stop), 3, () -> simple("stop", null))); return; }
        if (warned) { say(bottom, risks(steps, runs, done), 14, GOLD, 0); pair2(bottom, btn(getString(R.string.dont), 1, () -> { warned = false; refresh(); }), btn(getString(R.string.yes_run), 3, () -> approve("run", -1, "", false))); return; }
        Runnable run = () -> { if (!risks(steps, runs, done).isEmpty()) { warned = true; refresh(); int f = -1; for (int i = 0; i < cards.size(); i++) if (f < 0 && cards.get(i).risky && (done || !runs.optJSONObject(i).optString("st").equals("ok"))) f = i; if (f >= 0) reveal(cards.get(f).box); } else approve("run", -1, "", false); };
        TextView say = text(getString(R.string.write), 14, 0xFF868A92, false); say.setSingleLine(true); say.setEllipsize(TextUtils.TruncateAt.END); say.setGravity(Gravity.CENTER_VERTICAL); say.setBackground(shape(CODE, EDGE, 8)); say.setPadding(dp(11), 0, dp(8), 0); say.setOnClickListener(tapped -> note());
        Button away = btn(getString(R.string.away), done ? 0 : 1, () -> simple("away", null)), main = null, other;
        if (done) { main = away; other = hand0(steps) ? null : btn(getString(R.string.again), 1, run); }
        else { other = touched ? away : btn(getString(R.string.decline), 2, this::decline); if (!hand) { main = btn(getString(!touched ? n > 1 ? R.string.run_all : R.string.run : R.string.go_on, at + 1), 0, run); main.setEnabled(!hold); main.setAlpha(hold ? .5f : 1f); } }
        LinearLayout l = row(); LinearLayout.LayoutParams w = new LinearLayout.LayoutParams(0, dp(46), 1); l.addView(say, w); for (Button b1 : new Button[]{other, main}) if (b1 != null) { b1.setTextSize(14); b1.setSingleLine(true); b1.setPadding(dp(12), 0, dp(12), 0); b1.setMinHeight(0); b1.setMinWidth(0); b1.setMinimumWidth(0); LinearLayout.LayoutParams q1 = new LinearLayout.LayoutParams(-2, dp(46)); q1.leftMargin = dp(6); l.addView(b1, q1); } add(bottom, l, 0);
    }
    private static boolean hand0(JSONArray v) { for (int i = 0; i < v.length(); i++) if (!v.optJSONObject(i).optBoolean("hand")) return false; return true; }
    private static String x0(JSONObject r) { try { JSONObject c = new JSONObject(r.toString()); if (c.optString("st").equals("running")) c.remove("secs"); return c.toString(); } catch (JSONException e) { return r.toString(); } }
    private String spent(JSONObject r, JSONObject p, String x) { String t = (x.equals("ok") || x.equals("running")) && !p.optBoolean("hand") ? "" : word(x); if (!r.isNull("exit") && r.optInt("exit") != 0) t += ", " + getString(R.string.code, r.optInt("exit")); if (!p.optBoolean("hand") && !x.equals("skipped")) t += (t.isEmpty() ? "" : ", ") + getString(R.string.secs, String.format(Locale.getDefault(), r.optDouble("secs") >= 10 || x.equals("running") ? "%.0f" : "%.1f", r.optDouble("secs"))); return t; }
    private boolean leaving; private TextView mood; private int most; private int moved = -1;
    /** Прокручує так, щоб елемент було видно, зокрема над клавіатурою. */
    private void reveal(View v) { v.postDelayed(() -> { if (v.isAttachedToWindow()) v.requestRectangleOnScreen(new android.graphics.Rect(0, 0, v.getWidth(), v.getHeight() + dp(16)), false); }, 250); }
    private String risks(JSONArray steps, JSONArray runs, boolean all) { LinkedHashSet<String> v = new LinkedHashSet<>(); for (int i = 0; i < steps.length(); i++) { String st = runs.optJSONObject(i).optString("st"); if (!all && (st.equals("ok") || st.equals("skipped"))) continue; JSONArray r = steps.optJSONObject(i).optJSONArray("risks"); for (int j = 0; r != null && j < r.length(); j++) v.add(r.optString(j)); } return v.isEmpty() ? "" : getString(R.string.check, String.join("; ", v)); }
    private void result(boolean ok, String w) { if (isDestroyed()) return; hideKeys(); if (!ok) toast(why(w)); warned = false; drawn.remove(-1); refresh(); }
    private void simple(String t, String text) { boolean out = t.equals("decline") || t.equals("away"); Link l = link; String now = id; leaving = out; try { JSONObject v = new JSONObject().put("t", t).put("id", id); if (text != null) v.put("text", text); link.ask(v, (ok, w) -> { if (!ok) leaving = false; if (ok && out) { leave(l, now); toast(getString(t.equals("away") ? R.string.put_away : R.string.st_declined)); } else result(ok, w); }); } catch (JSONException e) { throw new IllegalStateException(e); } }
    private void mark(String t, int i) { try { link.ask(new JSONObject().put("t", t).put("id", id).put("step", i), this::result); } catch (JSONException e) { throw new IllegalStateException(e); } }
    /** Поки вікно відкрите, сповіщення могло перемкнути на інше завдання чи комп'ютер: тоді нічого не робимо. */
    private void decline() { Link l = link; String now = id; ask(getString(R.string.decline_q), getString(R.string.decline_text)).setNegativeButton(R.string.no, null).setPositiveButton(R.string.decline, (d, w) -> { if (showing(l, now)) simple("decline", null); }).show(); }
    private void note() { Link l = link; String now = id; EditText e = field(getString(R.string.write_hint), "", false); e.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES); e.setMinLines(3); e.setGravity(Gravity.TOP); FrameLayout f = new FrameLayout(this); f.setPadding(dp(20), dp(8), dp(20), 0); f.addView(e); ask(getString(R.string.write), getString(R.string.write_text)).setView(f).setNegativeButton(R.string.no, null).setPositiveButton(R.string.send, (d, w) -> { String s = e.getText().toString().trim(); if (!s.isEmpty() && showing(l, now)) simple("ask", s); }).show(); }
    /** Запуск і відповідь програмі: спершу відбиток пальця або PIN-код, потім підпис саме того тексту, що на екрані. */
    private void approve(String kind, int step, String text, boolean secret) {
        hideKeys(); moved = -1; JSONObject a = new JSONObject(); Link l = link; boolean sure = warned; String was = l.nonce;
        try { a.put("t", kind).put("id", id).put("seen", Keys.hex(Keys.sha(body.getBytes(StandardCharsets.UTF_8)))).put("sure", sure); if (kind.equals("say")) a.put("text", text).put("secret", secret); else { JSONObject v = new JSONObject(); for (Map.Entry<String, EditText> e : fields.entrySet()) v.put(e.getKey(), e.getValue().getText().toString()); for (Map.Entry<String, String> e : picks.entrySet()) v.put(e.getKey(), e.getValue()); a.put("values", v); if (step >= 0) a.put("step", step); } } catch (JSONException e) { throw new IllegalStateException(e); }
        Runnable go = () -> { try { if (!l.nonce.equals(was)) { result(false, "far"); return; } l.act(a, this::result); } catch (java.security.InvalidKeyException e) { toast(getString(R.string.lost_key)); } catch (Exception e) { toast(getString(R.string.w_sign)); } };
        // Відповідь програмі одразу після запуску не просить палець удруге.
        if (kind.equals("say")) try { Keys.signer(); go.run(); return; } catch (UserNotAuthenticatedException e) { /* питаємо нижче */ } catch (Exception e) { toast(getString(R.string.lost_key)); return; }
        String name = ""; try { name = new JSONObject(body).optString("title"); } catch (JSONException e) { /* назва лише для вікна */ }
        BiometricPrompt.Builder b = new BiometricPrompt.Builder(this).setTitle(getString(R.string.confirm)).setSubtitle(getString(R.string.on_pc, l.name())).setDescription(name).setConfirmationRequired(true);
        if (Build.VERSION.SDK_INT >= 30) b.setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG | BiometricManager.Authenticators.DEVICE_CREDENTIAL); else b.setDeviceCredentialAllowed(true);
        App.me.asking = true; b.build().authenticate(new CancellationSignal(), getMainExecutor(), new BiometricPrompt.AuthenticationCallback() { @Override public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult r) { App.me.asking = false; go.run(); } @Override public void onAuthenticationError(int c, CharSequence m) { App.me.asking = false; if (c != BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED && c != BiometricPrompt.BIOMETRIC_ERROR_CANCELED) toast(m.toString()); } });
    }
}
