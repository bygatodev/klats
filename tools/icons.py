"""Малює іконку Клаца: зелена клавіша із запрошенням консолі. python3 tools/icons.py"""
import cairocffi as c, math, io, os
from PIL import Image
A = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "assets")
def draw(n):
    s = c.ImageSurface(c.FORMAT_ARGB32, n, n); g = c.Context(s); g.scale(n / 100, n / 100)
    col = lambda r, gg, b: g.set_source_rgb(r / 255, gg / 255, b / 255)
    def box(x, y, w, h, r, k):
        for cx, cy, q in ((x + w - r, y + r, 3), (x + w - r, y + h - r, 0), (x + r, y + h - r, 1), (x + r, y + r, 2)): g.arc(cx, cy, r, q * .5 * math.pi, (q + 1) * .5 * math.pi)
        g.close_path(); col(*k); g.fill()
    box(0, 0, 100, 100, 22, (38, 40, 44))
    # У малих розмірах клавіша більша, а лінії товщі.
    m, w = (17, 8.5) if n > 32 else (9, 11); z = 100 - 2 * m
    box(m, m + 8, z, z - 6, 15, (20, 134, 92)); box(m, m - 1, z, z - 8, 15, (37, 201, 139))
    g.set_line_join(c.LINE_JOIN_ROUND); g.set_line_cap(c.LINE_CAP_ROUND); g.set_line_width(w); col(16, 35, 28)
    g.move_to(34, 33); g.line_to(47, 45); g.line_to(34, 57); g.stroke(); g.move_to(53, 58); g.line_to(67, 58); g.stroke()
    b = io.BytesIO(); s.write_to_png(b); b.seek(0); return Image.open(b).convert("RGBA")
im = [draw(n) for n in (256, 64, 48, 32, 24, 16)]
im[0].save(f"{A}/icon.ico", sizes=[i.size for i in im], append_images=im[1:]); im[0].save(f"{A}/icon.png")
open(f"{A}/icon64.rgba", "wb").write(draw(64).tobytes())
# Векторний знак для README
open(f"{A}/logo.svg", "w").write('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect width="100" height="100" rx="22" fill="#26282C"/><rect x="17" y="24" width="66" height="60" rx="15" fill="#14865C"/><rect x="17" y="16" width="66" height="58" rx="15" fill="#25C98B"/><g fill="none" stroke-linecap="round" stroke-linejoin="round" stroke="#10231C" stroke-width="8.5"><path d="M34 33 47 45 34 57"/><path d="M53 58H67"/></g></svg>\n')
