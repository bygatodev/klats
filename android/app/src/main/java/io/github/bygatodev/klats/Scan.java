package io.github.bygatodev.klats;

import android.app.Activity;
import android.content.Intent;
import android.graphics.SurfaceTexture;
import android.hardware.Camera;
import android.os.Bundle;
import android.view.Gravity;
import android.view.TextureView;
import android.widget.FrameLayout;
import android.widget.TextView;
import com.google.zxing.*;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.qrcode.QRCodeReader;
import java.util.List;

/** Камера, яка чекає на QR-код Клаца. Кадри нікуди не зберігаються. */
@SuppressWarnings("deprecation") // Стара камера вчетверо простіша, а потрібен лише QR-код.
public final class Scan extends Activity implements TextureView.SurfaceTextureListener {
    private Camera cam; private volatile boolean busy, done; private TextureView view;
    @Override protected void attachBaseContext(android.content.Context c) { super.attachBaseContext(App.tongue(c)); }
    @Override protected void onCreate(Bundle b) {
        super.onCreate(b); FrameLayout f = new FrameLayout(this); view = new TextureView(this); view.setSurfaceTextureListener(this); f.addView(view, new FrameLayout.LayoutParams(-1, -1, Gravity.CENTER));
        TextView t = new TextView(this); t.setText(R.string.aim); t.setTextColor(0xFFFFFFFF); t.setTextSize(16); t.setGravity(Gravity.CENTER); t.setBackgroundColor(0xB018191B); int p = (int) (20 * getResources().getDisplayMetrics().density); t.setPadding(p, p, p, 2 * p); f.addView(t, new FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM)); setContentView(f);
    }
    @Override public void onSurfaceTextureAvailable(SurfaceTexture s, int w, int h) {
        try {
            cam = Camera.open(); if (cam == null) throw new RuntimeException(); Camera.Parameters p = cam.getParameters(); Camera.Size best = p.getPreviewSize(); for (Camera.Size z : p.getSupportedPreviewSizes()) if (Math.abs(z.width - 1280) + Math.abs(z.height - 720) < Math.abs(best.width - 1280) + Math.abs(best.height - 720)) best = z; p.setPreviewSize(best.width, best.height);
            List<String> m = p.getSupportedFocusModes(); if (m.contains(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE)) p.setFocusMode(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE); cam.setParameters(p); Camera.CameraInfo i = new Camera.CameraInfo(); Camera.getCameraInfo(0, i); int turn = getWindowManager().getDefaultDisplay().getRotation() * 90; int o = (i.orientation - turn + 360) % 360; cam.setDisplayOrientation(o);
            boolean up = o % 180 != 0; float vw = up ? best.height : best.width, vh = up ? best.width : best.height, k = Math.max(w / vw, h / vh); view.setLayoutParams(new FrameLayout.LayoutParams((int) (vw * k), (int) (vh * k), Gravity.CENTER));
            final Camera.Size z = best; cam.setPreviewTexture(s); cam.setPreviewCallback((d, c) -> { if (busy || done) return; busy = true; byte[] copy = d.clone(); new Thread(() -> { read(copy, z.width, z.height); busy = false; }).start(); }); cam.startPreview();
        } catch (Exception e) { setResult(RESULT_FIRST_USER); finish(); }
    }
    private void read(byte[] d, int w, int h) {
        try { Result r = new QRCodeReader().decode(new BinaryBitmap(new HybridBinarizer(new PlanarYUVLuminanceSource(d, w, h, 0, 0, w, h, false)))); String t = r.getText(); if (t != null && t.startsWith("klats://pair?") && !done) { done = true; runOnUiThread(() -> { setResult(RESULT_OK, new Intent().putExtra("code", t)); finish(); }); } }
        catch (ReaderException e) { /* у кадрі немає коду */ }
    }
    @Override public void onSurfaceTextureSizeChanged(SurfaceTexture s, int w, int h) { }
    @Override public void onSurfaceTextureUpdated(SurfaceTexture s) { }
    @Override public boolean onSurfaceTextureDestroyed(SurfaceTexture s) { stop(); return true; }
    @Override protected void onPause() { super.onPause(); stop(); if (!isFinishing()) finish(); }
    private void stop() { if (cam != null) { cam.setPreviewCallback(null); cam.stopPreview(); cam.release(); cam = null; } }
}
