"""Перевіряє скрипти Клаца для інших комп'ютерів із Windows на справжньому Windows PowerShell 5.1, локально, без SSH.
Тексти бере з crates/core/src або з ps51.json поруч. Нічого не змінює, крім власної тимчасової теки. Запуск у Windows: py ps51.py"""
import base64, json, os, re, shutil, subprocess, sys, tempfile, time
here = os.path.dirname(os.path.abspath(__file__)); data = os.path.join(here, "ps51.json")
def source():
    c = os.path.join(here, "..", "crates", "core", "src"); s = open(os.path.join(c, "far.rs"), encoding="utf8").read(); r = open(os.path.join(c, "run.rs"), encoding="utf8").read()
    raw = lambda k: re.search(k + r'r#"(.*?)"#', s, re.S)[1]; con = lambda n, t: json.loads('"' + re.search(n + r': &str = "((?:[^"\\]|\\.)*)";', t)[1] + '"')
    push = re.search(r'format!\("(if\(\(Test-Path(?:[^"\\]|\\.)*)"', s)[1]
    zips = [json.loads('"' + x + '"') for x in re.findall(r'format!\("(\{\}\{ZIP\}(?:[^"\\]|\\.)*)"', s)]
    return {"zip": json.loads('"' + re.search(r'const ZIP: &str = "((?:[^"\\]|\\.)*)"', s)[1] + '"'), "save": zips[0], "bring": zips[1], "boss": raw(r"const BOSS: &str = "), "who": raw(r"fn who\(\) -> String \{ encoded\("), "child": con("PRELUDE", r) + con("const PS", r), "win": con("const WIN", s), "push": json.loads('"' + push + '"')}
if "--pack" in sys.argv: json.dump(source(), open(sys.argv[-1], "w", encoding="utf8"), ensure_ascii=False); sys.exit()
S = json.load(open(data, encoding="utf8")) if os.path.isfile(data) else source()
sys.stdout.reconfigure(encoding="utf-8", errors="replace")
CHILD = '-NoLogo -NoProfile -InputFormat None -OutputFormat Text -ExecutionPolicy Bypass -Command "%s"' % S["child"]
b = lambda s: base64.b64encode(s.encode()).decode(); text = lambda s: "[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('%s'))" % b(s)
plain = lambda s: line("try{" + s + "}catch{[Console]::Error.WriteLine($_.Exception.ToString());exit 1}")
def line(s): return "powershell.exe -NoLogo -NoProfile -NonInteractive -InputFormat None -OutputFormat Text -ExecutionPolicy Bypass -EncodedCommand " + base64.b64encode(s.encode("utf-16-le")).decode()
# sshd у Windows запускає команду саме через cmd.exe /c.
def start(cmd): return subprocess.Popen('cmd.exe /d /s /c "%s"' % cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, creationflags=0x08000000)
def run(name, code, cwd="", env=(), stop=0):
    f = ["@M@", cwd, CHILD, code.replace("\n", "\r\n")] + [x for p in env for x in p]
    t = time.time(); p = start(line(S["boss"])); p.stdin.write((" ".join("." + b(x) for x in f) + "\n").encode()); p.stdin.flush()
    if stop: time.sleep(stop); p.stdin.close()
    o = p.stdout.read(); p.wait(); print("== %s, %.1f s, exit %s" % (name, time.time() - t, p.returncode)); print(o.decode("utf-8", "replace")[-700:])
print("lengths", len(line(S["boss"])), len(line(S["who"]))); print("== who"); p = start(line(S["who"])); print(p.communicate(b"")[0].decode("utf-8", "replace"))
run("text", "\"$env:KLATS_X\"; Write-Host 'їжак €'; Write-Error 'помилка'; exit 5", env=[("KLATS_X", "a'б \"в\" $HOME")])
run("native", "cmd /c echo hi; ping -n 1 127.0.0.1 | Select-Object -First 3; (Get-Location).Path", cwd="%SystemRoot%")
run("throw", "throw 'бум'"); run("ok", "'готово'"); run("bad folder", "'x'", cwd="C:\\нема")
d = tempfile.mkdtemp(prefix="klats test "); mark = os.path.join(d, "alive.txt")
run("stop", "1..60 | % { Set-Content '" + mark + "' $_; Start-Sleep -Milliseconds 300 }", stop=6)
a = open(mark).read() if os.path.isfile(mark) else "нема"; time.sleep(1.5); print("still alive:", a, os.path.isfile(mark) and a != open(mark).read())
blob = bytes(i * 7 % 256 for i in range(700001)); f = os.path.join(d, "тека", "файл 1.bin")
push = S["push"].replace("{size}", str(len(blob))).replace("{{", "{").replace("}}", "}").replace("({})", "(" + text("файл 1.bin") + ")")
p = start(plain(S["win"].replace("@P", text(os.path.join(d, "тека", ""))) + push)); o = p.communicate(blob)[0]; print("push", p.returncode, o.decode("utf-8", "replace")[-400:]); print("push same:", os.path.isfile(f) and open(f, "rb").read() == blob)
p = start(plain(S["win"].replace("@P", text(f)) + "$i=[IO.File]::OpenRead($f);$o=[Console]::OpenStandardOutput();$i.CopyTo($o);$o.Flush()")); o = p.communicate(b"")[0]; print("pull", p.returncode, "same:", o == blob, "" if o == blob else o[-300:])
# Копія перед кроком і повернення.
def fill(t, *v):
    t = t.replace("{ZIP}", S["zip"]).split("{}"); return "".join(a.replace("{{", "{").replace("}}", "}") + b for a, b in zip(t, list(v) + [""]))
home = S["win"].replace("@P", "'~'"); c = os.path.join(d, "тека", "ї.conf"); open(c, "w", encoding="utf8").write("добре")
p = start(plain(fill(S["save"], home, text(os.path.join(d, "тека")) + "," + text(os.path.join(d, "нема"))))); z = p.communicate(b"")[0]; print("save", p.returncode, len(z), z[:2] if z[:2] == b"PK" else z.decode("utf-8", "replace")[-900:])
open(c, "w", encoding="utf8").write("зіпсовано"); open(os.path.join(d, "тека", "новий"), "w").write("x")
p = start(plain(fill(S["bring"].replace("{n}", str(len(z))), home))); o = p.communicate(z)[0]; print("bring", p.returncode, o.decode("utf-8", "replace")[-300:])
print("restored:", open(c, encoding="utf8").read() == "добре", "new kept:", os.path.exists(os.path.join(d, "тека", "новий")), "other same:", open(f, "rb").read() == blob)
shutil.rmtree(d)
