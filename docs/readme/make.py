"""Makes the pictures and videos of the README from windows drawn off screen with made-up data.

    cargo test --release --lib film_ -- --ignored        # the videos
    cargo test --release --lib capture -- --ignored ...  # the pictures, one test per window
    uv run --no-project --with pillow python docs/readme/make.py

The films and captures are in target/; the results go beside this file.
"""
import base64, io, os, subprocess, tempfile
from bisect import bisect_right
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
EDGE = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft/Edge/Application/msedge.exe"


def window(path, title_bar=True):
    """A capture, without the mark PrintWindow leaves over the close button."""
    im = Image.open(path).convert("RGB")
    if title_bar:
        w, px = im.width, im.load()
        back, mark = px[w - 40, 3], px[w - 3, 3]
        for y in range(28):
            for x in range(w - 27, w):
                if x >= w - 21 or max(abs(a - b) for a, b in zip(px[x, y], mark)) < 12:
                    px[x, y] = back
    return im


def rounded(im, radius=10):
    mask = Image.new("L", (im.width * 4, im.height * 4))
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, mask.width - 1, mask.height - 1), radius * 4, fill=255)
    im = im.convert("RGBA")
    im.putalpha(mask.resize(im.size, Image.LANCZOS))
    return im


def backdrop(size):
    """A dark desktop with a warm light in a corner."""
    small = Image.new("RGB", (64, 40))
    for y in range(40):
        for x in range(64):
            warm = max(0, 1 - ((x / 64) ** 2 + (1 - y / 40) ** 2) ** 0.5 / 1.1)
            cold = max(0, 1 - ((1 - x / 64) ** 2 + (y / 40) ** 2) ** 0.5 / 1.1)
            small.putpixel((x, y), (int(18 + 150 * warm + 20 * cold), int(18 + 62 * warm + 44 * cold), int(24 + 24 * warm + 92 * cold)))
    return small.resize(size, Image.BICUBIC)


def place(back, im, at):
    """The window on the backdrop with its shadow."""
    shadow = Image.new("RGBA", back.size)
    shadow.paste((0, 0, 0, 150), (at[0], at[1] + 10, at[0] + im.width, at[1] + 10 + im.height))
    out = Image.alpha_composite(back.convert("RGBA"), shadow.filter(ImageFilter.GaussianBlur(18)))
    out.alpha_composite(im, at)
    return out.convert("RGB")


def pointer(size=30):
    s = size * 4 / 20
    im = Image.new("RGBA", (size * 4, size * 4))
    points = [(1, 1), (1, 16), (4.6, 12.8), (7, 18.4), (9.8, 17.2), (7.4, 11.8), (12.2, 11.6)]
    ImageDraw.Draw(im).polygon([(x * s, y * s) for x, y in points], fill="white", outline="black", width=int(s))
    return im.resize((size, size), Image.LANCZOS)


def film(name, out, canvas, scale=1.0, title_bar=True, start=0, end=None, length=None):
    """An animated WebP of a film, with the pointer going to each click."""
    folder = TARGET / f"film-{name}"
    files = sorted(folder.glob("*.bmp"))
    times = [int(f.stem) for f in files]
    clicks = [tuple(map(int, line.split())) for line in (folder / "clicks.txt").read_text().splitlines()]
    end = end or length
    back, arrow, shots = backdrop(canvas), pointer(), {}
    frames, lengths, before = [], [], None
    for t in range(start, end, 40):
        i = max(0, bisect_right(times, t) - 1)
        if i not in shots:
            im = window(files[i], title_bar)
            # The window may be smaller than its picture after it shrinks: the rest is black.
            im = im.resize((round(im.width * scale), round(im.height * scale)), Image.LANCZOS)
            shots[i] = (place(back, rounded(im), ((canvas[0] - im.width) // 2, (canvas[1] - im.height) // 2 if title_bar else 60)), im.size)
        shot, size = shots[i]
        at = None
        if clicks:
            stops = [(0, clicks[0][1] - 160, clicks[0][2] + 140)] + clicks
            k = max(j for j, c in enumerate(stops) if c[0] <= t)
            at = stops[k][1:]
            if k + 1 < len(stops):
                u = min(1, max(0, (t - (stops[k + 1][0] - 640)) / 560))
                u = u * u * (3 - 2 * u)
                at = tuple(a + (b - a) * u for a, b in zip(at, stops[k + 1][1:]))
            at = tuple(round(v * scale + (c - s) / 2) for v, c, s in zip(at, canvas, size))
        if (i, at) == before:
            lengths[-1] += 40
            continue
        before = (i, at)
        frame = shot
        if at:
            frame = shot.copy()
            frame.paste(arrow, at, arrow)
        frames.append(frame)
        lengths.append(40)
    lengths[-1] += 1200
    frames[0].save(HERE / out, save_all=True, append_images=frames[1:], duration=lengths, loop=0, quality=82, method=4)
    print(out, len(frames), "frames", (HERE / out).stat().st_size // 1024, "KB")


def still(out, canvas, *windows):
    """Windows on the backdrop: (capture, scale, place)."""
    im = backdrop(canvas)
    for name, scale, at in windows:
        w = window(TARGET / f"capture-{name}.bmp", name not in ("cmdpal-search", "power-display", "panel", "run-calc"))
        im = place(im, rounded(w.resize((round(w.width * scale), round(w.height * scale)), Image.LANCZOS)), at)
    im.save(HERE / out, quality=90, method=6)
    print(out, (HERE / out).stat().st_size // 1024, "KB")


def page(out, size, html):
    """Renders a page with Edge, at twice its size."""
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as dir:
        file, png = Path(dir) / "page.html", Path(dir) / "page.png"
        file.write_text("<!doctype html><meta charset=utf-8><style>*{box-sizing:border-box;margin:0}body{width:%dpx;height:%dpx;overflow:hidden;font-family:'Segoe UI Variable Display','Segoe UI'}</style>" % size + html, "utf-8")
        subprocess.run([EDGE, "--headless", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=2", f"--user-data-dir={dir}/profile", f"--window-size={size[0]},{size[1]}", f"--screenshot={png}", file.as_uri()], check=True, capture_output=True, timeout=60)
        Image.open(png).convert("RGB").save(HERE / out, quality=92, method=6)
    print(out, (HERE / out).stat().st_size // 1024, "KB")


def inline(im):
    data = io.BytesIO()
    im.save(data, "PNG")
    return "data:image/png;base64," + base64.b64encode(data.getvalue()).decode()


def cover():
    home = inline(rounded(window(TARGET / "capture-readme-home-dark.bmp"), 12))
    logo = (ROOT / "assets/logo.svg").read_text("utf-8")
    page("cover.webp", (1280, 440), f"""
<style>body{{background:radial-gradient(700px 480px at 12% 78%,#7a3414 0,#7a341400),radial-gradient(800px 520px at 88% 10%,#1d3f78 0,#1d3f7800),#101014;color:#f4f2ee;position:relative}}
.home{{position:absolute;left:690px;top:56px;width:790px;transform:perspective(1700px) rotateY(-16deg) rotateX(4deg);box-shadow:0 30px 70px #000b;border-radius:8px}}
.logo svg{{position:absolute;left:64px;top:92px;width:150px}}
h1{{position:absolute;left:238px;top:84px;font-size:92px;font-weight:700;letter-spacing:-3px}}
p{{position:absolute;left:244px;top:206px;font-size:27px;line-height:1.35;color:#cfccc6}}
.n{{position:absolute;left:70px;top:336px;display:flex;gap:44px;font-size:17px;color:#a9a6a1}}.n b{{display:block;font-size:30px;color:#ffb066}}</style>
<img class=home src="{home}"><div class=logo>{logo}</div><h1>ToysRust</h1><p>The PowerToys utilities,<br>rewritten in Rust.</p>
<div class=n><div><b>3.6 MB</b>of memory, idle</div><div><b>1</b>process</div><div><b>8.9 MB</b>in one .exe</div></div>""")


def chart(out, title, sub, rows, unit, foot):
    most = max(v for _, v, _ in rows)
    bars = "".join(f"<div class='r {'us' if us else ''}'><span>{name}</span><i style='width:{max(v / most * 720, 4):.0f}px'></i><b>{v:,g} {unit}</b></div>" for name, v, us in rows)
    page(out, (1200, 190 + 52 * len(rows)), f"""
<style>body{{background:#17171a;color:#f4f2ee;padding:34px 44px}}h1{{font-size:28px}}h2{{font-size:17px;font-weight:400;color:#b3b0ab;margin:4px 0 22px}}
.r{{display:flex;align-items:center;height:52px;font-size:18px}}.r span{{width:250px;color:#cfccc6}}.r i{{height:26px;border-radius:0 4px 4px 0;background:#5d5d66}}.r b{{margin-left:12px;font-weight:600}}
.us span,.us b{{color:#ffb066;font-weight:700}}.us i{{background:#f2742e}}small{{display:block;margin-top:14px;font-size:14px;color:#94918c}}</style>
<h1>{title}</h1><h2>{sub}</h2>{bars}<small>{foot}</small>""")


if __name__ == "__main__":
    film("settings", "tour.webp", (1280, 840), 0.8, length=8500)
    film("cmdpal", "launcher.webp", (960, 630), 0.84, title_bar=False, length=5200)
    film("welcome", "welcome.webp", (960, 630), 0.65, length=7800)
    for theme in ("dark", "light"):
        im = rounded(window(TARGET / f"capture-readme-home-{theme}.bmp"))
        im.save(HERE / f"home-{theme}.webp", quality=92, method=6)
    still("zones.webp", (1280, 800), ("zones-grid", 0.72, (350, 210)), ("zones", 0.66, (50, 50)))
    still("colors.webp", (1280, 800), ("color-formats", 0.75, (560, 110)), ("colors", 0.75, (60, 50)))
    still("files.webp", (1280, 800), ("rename", 0.68, (40, 40)), ("peek-readme.md", 0.66, (590, 280)))
    still("displays.webp", (1280, 800), ("workspaces-edit", 0.62, (40, 110)), ("power-display", 0.82, (870, 40)))
    still("keys.webp", (1280, 800), ("accent-guide", 0.75, (700, 60)), ("keyboard-list", 0.68, (50, 180)))
    cover()
    chart("compare-memory.webp", "Memory at rest", "Private memory of each program with nothing open", [
        ("ToysRust", 2.6, True), ("PowerToys main program", 5.1, False), ("PowerToys Awake", 15.7, False), ("PowerToys Always On Top", 18.6, False), ("PowerToys Color Picker", 100.9, False), ("PowerToys Quick Access", 113.2, False),
    ], "MB", "Always On Top, Awake and Color Picker on in both, a minute after starting. ToysRust 0.8.2, PowerToys 0.103. Ryzen 5 7600X, 32 GB, Windows 11 Pro.")
    chart("compare-disk.webp", "Size on disk", "The installed program", [("ToysRust 0.8.0", 9, True), ("PowerToys 0.103", 1062, False)], "MB", "ToysRust: 2 files. PowerToys: 2,929 files.")
