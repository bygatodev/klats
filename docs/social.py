"""Картинка для посилань (Settings → Social preview): docs/social.png, 1280x640. Потрібен Pillow і rsvg-convert.
Запуск: python3 docs/social.py docs/small.png - знімок вузького вікна англійською."""
import io, pathlib, subprocess, sys
from PIL import Image, ImageDraw, ImageFilter, ImageFont
D = pathlib.Path(__file__).parent
W, H = 1280, 640
GREEN, WHITE, GREY = (37, 201, 139), (245, 246, 248), (150, 153, 161)
font = lambda w, s: ImageFont.truetype(str(D / f"../assets/ui-{w}.ttf"), s)
# Тло: графіт із м'яким зеленим світлом за вікнами
glow = Image.new("L", (W // 4, H // 4), 0)
ImageDraw.Draw(glow).ellipse((165, 10, 325, 150), fill=255)
glow = glow.filter(ImageFilter.GaussianBlur(34)).resize((W, H), Image.BICUBIC)
img = Image.composite(Image.new("RGB", (W, H), (22, 58, 48)), Image.new("RGB", (W, H), (21, 22, 25)), glow)
def window(path, x, y, h):
    i = Image.open(path).convert("RGB"); w = round(i.width * h / i.height); i = i.resize((w, h), Image.LANCZOS)
    m = Image.new("L", (w * 4, h * 4), 0); ImageDraw.Draw(m).rounded_rectangle((0, 0, w * 4 - 1, h * 4 - 1), 48, fill=255); m = m.resize((w, h), Image.LANCZOS)
    s = Image.new("L", (W, H), 0); s.paste(m, (x, y + 14)); s = s.filter(ImageFilter.GaussianBlur(22)).point(lambda v: v * 7 // 10)
    img.paste((0, 0, 0), (0, 0), s)
    edge = Image.new("L", (W, H), 0); edge.paste(m, (x, y)); edge = edge.filter(ImageFilter.MaxFilter(3))
    img.paste((66, 69, 77), (0, 0), edge); img.paste(i, (x, y), m)
window(sys.argv[1], 720, 60, 720)
logo = Image.open(io.BytesIO(subprocess.run(["rsvg-convert", "-w", "68", str(D / "../assets/logo.svg")], check=True, capture_output=True).stdout)).convert("RGBA")
img.paste(logo, (64, 56), logo)
d = ImageDraw.Draw(img)
d.text((150, 90), "Klats", font=font(600, 42), fill=WHITE, anchor="lm")
x = 64
d.text((x, 232), "Claude's commands,", font=font(600, 52), fill=WHITE, anchor="ls")
d.text((x, 298), "your", font=font(600, 52), fill=GREEN, anchor="ls")
d.text((x + d.textlength("your ", font=font(600, 52)), 298), "click", font=font(600, 52), fill=WHITE, anchor="ls")
for n, t in enumerate(("See the code, click Run,", "Claude gets the output.")): d.text((x, 372 + n * 38), t, font=font(400, 27), fill=GREY, anchor="ls")
d.text((x, 540), "Free · Open source", font=font(600, 28), fill=GREEN, anchor="ls")
img.save(D / "social.png")
