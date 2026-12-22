"""Writes the mockups next to this file and measures contrast. Usage: python3 build.py [--png DIR]"""
import subprocess
import sys

import screens
from kit import HERE, PROPOSED, THEMES, Doc, Shell, check

docs = []


def done(d):
    d.save()
    docs.append(d.name)


def shell(name, w=1280, h=800, theme=("moss", "dark"), **k):
    s = Shell(name, w, h, theme, detail=k.pop("detail", True), tabs=k.get("tabs"), title="Shell")
    s.ghost_gallery()
    if s.cx1 < s.x1:
        s.text((s.cx1 + 12 + s.x1) / 2, s.h / 2, "Detail panel", "text_dim", anchor="middle")
    s.layer("footer")
    s.footer(k.get("dl", "idle"), k.get("lamp", "ok"), k.get("sync", "watching"))
    if k.get("update"):
        s.layer("update banner")
        s.update(k["update"])
    if k.get("toasts"):
        s.layer("toasts")
        x, y = s.cx1 - 12 - 320, s.top + 92
        y += s.toast(x, y, ["Pull failed: could not reach", "romm.local. Check the connection", "in Settings."], True) + 8
        s.toast(x, y, ["Uploaded Frog Quest"])
    if k.get("dialog"):
        x, y, w, h = s.dialog(520, 212)
        s.card(x, y, w, h, "Dialog title")
        s.text(x + 20, y + 72, "Body text on the raised surface. Errors appear", "text", "raised")
        s.text(x + 20, y + 92, "here, next to what failed.", "text", "raised")
        s.text(x + 20, y + 120, "Secondary text", "text_dim", "raised", 12)
        r = x + 520 - 20
        r -= s.button(r, y + 164, "Main action", "primary", "focus", right=True, bg="raised") + 12
        s.button(r, y + 164, "Cancel", right=True, bg="raised")
    s.stripes()
    done(s)


def shell_states():
    s = Shell("shell-states", 1280, 1160, title="Shell states")
    s.o.clear()
    s._open = False
    s.rect(0, 0, 1280, 1160, "bg")
    y = 24

    def head(t):
        nonlocal y
        s.text(24, y, t, "accent", "bg", 13, True)
        y += 20
    head("Tabs: hover (Settings), focus (Activity), active (Library)")
    s.raw(f'<g transform="translate(0 {y - 60})">')
    s.rect(68, 60, 1144, 36, "panel", 6)
    s.route = 0
    s.tabs({1: "hover", 2: "focus", "upload": "focus"})
    s.end()
    s.rect(68, 104, 1144, 20, "panel", 6)
    s.raw("</g>")
    y += 88
    head("Update banner, in the empty part of the header (x 336 to 1212)")
    for k in ("available", "prerelease", "blocked", "queued", "downloading", "ready", "failed"):
        s.rect(336 - 12, y, 1212 - 336 + 24, 40, "panel", 6)
        s.text(24, y + 20, k, "text_dim", "bg", 12)
        s.update(k, y, 1212)
        y += 46
    y += 14
    head("Footer at 1280 px (content x 68 to 966)")
    rows = [("none", "off", "off", "nothing selected"), ("idle", "ok", "watching", "3 selected"), ("run", "ok", "pushing", "running"),
            ("unknown", "ok", "watching", "size unknown"), ("queued", "busy", "watching", "running + queue"),
            ("cancelling", "ok", "starting", "cancelling"), ("failed", "error", "error", "finished, failed"), ("done", "ok", "watching", "finished"),
            ("cancelled", "ok", "watching", "cancelled"), ("leftover", "ok", "watching", "cancelled, queue left")]
    for dl, lamp, sync, note in rows:
        s.rect(56, y, 922, 40, "panel", 6)
        s.footer(dl, lamp, sync, y, 966)
        s.text(996, y + 20, note, "text_dim", "bg", 12)
        y += 46
    y += 14
    head("Footer at the 820 px minimum (content x 68 to 638)")
    for dl, lamp, sync, note in (rows[1], rows[4], rows[6]):
        s.rect(56, y, 594, 40, "panel", 6)
        s.footer(dl, lamp, sync, y, 638)
        s.text(668, y + 20, note, "text_dim", "bg", 12)
        y += 46
    s.h = y + 10
    done(s)


def widgets(name, theme):
    d = Doc(name, 1280, 800, theme, "Shared widgets")
    d.rect(0, 0, 1280, 800, "bg")
    d.rect(16, 16, 1248, 768, "panel", 6)

    def head(x, y, t):
        d.text(x, y, t, "accent", "panel", 13, True)
    head(40, 44, "Buttons")
    cols = ["", "hover", "focus", "pressed", "disabled"]
    for i, c in enumerate(cols):
        d.text(150 + i * 128, 72, c or "default", "text_dim", "panel", 12)
    for j, (k, l) in enumerate([("primary", "Download"), ("secondary", "Browse…"), ("danger", "Remove"), ("ghost", "Later")]):
        d.text(40, 104 + j * 44, k, "text_dim", "panel", 12)
        for i, c in enumerate(cols):
            d.button(150 + i * 128, 90 + j * 44, l, k, c)
    head(40, 292, "Checkbox")
    for i, c in enumerate(["", "hover", "focus", "disabled"]):
        d.text(150 + i * 160, 316, c or "default", "text_dim", "panel", 12)
        d.checkbox(150 + i * 160, 342, "Unchecked", False, c)
        d.checkbox(150 + i * 160, 376, "Checked", True, c)
    head(40, 424, "Text input")
    for i, (c, v) in enumerate([("", ""), ("hover", "http://romm.local"), ("focus", "http://romm.local"), ("disabled", "http://romm.local")]):
        x = 150 + (i % 2) * 320
        y = 440 + (i // 2) * 56
        d.text(x, y, c or "empty, with placeholder", "text_dim", "panel", 12)
        d.field(x, y + 12, 296, v, "http://romm.local:8080", c)
    d.text(150, 552, "error, message below", "text_dim", "panel", 12)
    d.field(150, 564, 296, "/mnt/roms", "", "error")
    d.text(150, 604, "This folder is not writable. Choose another one.", "error", "panel", 12)
    d.text(470, 552, "search, with clear button", "text_dim", "panel", 12)
    d.field(470, 564, 296, "zelda", "", "", icon="search", clear=True)
    head(40, 644, "Progress")
    d.text(150, 644, "known size", "text_dim", "panel", 12)
    d.progress(150, 662, 296, .3)
    d.text(470, 644, "unknown size: moving segment", "text_dim", "panel", 12)
    d.progress(470, 662, 296, 0)
    d.rect(470 + 100, 662, 90, 4, "accent", 2)
    head(40, 704, "Busy")
    d.busy(150, 704, "Loading library…")
    d.busy(470, 704, "Scan running…")
    head(40, 744, "Tooltip")
    d.tooltip(150, 732, "romm.local: connected")

    X = 860
    head(X, 44, "Dropdown")
    d.text(X, 72, "default", "text_dim", "panel", 12)
    d.select(X, 84, 176, "All platforms")
    d.text(X + 192, 72, "value set", "text_dim", "panel", 12)
    d.select(X + 192, 84, 176, "SNES", set_=True)
    d.text(X, 132, "focus", "text_dim", "panel", 12)
    d.select(X, 144, 176, "Sort: Name A–Z", "focus")
    d.text(X + 192, 132, "open", "text_dim", "panel", 12)
    d.select(X + 192, 144, 176, "All platforms", "open")
    mx, my = X + 128, 176
    d.rect(mx, my, 240, 156, "raised", 6, stroke="border_strong")
    for i, (n, c) in enumerate([("All platforms", 412), ("Game Boy Advance", 96), ("Nintendo 64", 41), ("PlayStation 2", 158), ("SNES", 117)]):
        y = my + 6 + i * 28
        bg = "raised"
        if i == 1:
            d.rect(mx + 6, y, 228, 28, "control", 3)
            bg = "control"
        if i == 0:
            d.icon("check", mx + 18, y + 14, "text", bg, 2)
        d.text(mx + 32, y + 14, n, "text", bg, 13, i == 0)
        d.text(mx + 226, y + 14, str(c), "text" if i == 1 else "text_dim", bg, 12, anchor="end")
    head(X, 368, "Segmented choice")
    d.segmented(X, 384, ["System", "Light", "Dark"], 0, focus=1)
    head(X, 448, "Status glyphs: shape + word, never color alone")
    for i, (c, l) in enumerate([("off", "Off"), ("busy", "Busy"), ("ok", "Ok"), ("error", "Error")]):
        d.status(c, X + 8 + i * 90, 474)
        d.text(X + 22 + i * 90, 474, l, "text_dim", "panel", 12)
    head(X, 520, "Toasts")
    h = d.toast(X, 536, ["Save sync is on"])
    d.toast(X, 536 + h + 8, ["Pull failed: could not reach", "romm.local. Check the connection", "in Settings."], True)
    head(X, 700, "Type: 16 title, 13 body, 12 secondary")
    d.text(X, 724, "Title 16 bold", "text", "panel", 16, True)
    d.text(X + 160, 725, "Body 13", "text", "panel", 13)
    d.text(X + 250, 725, "Secondary 12", "text_dim", "panel", 12)
    done(d)


shell("shell")
shell("shell-busy", dl="queued", sync="pushing", update="blocked", toasts=True)
shell("shell-dialog", dl="run", dialog=True)
shell("shell-light", theme=("moss", "light"), update="available")
shell("shell-min", 820, 600, update="available")
shell("shell-min-busy", 820, 600, dl="queued", update="blocked", toasts=True)
shell_states()
widgets("widgets", ("moss", "dark"))
widgets("widgets-light", ("moss", "light"))

screens.build(done)

report, bad = check()
print(report)
print("\nproposed tokens")
for (f, m), t in THEMES.items():
    print(f"{f:9}{m:6}", " ".join(f"{p}={t[p]}" for p in PROPOSED))
print(f"\n{bad} failing pair(s), {len(docs)} files")
if "--png" in sys.argv:
    out = sys.argv[sys.argv.index("--png") + 1]
    for n in docs:
        subprocess.run(["inkscape", f"{HERE}/{n}.svg", "-o", f"{out}/{n}.png"], check=True, stderr=subprocess.DEVNULL)
sys.exit(bool(bad))
