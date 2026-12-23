"""Mockup kit: theme tokens, primitives, shared widgets and the window shell as SVG.

Colors are parsed from crates/romhop-gui/src/theme.rs, stripe shapes from ../ui-template-v2.svg, so a
mockup cannot drift from either. PROPOSED holds tokens theme.rs does not have yet.
Every text()/glyph() call names its foreground and background token; check() measures those pairs.
"""
import re
from pathlib import Path
from xml.sax.saxutils import escape

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FAMILIES = ["moss", "charcoal", "espresso"]


# ---------------------------------------------------------------- tokens
def _rgb(h):
    return tuple(int(h[i:i + 2], 16) for i in (1, 3, 5))


def _hex(c):
    return "#%02x%02x%02x" % tuple(round(v) for v in c)


def mix(a, b, t):
    return _hex(tuple(x + (y - x) * t for x, y in zip(_rgb(a), _rgb(b))))


def contrast(a, b):
    def lum(h):
        lin = [v / 12.92 if v <= .04045 else ((v + .055) / 1.055) ** 2.4 for v in (x / 255 for x in _rgb(h))]
        return .2126 * lin[0] + .7152 * lin[1] + .0722 * lin[2]
    x, y = sorted((lum(a), lum(b)), reverse=True)
    return (x + .05) / (y + .05)


def _load():
    src = (ROOT / "crates/romhop-gui/src/theme.rs").read_text()

    def body(fn):
        b = src.split(f"fn {fn}() -> Self {{", 1)[1].split("\n    }\n", 1)[0]
        return {k: "#" + v for k, v in re.findall(r"(\w+): rgb\(0x([0-9a-f]{6})\)", b)}
    dark = body("dark_base")
    light = {**dark, **body("light_base")}
    out = {}
    for f in FAMILIES:
        out[f, "dark"] = {**dark, **(body(f"{f}_dark") if f != "moss" else {})}
        out[f, "light"] = {**light, **body(f"{f}_light")}
    for (_, mode), t in out.items():
        _propose(t, mode == "dark")
    return out


PROPOSED = ["control", "control_hover", "border_strong", "accent_hover", "on_error", "error_hover", "focus"]


def _propose(t, dark):
    """Tokens theme.rs needs for the redesign. The spec lists the resulting hex values."""
    t["control"] = t["border"] if dark else t["bg"]                     # secondary button, progress track
    t["control_hover"] = mix(t["control"], t["text"], .10)
    k = 0.
    while min(contrast(mix(t["border"], t["text"], k), t[s]) for s in ("bg", "panel", "raised")) < 3.1:
        k += .01
    t["border_strong"] = mix(t["border"], t["text"], k)                 # input and checkbox edge, 3:1
    t["accent_hover"] = mix(t["accent"], "#ffffff", .30 if dark else .12)
    t["on_error"] = t["ink"] if dark else t["panel"]
    t["error_hover"] = mix(t["error"], "#ffffff", .20 if dark else .08)
    t["focus"] = t["text"]


THEMES = _load()
PAIRS = {}   # (fg, bg, kind) -> first text that uses it


def check():
    """Measure every recorded pair in all six themes. Text needs 4.5:1, glyphs and edges 3:1."""
    rows, bad = [], 0
    for (fg, bg, kind), sample in sorted(PAIRS.items()):
        need = 4.5 if kind == "text" else 3.
        vals = [contrast(t[fg], t[bg]) for t in THEMES.values()]
        ok = min(vals) >= need
        bad += not ok
        rows.append(f"{'ok  ' if ok else 'FAIL'} {kind:5} {fg + ' on ' + bg:32} "
                    + " ".join(f"{v:5.2f}" for v in vals) + f"   {sample[:34]}")
    head = " " * 44 + " ".join(f"{f[:3]}{m[0]}".rjust(5) for f, m in THEMES)
    return "\n".join([head] + rows), bad


# ---------------------------------------------------------------- canvas
CH = .6  # JetBrains Mono advance per em


def tw(s, size):
    return len(s) * size * CH


def cut(s, size, w):
    n = int(w / (size * CH) + 1e-6)
    return s if len(s) <= n else s[:max(n - 1, 0)].rstrip() + "…"


class Doc:
    def __init__(self, name, w=1280, h=800, theme=("moss", "dark"), title=""):
        self.name, self.w, self.h, self.t = name, w, h, THEMES[theme]
        self.dark = theme[1] == "dark"
        self.title = title or name
        self.o = []

    def c(self, token):
        return self.t.get(token, token)

    def raw(self, s):
        self.o.append(s)

    def layer(self, label):
        self.end()
        self.raw(f'<g inkscape:groupmode="layer" inkscape:label="{escape(label)}" id="{re.sub("[^a-z0-9]+", "-", label.lower())}-{len(self.o)}">')
        self._open = True

    _open = False

    def end(self):
        if self._open:
            self.raw("</g>")
        self._open = False

    # Scroll edge: shapes are cut at this y while drawing. No clipPath, because Qt viewers (Gwenview) ignore it.
    limit = float("inf")

    def rect(self, x, y, w, h, fill="none", r=0, stroke=None, sw=1, op=None, dash=None):
        if stroke:  # keep the border inside the box, like GPUI
            x, y, w, h, r = x + sw / 2, y + sw / 2, w - sw, h - sw, max(r - sw / 2, 0)
        a = f' stroke="{self.c(stroke)}" stroke-width="{sw}"' if stroke else ""
        if y >= self.limit:
            return
        if y + h > self.limit:  # cut: round top corners, open bottom edge
            b, r = self.limit, min(r, self.limit - y)
            self.raw(f'<path d="M{x:g} {b:g}V{y + r:g}a{r:g} {r:g} 0 0 1 {r:g} {-r:g}H{x + w - r:g}a{r:g} {r:g} 0 0 1 {r:g} {r:g}V{b:g}" fill="{self.c(fill)}"{a}/>')
            return
        a += f' fill-opacity="{op}"' if op is not None else ""
        a += f' stroke-dasharray="{dash}"' if dash else ""
        self.raw(f'<rect x="{x:g}" y="{y:g}" width="{w:g}" height="{h:g}" rx="{r:g}" fill="{self.c(fill)}"{a}/>')

    def text(self, x, y, s, fg="text", bg="panel", size=13, bold=False, anchor="start", w=None):
        """y = vertical centre of the line."""
        if w is not None:
            s = cut(s, size, w)
        if y + size * .5 > self.limit:  # a cut line of text is left out
            return tw(s, size)
        PAIRS.setdefault((fg, bg, "text"), s)
        b = ' font-weight="700"' if bold else ""
        a = f' text-anchor="{anchor}"' if anchor != "start" else ""
        self.raw(f'<text x="{x:g}" y="{y + size * .35:g}" font-size="{size}"{b}{a} fill="{self.c(fg)}" xml:space="preserve">{escape(s)}</text>')
        return tw(s, size)

    def para(self, x, y, s, w, fg="text", bg="panel", size=13, lh=20, bold=False, most=99):
        """Wrapped text; y = centre of the first line. Returns the height used."""
        n, lines, cur = int(w / (size * CH)), [], ""
        for word in s.split():
            if cur and len(cur) + 1 + len(word) > n:
                lines.append(cur)
                cur = word
            else:
                cur = f"{cur} {word}".strip()
        lines.append(cur)
        if len(lines) > most:
            lines = lines[:most]
            lines[-1] = lines[-1][:n - 1].rstrip(" .,") + "…"
        for i, l in enumerate(lines):
            self.text(x, y + i * lh, l, fg, bg, size, bold)
        return len(lines) * lh

    def scrollbar(self, x, y, h, start=0., size=.4):
        """6 px thumb, no track. Shown only when there is more to scroll."""
        self.rect(x, y + h * start, 6, h * size, "border_strong", 3)

    def card(self, x, y, w, h, title, note=""):
        """Dialog box: raised surface, title 16 bold, 20 px padding."""
        self.rect(x, y, w, h, "raised", 6, stroke="border_strong")
        self.text(x + 20, y + 28, title, "text", "raised", 16, True, w=w - 40 - (tw(note, 12) + 12 if note else 0))
        if note:
            self.text(x + w - 20, y + 28, note, "text_dim", "raised", 12, anchor="end")

    def poly(self, pts, fill):
        """Convex polygon, cut at `limit`."""
        out, b = [], self.limit
        for (x1, y1), (x2, y2) in zip(pts, pts[1:] + pts[:1]):
            if y1 <= b:
                out.append((x1, y1))
            if (y1 <= b) != (y2 <= b):
                out.append((x1 + (x2 - x1) * (b - y1) / (y2 - y1), b))
        if out:
            self.raw(f'<path d="M{"L".join(f"{x:.2f} {y:.2f}" for x, y in out)}z" fill="{fill}"/>')

    def path(self, d, stroke="text", bg="panel", sw=1.5, fill="none"):
        PAIRS.setdefault((stroke if stroke != "none" else fill, bg, "glyph"), "glyph")
        self.raw(f'<path d="{d}" fill="{self.c(fill)}" stroke="{self.c(stroke)}" stroke-width="{sw}" stroke-linecap="round" stroke-linejoin="round"/>')

    def save(self):
        self.end()
        svg = (f'<?xml version="1.0" encoding="UTF-8"?>\n<!-- {escape(self.title)}. Generated by build.py: edit kit.py / build.py, not this file. -->\n'
               f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" '
               f'width="{self.w}" height="{self.h}" viewBox="0 0 {self.w} {self.h}" '
               "font-family=\"'JetBrains Mono', monospace\" style=\"font-feature-settings:'calt' 0\">\n"
               f'<title>{escape(self.title)}</title>\n' + "\n".join(self.o) + "\n</svg>\n")
        (HERE / f"{self.name}.svg").write_text(svg)

    # ------------------------------------------------------------ icons (16 px box, centre cx/cy)
    def icon(self, name, cx, cy, fg="text", bg="panel", sw=1.5):
        if name == "grip":
            sw = 2.8  # six dots, each a zero-length stroke
        p = {
            "down": f"M{cx-4} {cy-2}l4 4l4 -4", "x": f"M{cx-4} {cy-4}l8 8m0 -8l-8 8",
            "check": f"M{cx-4.5} {cy}l3 3.5l6 -7",
            "search": f"M{cx+1.5} {cy+1.5}l4 4M{cx+3} {cy-1.5}a4.5 4.5 0 1 1 -9 0a4.5 4.5 0 1 1 9 0",
            "info": f"M{cx+6.5} {cy}a6.5 6.5 0 1 1 -13 0a6.5 6.5 0 1 1 13 0M{cx} {cy}v3M{cx} {cy-3}v.01",
            "alert": f"M{cx} {cy-6}l6.5 11.5h-13zM{cx} {cy-1.5}v3M{cx} {cy+3.6}v.01",
            "update": f"M{cx} {cy-6}v8m-3.5 -3.5l3.5 3.5l3.5 -3.5M{cx-5.5} {cy+5.5}h11",
            "grip": "".join(f"M{cx+dx} {cy+dy}v.01" for dx in (-2.5, 2.5) for dy in (-5, 0, 5)),
            "to_top": f"M{cx-5} {cy-5.5}h10M{cx} {cy+6}v-8m-3.5 3.5l3.5 -3.5l3.5 3.5",
            "list": "".join(f"M{cx-6} {cy+dy}v.01M{cx-2} {cy+dy}h8" for dy in (-4, 0, 4)),
        }[name]
        self.path(p, fg, bg, sw)

    def status(self, cls, cx, cy, bg="panel"):
        """Status glyph: shape carries the state, color only backs it up. 12 px."""
        if cls == "ok":
            self.path(f"M{cx+4.5} {cy}a4.5 4.5 0 1 1 -9 0a4.5 4.5 0 1 1 9 0z", "ok", bg, 1.5, "ok")
        elif cls == "off":
            self.path(f"M{cx+4.5} {cy}a4.5 4.5 0 1 1 -9 0a4.5 4.5 0 1 1 9 0z", "text_dim", bg)
        elif cls == "busy":
            self.path(f"M{cx+4.5} {cy}a4.5 4.5 0 1 1 -9 0a4.5 4.5 0 1 1 9 0z", "warn", bg)
            self.path(f"M{cx} {cy-4.5}a4.5 4.5 0 0 1 0 9z", "warn", bg, 1, "warn")
        else:
            self.icon("alert", cx, cy - .5, "error", bg)

    # ------------------------------------------------------------ widgets
    def ring(self, x, y, w, h, r=3):
        """Focus ring: 2 px `focus`, 2 px gap."""
        self.rect(x - 4, y - 4, w + 8, h + 8, r=r + 4, stroke="focus", sw=2)

    def button(self, x, y, label, kind="secondary", state="", w=None, bg="panel", icon=None, size=13, right=False):
        """28 px high. kind: primary | secondary | danger | ghost. state: hover | focus | pressed | disabled."""
        iw, wide = 20 if icon else 0, bool(w)
        w = w or round(tw(label, size) + 24 + iw)
        if right:
            x -= w
        fill, fg = {"primary": ("accent", "on_accent"), "secondary": ("control", "text"),
                    "danger": ("error", "on_error"), "ghost": (None, "text")}[kind]
        if state == "disabled":
            self.rect(x, y, w, 28, r=3, stroke="border")
            self.text(x + w / 2, y + 14, label, "text_dim", bg, size, anchor="middle")
            return w
        if state in ("hover", "pressed"):
            fill = {"primary": "accent_hover", "secondary": "control_hover", "danger": "error_hover", "ghost": "control"}[kind]
        if fill:
            self.rect(x, y, w, 28, fill, 3)
        if state == "pressed":
            self.rect(x, y, w, 28, r=3, stroke="border_strong", sw=2)
        if state == "focus":
            self.ring(x, y, w, 28)
        cx = x + 12
        if icon:
            self.icon(icon, cx + 6, y + 14, fg, fill or bg)
            cx += iw
        bold = kind in ("primary", "danger")
        if wide:
            self.text(x + w / 2, y + 14, label, fg, fill or bg, size, bold, "middle")
        else:
            self.text(cx, y + 14, label, fg, fill or bg, size, bold=bold)
        return w

    def checkbox(self, x, y, label="", on=False, state="", bg="panel", size=13):
        """16 px box in a 24 px high row; the label is part of the target. y = row centre."""
        off = state == "disabled"
        if state == "hover":
            self.rect(x - 4, y - 14, 16 + 8 + tw(label, size) + 8, 28, "control", 3)
            bg = "control"
        if on:
            self.rect(x, y - 8, 16, 16, "control" if off else "accent", 3)
            self.icon("check", x + 8, y, "text_dim" if off else "on_accent", "control" if off else "accent", 2)
        else:
            PAIRS.setdefault(("border_strong", bg if bg != "control" else "panel", "edge"), "checkbox")
            self.rect(x, y - 8, 16, 16, "bg", 3, stroke="border" if off else "border_strong", sw=1.5)
        if state == "focus":
            self.ring(x, y - 8, 16, 16)
        if label:
            self.text(x + 24, y, label, "text_dim" if off else "text", bg, size)

    def field(self, x, y, w, value="", placeholder="", state="", surface="panel", icon=None, clear=False):
        """28 px text input. state: hover | focus | error | disabled."""
        off = state == "disabled"
        edge = {"focus": "focus", "error": "error", "disabled": "border", "hover": "text_dim"}.get(state, "border_strong")
        if not off:
            PAIRS.setdefault((edge, surface, "edge"), "input edge")
        self.rect(x, y, w, 28, surface if off else "bg", 3, stroke=edge, sw=2 if state in ("focus", "error") else 1)
        fillbg = surface if off else "bg"
        tx = x + 10
        if icon:
            self.icon(icon, x + 15, y + 14, "text_dim", fillbg)
            tx = x + 30
        room = x + w - 10 - tx - (20 if clear else 0)
        n = self.text(tx, y + 14, value or placeholder, "text" if value and not off else "text_dim", fillbg, 13, w=room)
        if clear:
            self.icon("x", x + w - 16, y + 14, "text_dim", fillbg)
        if state == "focus":
            self.raw(f'<path d="M{tx + (n if value else 0) + 1:g} {y+7}v14" stroke="{self.c("accent")}" stroke-width="1.5"/>')

    def select(self, x, y, w, label, state="", set_=False):
        """Dropdown trigger. `set_`: a non-default value is active (check mark, bold)."""
        fill = "control_hover" if state in ("hover", "open") else "control"
        self.rect(x, y, w, 28, fill, 3)
        if state == "focus":
            self.ring(x, y, w, 28)
        tx = x + 10
        if set_:
            self.icon("check", tx + 5, y + 14, "text", fill, 2)
            tx += 16
        self.text(tx, y + 14, label, "text", fill, 13, bold=set_, w=x + w - 24 - tx)
        self.icon("down", x + w - 14, y + 14, "text", fill)

    def segmented(self, x, y, opts, sel, focus=None):
        """One choice of a few. Selected = olive fill, bold and a check mark."""
        for i, o in enumerate(opts):
            on = i == sel
            w = round(tw(o, 13) + 24 + (18 if on else 0))
            self.rect(x, y, w, 28, "olive" if on else "control", 3)
            if focus == i:
                self.ring(x, y, w, 28)
            tx = x + 12
            if on:
                self.icon("check", x + 16, y + 14, "on_olive", "olive", 2)
                tx += 18
            self.text(tx, y + 14, o, "on_olive" if on else "text", "olive" if on else "control", 13, on)
            x += w + 8
        return x

    def progress(self, x, y, w, frac, h=4):
        self.rect(x, y, w, h, "control", h / 2)
        if frac:
            self.rect(x, y, max(w * frac, h), h, "accent", h / 2)

    def busy(self, x, y, label, bg="panel"):
        n = self.text(x, y, label, "text_dim", bg)
        for i, o in enumerate((1, .7, .4)):
            self.raw(f'<circle cx="{x + n + 13 + i * 10:g}" cy="{y:g}" r="3" fill="{self.c("accent")}" fill-opacity="{o}"/>')

    def toast(self, x, y, lines, error=False, w=320):
        h = 24 + 18 * len(lines)
        self.rect(x, y, w, h, "raised", 6, stroke="error" if error else "border_strong", sw=1.5 if error else 1)
        self.icon("alert" if error else "info", x + 20, y + 21, "error" if error else "text_dim", "raised")
        for i, l in enumerate(lines):
            self.text(x + 38, y + 21 + 18 * i, l, "text", "raised", 13)
        self.icon("x", x + w - 20, y + 21, "text_dim", "raised")
        return h

    def tooltip(self, x, y, s):
        self.rect(x, y, tw(s, 12) + 16, 24, "raised", 3, stroke="border_strong")
        self.text(x + 8, y + 12, s, "text", "raised", 12)


# ---------------------------------------------------------------- shell
def _template():
    s = (HERE.parent / "ui-template-v2.svg").read_text()
    return {i: re.search(r'\sd="([^"]*)"', s[s.index(f'id="{i}"'):]).group(1) for i in ("path285", "wordmark")}


TPL = _template()
# Footer wording for a stopped download queue.
REASONS = {"unreachable": "Could not reach RomM", "token": "RomM rejected the API token", "roms": "ROMs folder cannot be used",
           "disk": "The disk is full", "server": "Queued from another RomM address"}
TABS = [("Library", "olive", "on_olive"), ("Settings", "yellow", "ink"), ("Activity", "orange", "ink")]


class Shell(Doc):
    """The window: stripes, header, tab bar, footer. Geometry rules are the comment in ui-template-v2.svg."""
    PANEL_W = 284
    # route=None: no tab is active (the Downloads screen is opened from the footer)

    def __init__(self, *a, route=0, detail=False, tabs=None, **k):
        super().__init__(*a, **k)
        W, H = self.w, self.h
        # Bottom arms shorten below 1280 so the footer keeps room: factor 1 at 1280, .45 at 820.
        self.k = max(.45, min(1, .45 + .55 * (W - 820) / 460))
        self.x0, self.x1 = 68, W - 68
        self.fx1 = W - 56 - 239 * self.k - 6.67 - 12       # footer content right edge
        self.top, self.bot = 104, H - 60
        self.route = route
        self.cx1 = self.x1 - (self.PANEL_W + 12 if detail else 0)  # main content right edge
        self.layer("background")
        self.rect(0, 0, W, H, "bg", 6)
        self.layer("bars")
        self.rect(56, 12, W - 78.67, 40, "panel", 6)
        self.rect(68, 60, W - 136, 36, "panel", 6)
        self.rect(22.67, H - 52, W - 78.67, 40, "panel", 6)
        self.detail = detail
        self.tabs(tabs)
        self.layer("content")
        self.rect(self.x0, self.top, self.cx1 - self.x0, self.bot - self.top, "panel", 6)
        if detail:
            self.rect(self.cx1 + 12, self.top, self.PANEL_W, self.bot - self.top, "panel", 6)

    def tabs(self, state=None):
        """state: {index: 'hover' | 'focus'}"""
        self.layer("tabs")
        state = state or {}
        x = 71
        for i, (label, fill, fg) in enumerate(TABS):
            on, st = i == self.route, state.get(i)
            if on:
                self.raw(f'<path d="M{x} 110V66a3 3 0 0 1 3 -3h64a3 3 0 0 1 3 3v44z" fill="{self.c(fill)}"/>')
            else:
                self.rect(x, 63, 70, 33 if st == "hover" else 30, fill, 3)
            if st == "focus":
                self.ring(x, 63, 70, 30)
            self.text(x + 35, 78, label, fg, fill, 12, on, "middle")
            x += 86
        self.button(self.x1 - 4, 64, "Upload…", right=True, state=state.get("upload", ""))

    def stripes(self):
        """Painted last, above the dialog backdrop: frame and window controls stay live."""
        W, H, c = self.w, self.h, self.c
        self.layer("stripes")
        self.raw(f'<circle cx="147.05" cy="24.74" r="20.29" fill="{self.c("yellow")}"/>')
        left = lambda col, d: self.raw(f'<path d="{d}" fill="none" stroke="{c(col)}" stroke-width="13.3333" stroke-linecap="round"/>')
        seam = lambda col, d: self.raw(f'<path d="{d}" fill="none" stroke="{c(col)}"/>')
        o_y, y_y, r_y = H - 18.6667, H - 42.6667, H - 66.6667
        left("orange", f"M49.3333 {r_y}V52c0 -3.6819 2.9848 -6.6667 6.6667 -6.6667h262.6455")
        seam("orange", f"M42.6667 {r_y}V52C42.6667 44.6362 48.6362 38.6667 56 38.6667H214")
        self.raw(f'<path fill="{c("yellow")}" d="M215.35 25.3333H56C41.2724 25.3333 29.3333 37.2724 29.3333 52V{y_y}a6.6667 6.6667 0 0 0 13.3333 0V52C42.6667 44.6362 48.6362 38.6667 56 38.6667H213.24Z"/>')
        self.raw(f'<path id="wordmark" fill="{c("accent")}" d="{TPL["wordmark"]}"/>')
        seam("yellow", f"M29.3333 {y_y}V52C29.3333 37.2724 41.2724 25.3333 56 25.3333H130")
        frog = re.sub(r"\b781\.33333\b", f"{o_y:.5f}", TPL["path285"])
        frog = re.sub(r"(?<![\d.])788(?![\d.])", f"{H - 12}", frog)
        self.raw(f'<path id="frog-and-olive" fill="{c("olive")}" d="{frog}"/>')
        k = self.k
        self.raw(f'<g transform="rotate(180 {W / 2:g} {H / 2:g})">')
        left("olive", f"M22.6667 {o_y}V52C22.6667 33.5905 37.5905 18.6667 56 18.6667h{239 * k:.2f}")
        seam("olive", f"M29.3333 {y_y}V52C29.3333 37.2724 41.2724 25.3333 56 25.3333h{172.83 * k:.2f}")
        left("yellow", f"M36 {y_y}V52C36 40.9543 44.9543 32 56 32h{172.83 * k:.2f}")
        seam("yellow", f"M42.6667 {r_y}V52C42.6667 44.6362 48.6362 38.6667 56 38.6667h{106.67 * k:.2f}")
        left("orange", f"M49.3333 {r_y}V52c0 -3.6819 2.9848 -6.6667 6.6667 -6.6667h{106.67 * k:.2f}")
        self.raw("</g>")
        self.controls()

    def controls(self, state=None):
        d = self.w - 1280
        self.path(f"M{1254.33 + d} 21l6 6m0 -6l-6 6", "on_olive", "olive", 1.75)
        self.path(f"M{1240.88 + d} 49.56l3.125 -3.125l3.125 3.125", "ink", "yellow", 1.75)
        self.path(f"M{1227.54 + d} 70.44l3.125 3.125l3.125 -3.125", "ink", "orange", 1.75)

    # header slot: x 336 .. W-68
    def update(self, kind, y=12, x1=None):
        x1 = x1 or self.x1
        compact = x1 - 336 < 600
        cy, x = y + 20, x1
        err = "error" if kind == "failed" else "text"
        msg = {"available": "v1.3.0 available", "prerelease": "v1.4.0-rc1 available (pre-release)",
               "blocked": "v1.3.0 available", "queued": "v1.3.0 installs after the downloads",
               "downloading": "Downloading update… 42%", "ready": "Restart to finish the update",
               "failed": "Update failed: could not reach github.com"}[kind]
        hint = "Downloads are running." if kind == "blocked" and not compact else ""
        btn = {"available": ["Later", "Update"], "prerelease": ["Later", "Update"], "blocked": ["Later", "Queue update"],
               "queued": ["Later"], "downloading": [], "ready": ["Later", "Restart now"], "failed": ["Later", "Try again"]}[kind]
        for i, b in enumerate(btn):
            x -= self.button(x, y + 6, b, "ghost" if b == "Later" else "secondary", right=True) + (4 if i == 0 else 12)
        if kind == "downloading":
            self.progress(x - 120, cy - 2, 120, .42)
            x -= 132
        room = x - 336 - 24
        s = cut(msg, 13, room)
        n = tw(s, 13)
        if hint:
            x -= tw(hint, 12)
            self.text(x, cy, hint, "text_dim", "panel", 12)
            x -= 12
        self.text(x - n, cy, s, err, "panel", 13)
        self.icon("alert" if kind == "failed" else "update", x - n - 14, cy, "error" if kind == "failed" else "accent")

    # footer: x 68 .. fx1
    def footer(self, dl="none", lamp="ok", sync="watching", y=None, x1=None, state=None, downloads=None, selected=False, reason=None):
        """downloads: label of the button that opens or closes the Downloads screen; it switches to that screen's
        left group, where `selected` and `reason` (a key of REASONS) apply."""
        y = self.h - 52 if y is None else y
        x1 = self.fx1 if x1 is None else x1
        st = state or {}
        x, cy = 68, y + 20
        compact = x1 - x < 720
        # right group
        cls = {"off": "off", "starting": "busy", "watching": "ok", "pushing": "busy", "error": "error"}[sync]
        label = "Sync" if compact else f"Sync {sync}"
        w = round(tw(label, 12) + 40)
        r = x1 - w
        fill = "control_hover" if st.get("sync") == "hover" else "control"
        self.rect(r, y + 6, w, 28, fill, 3)
        if st.get("sync") == "focus":
            self.ring(r, y + 6, w, 28)
        self.status(cls, r + 16, cy, fill)
        self.text(r + 28, cy, label, "text", fill, 12)
        ltxt = {"ok": "RomM connected", "busy": "Checking RomM…", "off": "RomM not checked", "error": "RomM error"}[lamp]
        w = 28 if compact else round(tw(ltxt, 12) + 34)
        r -= 8 + w
        if st.get("lamp") == "focus":
            self.ring(r, y + 6, w, 28)
        self.status(lamp, r + 14, cy)
        if not compact:
            self.text(r + 26, cy, ltxt, "text_dim", "panel", 12)
        r -= 16
        # left group
        if downloads:
            self.download_group(dl, x, r, y, downloads, selected, reason, st.get("downloads", ""))
        elif dl == "none":
            self.text(x, cy, "Select games to download", "text_dim", "panel", 12, w=r - x)
        elif dl == "leftover":
            n = self.text(x, cy, "3 queued, continue at the next start", "text_dim", "panel", 12, w=r - x - 110)
            self.button(x + n + 12, y + 6, "Cancel all")
        elif dl in ("idle", "done", "failed", "cancelled"):
            x += self.button(x, y + 6, "Download (3)", "primary") + 8
            x += self.button(x, y + 6, "Remove (2)") + 16
            s = {"idle": "", "done": "4 downloaded, 2 already local", "failed": "1 failed, 4 downloaded", "cancelled": "Download cancelled"}[dl]
            if dl == "failed":
                self.status("error", x + 7, cy)
                x += 20
            if s:
                n = self.text(x, cy, s, "error" if dl == "failed" else "text_dim", "panel", 12, w=r - x - (80 if dl == "failed" else 0))
                if dl == "failed":
                    self.button(x + n + 8, y + 6, "Details", "ghost", size=12)
        else:
            many = dl == "queued"
            if many:
                r -= self.button(r, y + 6, "Cancel all", right=True) + 8
            can = dl != "cancelling"
            r -= self.button(r, y + 6, "Cancel" if can else "Cancelling…", state="" if can else "disabled", right=True) + 16
            w = r - x
            unknown = dl == "unknown"
            num = "12.0 MB · 1.2 MB/s" if unknown else ("12.0 / 40.0 MB" if w < 380 else "12.0 / 40.0 MB · 1.2 MB/s")
            if many and w >= 330:
                num += " · 3 queued"
            if w < 250:
                num = "30%"
            self.progress_block(x, r, y, "2/5 Frog Quest", num, None if unknown else .3)

    def progress_block(self, x, r, y, name, num, frac):
        """Footer progress from x to r: name, numbers, bar. frac None: unknown size, a moving segment."""
        w = r - x
        self.text(x, y + 14, name, "text", "panel", 12, w=w - tw(num, 12) - 12)
        self.text(r, y + 14, num, "text_dim", "panel", 12, anchor="end")
        self.progress(x, y + 27, w, frac or 0)
        if frac is None:
            self.rect(x + w * .35, y + 27, w * .3, 4, "accent", 2)

    def download_group(self, dl, x, r, y, label, selected, reason, state):
        """Left footer group with the Downloads button. x .. r is the room left of the lamp.
        dl: none | idle | done | failed | cancelled | run | unknown | cancelling | paused | stopped."""
        cy = y + 20
        buttons = [("Download (3)", "primary", "")] if selected else []
        if selected and dl not in ("run", "unknown", "cancelling"):
            buttons.append(("Remove (2)", "secondary", ""))
        running = dl in ("run", "unknown", "cancelling")
        text = {"none": "Select games to download", "done": "4 downloaded, 2 already local", "failed": "1 failed, 4 downloaded",
                "cancelled": "Download cancelled", "paused": "Paused · 6 left", "stopped": REASONS.get(reason, "")}.get(dl, "")
        if dl in ("idle", "done", "failed", "cancelled") and not buttons:
            buttons = [("Download (3)", "primary", ""), ("Remove (2)", "secondary", "")]
        action = []  # right of the text, before the Downloads button
        if running and not selected:
            action = [("Cancelling…", "secondary", "disabled") if dl == "cancelling" else ("Cancel", "secondary", "")]
        elif dl == "paused" and not selected:
            action = [("Resume", "secondary", "")]
        elif dl == "stopped" and not selected and reason != "server":
            action = [("Try again", "secondary", "")]
        width = lambda b: round(tw(b[0], 13) + 24)
        icon = "alert" if dl in ("failed", "stopped") else None
        if running:  # the name and the percent are the least the progress block can show
            need = tw("6 left · Star Ferry", 12) + 12 + tw("12.0 MB" if dl == "unknown" else "62%", 12)
        else:
            need = tw(text, 12) + (20 if icon else 0)
        need += sum(width(b) + 8 for b in buttons + action) + 8
        # Without room for the label the button shows the list icon, with the label as tooltip.
        if need + round(tw(label, 13) + 24) > r - x:
            r -= 28
            fill = "control_hover" if state == "hover" else "control"
            self.rect(r, y + 6, 28, 28, fill, 3)
            self.icon("list", r + 14, cy, "text", fill)
        else:
            r -= self.button(r, y + 6, label, state=state, right=True)
        r -= 8
        for b in action:
            r -= self.button(r, y + 6, b[0], b[1], b[2], right=True) + 8
        if running:
            for b in buttons:
                r -= self.button(r, y + 6, b[0], b[1], b[2], right=True) + 8
            r -= 8
            w, unknown = r - x, dl == "unknown"
            num = "12.0 MB · 4.0 MB/s" if unknown else "62% · 4.0 MB/s"
            if tw("6 left · Star Ferry" + num, 12) + 12 > w:
                num = "12.0 MB" if unknown else "62%"
            self.progress_block(x, r, y, "6 left · Star Ferry", num, None if unknown else .62)
            return
        for b in buttons:
            x += self.button(x, y + 6, b[0], b[1]) + 8
        if buttons:
            x -= 2  # 6 px to the text: "1 failed, 4 downloaded" stays whole at 820 px
        color = "error" if icon else "text_dim"
        if icon:
            self.icon(icon, x + 7, cy, "error")
            x += 20
        if text:
            self.text(x, cy, text, color, "panel", 12, w=r - x)

    def ghost_gallery(self):
        """Neutral stand-in for a screen: this file is about the frame."""
        x0, x1 = self.x0 + 16, self.cx1 - 16
        self.rect(x0, self.top + 14, x1 - x0, 64, "bg", 3)
        self.text((x0 + x1) / 2, self.top + 46, "Search, filter and sort (next step)", "text_dim", "bg", 12, anchor="middle")
        n = int((x1 - x0 + 12) // 162)
        y = self.top + 92
        while y < self.bot - 20:
            for i in range(n):
                self.rect(x0 + i * 162, y, 150, min(200, self.bot - 12 - y), "bg", 6)
            y += 240

    def backdrop(self):
        self.layer("dialog backdrop")
        self.rect(0, 0, self.w, self.h, "#000000", 6, op=.6)

    def dialog(self, w, h):
        """Backdrop, then the centred box position. Fits inside the frame: width W-160, height H-120 at most, so it stays clear of the stripes."""
        self.backdrop()
        self.layer("dialog")
        w, h = min(w, self.w - 160), min(h, self.h - 120)
        return round((self.w - w) / 2), round((self.h - h) / 2), w, h
