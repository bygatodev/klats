package io.github.bygatodev.klats;

import android.os.Build;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import java.math.BigInteger;
import java.nio.charset.StandardCharsets;
import java.security.*;
import java.security.cert.X509Certificate;
import java.security.interfaces.ECPublicKey;
import java.security.spec.ECGenParameterSpec;
import java.util.Date;
import javax.security.auth.x500.X500Principal;

/** Ключі лежать у захищеному сховищі телефона, їх не можна скопіювати. Ключ підтвердження працює лише після відбитка пальця або PIN-коду. */
final class Keys {
    static final String LINK = "link", OK = "approve";
    /** Скільки секунд після відбитка пальця діє підтвердження. */
    static final int TRUST = 15;
    static KeyStore store() throws Exception { KeyStore k = KeyStore.getInstance("AndroidKeyStore"); k.load(null); return k; }
    static void make() throws Exception {
        KeyStore s = store();
        if (!s.containsAlias(LINK)) gen(spec(LINK, KeyProperties.PURPOSE_SIGN).setDigests(KeyProperties.DIGEST_NONE, KeyProperties.DIGEST_SHA256));
        boolean good = s.containsAlias(OK); if (good) try { signer(); } catch (android.security.keystore.UserNotAuthenticatedException e) { /* ключ живий, чекає на палець */ } catch (InvalidKeyException e) { good = false; }
        if (!good) {
            KeyGenParameterSpec.Builder b = spec(OK, KeyProperties.PURPOSE_SIGN).setDigests(KeyProperties.DIGEST_SHA256).setUserAuthenticationRequired(true).setUnlockedDeviceRequired(true);
            if (Build.VERSION.SDK_INT >= 30) b.setUserAuthenticationParameters(TRUST, KeyProperties.AUTH_BIOMETRIC_STRONG | KeyProperties.AUTH_DEVICE_CREDENTIAL); else b.setUserAuthenticationValidityDurationSeconds(TRUST);
            gen(b);
        }
    }
    private static KeyGenParameterSpec.Builder spec(String a, int p) { return new KeyGenParameterSpec.Builder(a, p).setAlgorithmParameterSpec(new ECGenParameterSpec("secp256r1")).setCertificateSubject(new X500Principal("CN=Klats phone")).setCertificateSerialNumber(BigInteger.ONE).setCertificateNotBefore(new Date(1735689600000L)).setCertificateNotAfter(new Date(4070908800000L)); }
    private static void gen(KeyGenParameterSpec.Builder b) throws Exception { KeyPairGenerator g = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, "AndroidKeyStore"); g.initialize(b.build()); g.generateKeyPair(); }
    static PrivateKey key() throws Exception { return (PrivateKey) store().getKey(LINK, null); }
    static X509Certificate cert() throws Exception { return (X509Certificate) store().getCertificate(LINK); }
    /** Відкритий ключ підтвердження: 0x04, X, Y. */
    static String open() throws Exception { ECPublicKey k = (ECPublicKey) store().getCertificate(OK).getPublicKey(); byte[] o = new byte[65]; o[0] = 4; put(k.getW().getAffineX(), o, 1); put(k.getW().getAffineY(), o, 33); return Base64.encodeToString(o, Base64.NO_WRAP); }
    private static void put(BigInteger n, byte[] o, int at) { byte[] b = n.toByteArray(); int len = Math.min(32, b.length); System.arraycopy(b, b.length - len, o, at + 32 - len, len); }
    static Signature signer() throws Exception { Signature s = Signature.getInstance("SHA256withECDSA"); s.initSign((PrivateKey) store().getKey(OK, null)); return s; }
    static String sign(String t) throws Exception { Signature s = signer(); s.update(t.getBytes(StandardCharsets.UTF_8)); return Base64.encodeToString(s.sign(), Base64.NO_WRAP); }
    static byte[] sha(byte[]... v) { try { MessageDigest d = MessageDigest.getInstance("SHA-256"); for (byte[] b : v) d.update(b); return d.digest(); } catch (NoSuchAlgorithmException e) { throw new IllegalStateException(e); } }
    static String hex(byte[] b) { StringBuilder s = new StringBuilder(); for (byte x : b) s.append(String.format("%02x", x)); return s.toString(); }
    static byte[] url(String s) { return Base64.decode(s, Base64.URL_SAFE | Base64.NO_PADDING | Base64.NO_WRAP); }
}
