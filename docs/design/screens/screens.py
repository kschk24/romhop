"""The screens inside the shell. Each function draws one screen; *_states draw a sheet of the other states."""
import math

from kit import FAMILIES, THEMES, Doc, Shell, tw

GAMES = ["Moss Runner", "Frog Quest (USA)", "Lantern Bay", "Pixel Harbor", "Night Courier", "Turbo Marsh GP", "Echo Valley II",
         "Paper Kingdom", "Star Ferry", "Copper Gears", "Tide Breakers", "Owl Detective", "Quiet Orbit", "Red Canyon Rally",
         "Clockwork Garden", "Sable Fortress", "Wind Atlas", "Ivory Maze", "Rust & Thunder", "Glass Archer"]
PLATS = ["SNES", "Game Boy Advance", "Nintendo 64", "PlayStation 2", "SNES", "Mega Drive"]
ART = [("#5b6b8c", "#c9b27c"), ("#7a4b52", "#d9a48f"), ("#3f6f6a", "#b7cf9a"), ("#6a5a86", "#cfa9c4"), ("#8a6a3c", "#e0cf9a"), ("#44607a", "#9cc0c9")]


def cover(d, x, y, w, h, i):
    """Placeholder art: two flat shapes, no real game art."""
    a, b = ART[i % len(ART)]
    d.rect(x, y, w, h, a, 6)
    k = i % 3
    if k == 0:
        d.poly([(x + w * (.5 + .28 * math.cos(t * math.pi / 36)), y + h * .5 + w * .28 * math.sin(t * math.pi / 36)) for t in range(72)], b)
    elif k == 1:
        d.poly([(x + w * .16, y + h * .74), (x + w * .5, y + h * .3), (x + w * .84, y + h * .74)], b)
    else:
        for j in range(3):
            d.rect(x + w * .18, y + h * (.36 + j * .13), w * (.64 - j * .16), h * .06, b, 3)


def tile(d, x, y, w, i, state="", selected=False, downloaded=False, art="cover", name=None, plat=None):
    ch = round(w * 4 / 3)
    d.rect(x, y, w, ch + 32, "raised", 6)
    if art == "cover":
        cover(d, x, y, w, ch, i)
    else:
        d.rect(x, y, w, ch, "bg", 6)
        d.text(x + w / 2, y + ch / 2, "Loading…" if art == "loading" else "No cover", "text_dim", "bg", 12, anchor="middle")
    p = plat or PLATS[i % len(PLATS)]
    pw = min(tw(p, 12) + 12, w - 12)
    d.rect(x + 6, y + 6, pw, 20, "raised", 3)
    d.text(x + 12, y + 16, p, "text", "raised", 12, w=pw - 12 + .1)
    if downloaded:
        d.rect(x + w - 6 - 84, y + ch - 26, 84, 20, "ok", 3)
        d.text(x + w - 6 - 42, y + ch - 16, "Downloaded", "bg", "ok", 12, anchor="middle")
    d.checkbox(x + 8, y + ch + 16, "", selected, bg="raised")
    d.text(x + 32, y + ch + 16, name or GAMES[i % len(GAMES)], "text", "raised", 12, w=w - 38)
    if selected:
        d.rect(x, y, w, ch + 32, r=6, stroke="accent", sw=2)
    elif state == "hover":
        d.rect(x, y, w, ch + 32, r=6, stroke="border_strong", sw=2)
    if state == "focus":
        d.ring(x, y, w, ch + 32, 6)


def grid(d, x0, x1, y, bot, sel=(), local=()):
    """Tiles grow from 150 px so a row always fills the width."""
    n = max(1, int((x1 - x0 + 12) // 162))
    w = (x1 - x0 - 12 * (n - 1)) / n
    rh = round(w * 4 / 3) + 32 + 12
    d.limit = bot
    i, yy = 0, y
    while yy < bot:
        for c in range(n):
            tile(d, x0 + c * (w + 12), yy, w, i, selected=i in sel, downloaded=i in local)
            i += 1
        yy += rh
    d.limit = math.inf
    return n


def filterbar(d, x0, x1, y, search="", platform=None, region=None, count="412 games", nsel=0, busy=None, only=False):
    w = x1 - x0
    compact = w < 720
    if compact:
        # below 480 px the platform moves into the Filters menu, so search keeps a usable width
        pw = 140 if w >= 480 else 0
        d.field(x0, y, w - 144 - 8 - (pw + 8 if pw else 0), search, "Search games", icon="search", clear=bool(search))
        if pw:
            d.select(x1 - 144 - 8 - pw, y, pw, platform or "Platform", set_=bool(platform))
        d.select(x1 - 144, y, 144, "Filters (1)" if region else "Filters", set_=bool(region))
    else:
        x = x1 - 146
        d.checkbox(x + 4, y + 14, "Downloaded only", only, size=13)
        x -= 8 + 144
        d.select(x, y, 144, "Languages")
        x -= 8 + 144
        d.select(x, y, 144, f"Regions ({region})" if region else "Regions", set_=bool(region))
        x -= 8 + 176
        d.select(x, y, 176, platform or "All platforms", set_=bool(platform))
        d.field(x0, y, x - 8 - x0, search, "Search games", icon="search", clear=bool(search))
    y += 36
    if busy:
        d.busy(x0, y + 14, busy)
    else:
        s = f"{nsel} selected" if compact and nsel else count + (f" · {nsel} selected" if nsel else "")
        x = x0 + d.text(x0, y + 14, s, "text_dim", "panel", 12) + 12
        if not count.startswith("0 "):
            x += d.button(x, y, "Select all", "ghost", size=12) + 4
        if nsel:
            d.button(x, y, "Clear" if compact else "Clear selection", "ghost", size=12)
    sw = 116 if compact else 176
    d.select(x1 - sw, y, sw, "Name A–Z" if compact else "Sort: Name A–Z")
    return y + 28 + 12


LONG = ("A tree frog crosses a flooded valley to bring the lanterns back before the first frost. Hop between reeds, trade seeds "
        "with herons and rebuild the mill one gear at a time. Nights are short, so plan each route with care and keep an eye on the "
        "water. Every region hides a second path that only opens in the rain, and the old ferry runs again once you find its bell. "
        "Play alone or with a friend.")


def detail(d, x, y, h, state="local"):
    """state: local | remote | loading | failed | nosummary | expanded"""
    W = Shell.PANEL_W
    ix, iw = x + 16, W - 32
    title = {"nosummary": "Lantern Bay", "failed": "Paper Kingdom", "loading": "Moss Runner", "long": ""}.get(state, "Frog Quest: The Long Way Round")
    hh = d.para(ix, y + 26, title, iw - 32, size=16, lh=22, bold=True, most=3)
    d.icon("x", x + W - 24, y + 26, "text_dim")
    yy = y + 26 + hh + 6
    rows = [("Platform", "SNES"), ("Regions", "USA, Europe"), ("Languages", "English, German, French")]
    if state in ("local", "remote", "expanded", "nosummary"):
        rows += [("Size", "3.4 MB"), ("Year", "1994"), ("Genres", "Adventure")]
    for k, v in rows:
        d.text(ix, yy, k, "text_dim", "panel", 12)
        yy += d.para(ix + 84, yy, v, iw - 84, lh=18) + 6
    yy += 10
    acts = {"local": ["Pull savegames", "Open in RomM", "Open containing folder", "Remove from library"],
            "expanded": ["Pull savegames", "Open in RomM", "Open containing folder", "Remove from library"],
            "remote": ["Download", "Open in RomM"], "nosummary": ["Download", "Open in RomM"],
            "loading": ["Download"], "failed": ["Pull savegames", "Open containing folder", "Remove from library"]}[state]
    foot = y + h - 16 - 36 * len(acts) + 8 - (8 if "Remove from library" in acts else 0)
    if state == "loading":
        d.busy(ix, yy, "Loading details…")
    elif state == "failed":
        d.icon("alert", ix + 7, yy, "error")
        d.text(ix + 22, yy, "Details not loaded.", "error")
        d.button(ix, yy + 18, "Try again")
    elif state != "nosummary":
        room = int((foot - 24 - yy - 30) // 20)
        most = 99 if state == "expanded" else 10
        if state == "expanded" or room < 10 and h < 500:
            d.limit = foot - 16
            n = d.para(ix, yy, LONG + " " + LONG, iw - 8, "text_dim", most=most)
            d.limit = math.inf
            d.scrollbar(x + W - 10, y + 26 + hh, foot - y - hh - 46, 0, .6)
        else:
            n = d.para(ix, yy, LONG, iw, "text_dim", most=min(most, room))
            d.button(ix - 12, yy + n - 6, "Show more", "ghost")
    d.rect(x, foot - 13, W, 1, "border")
    yy = foot
    for a in acts:
        if a == "Remove from library":
            yy += 8
            d.text(ix + iw / 2, yy + 14, "Remove from library…", "error", anchor="middle")
        else:
            primary = a == "Download"
            d.rect(ix, yy, iw, 28, "accent" if primary else "control", 3)
            d.text(ix + iw / 2, yy + 14, a, "on_accent" if primary else "text", "accent" if primary else "control", bold=primary, anchor="middle")
        yy += 36


def gallery(done, name, w=1280, h=800, theme=("moss", "dark"), panel=True, sel=(1, 4, 7), dl="idle"):
    s = Shell(name, w, h, theme, detail=panel, title="Gallery")
    x0, x1 = s.x0 + 16, s.cx1 - 16
    y = filterbar(s, x0, x1, s.top + 14, nsel=len(sel))
    grid(s, x0, x1, y, s.bot - 1, sel, (0, 4, 5, 8))
    s.scrollbar(s.cx1 - 10, y, s.bot - y - 8, 0, .12)
    if panel:
        s.layer("detail")
        detail(s, s.cx1 + 12, s.top, s.bot - s.top, "local")
    s.layer("footer")
    s.footer(dl if sel else "none")
    s.stripes()
    done(s)


def sheet(name, w, h, title, theme=("moss", "dark")):
    d = Doc(name, w, h, theme, title)
    d.rect(0, 0, w, h, "bg")
    return d


def label(d, x, y, s):
    d.text(x, y, s, "accent", "bg", 13, True)


def empty(d, x, y, title, body, btns=(), error=False, w=420):
    """Empty and error states share one shape: title, one sentence, actions. Left aligned under the filter bar."""
    if error:
        d.icon("alert", x + 7, y, "error")
    d.text(x + (22 if error else 0), y, title, "error" if error else "text", bold=True)
    n = d.para(x, y + 24, body, w, "text_dim")
    for i, b in enumerate(btns):
        x += d.button(x, y + 24 + n, b, "primary" if i == 0 and not error else "secondary") + 8


def gallery_states(done):
    d = sheet("gallery-states", 1280, 1324, "Gallery states")
    cells = [("Loading, first start", {"busy": "Loading library…"}, None),
             ("Scan running, tiles stay usable", {"busy": "Scan running…"}, "tiles"),
             ("Not connected", None, ("Not connected to RomM yet", "Set up the connection to see your games here.", ["Run setup wizard", "Open Settings"])),
             ("Library not loaded", None, ("Library not loaded", "Could not reach romm.local. Check the connection, then try again.", ["Try again", "Open Settings"], True)),
             ("Library is empty", None, ("No games in RomM yet", "Upload local games, or add some in RomM and scan it there.", ["Upload local games"])),
             ("No match", {"search": "zelda", "platform": "SNES", "count": "0 of 412 games"}, ("No games match", "Nothing found for “zelda” in SNES.", ["Clear filters"]))]
    for i, (t, bar, body) in enumerate(cells):
        x, y = 24 + (i % 2) * 624, 24 + (i // 2) * 236
        label(d, x, y, t)
        d.rect(x, y + 16, 608, 200, "panel", 6)
        yy = y + 30
        if bar is not None:
            yy = filterbar(d, x + 16, x + 592, yy, **bar)
        if body == "tiles":
            grid(d, x + 16, x + 592, yy, y + 214, (), (0,))
        elif body:
            empty(d, x + 16, yy + 12, *body[:3], error=len(body) > 3)
    y = 740
    label(d, 24, y, "Tiles")
    kinds = [("default", {}), ("hover", {"state": "hover"}), ("focus", {"state": "focus"}), ("selected", {"selected": True}),
             ("downloaded", {"downloaded": True}), ("cover loading", {"art": "loading"}), ("no cover", {"art": "none"}),
             ("long names", {"name": "Super Marsh Adventure Collection (Rev 1)", "plat": "Super Nintendo Entertainment System"})]
    for i, (t, k) in enumerate(kinds):
        x = 24 + i * 155.5
        d.text(x, y + 22, t, "text_dim", "bg", 12)
        tile(d, x, y + 38, 143, i, **k)
    y = 1040
    label(d, 24, y, "Platform menu")
    d.rect(24, y + 16, 300, 244, "panel", 6)
    d.select(36, y + 28, 276, "SNES", "open", True)
    menu(d, 36, y + 60, 276, [("All platforms", 412), ("Game Boy Advance", 96), ("Nintendo 64", 41), ("PlayStation 2", 158), ("SNES", 117)], 4, 1)
    label(d, 348, y, "Regions menu: several can be on")
    d.rect(348, y + 16, 300, 244, "panel", 6)
    d.select(360, y + 28, 276, "Regions (2)", "open", True)
    menu(d, 360, y + 60, 276, [("Europe", 201), ("Germany", 18), ("Japan", 64), ("USA", 240)], (0, 3), 1, multi=True)
    label(d, 672, y, "Filters menu, narrow window")
    d.rect(672, y + 16, 300, 244, "panel", 6)
    d.select(684, y + 28, 144, "Filters (2)", "open", True)
    d.rect(684, y + 60, 276, 188, "raised", 6, stroke="border_strong")
    for i, (n, v, on) in enumerate((("Platform", "SNES", True), ("Regions", "Europe", True), ("Languages", "All", False))):
        d.text(696, y + 86 + i * 34, n, "text_dim", "raised", 12)
        d.select(784, y + 72 + i * 34, 164, v, set_=on)
    d.checkbox(696, y + 188, "Downloaded only", bg="raised")
    d.button(696, y + 208, "Clear filters", bg="raised")
    label(d, 996, y, "Sort menu")
    d.rect(996, y + 16, 260, 244, "panel", 6)
    d.select(1008, y + 28, 236, "Sort: Name A–Z", "open")
    menu(d, 1008, y + 60, 236, [(n, "") for n in ("Name A–Z", "Name Z–A", "Recently added", "File size", "Release year")], 0, 2)
    done(d)


def menu(d, x, y, w, items, on, hot, multi=False):
    d.rect(x, y, w, 12 + 28 * len(items), "raised", 6, stroke="border_strong")
    for i, (n, c) in enumerate(items):
        yy, bg = y + 6 + i * 28, "raised"
        if i == hot:
            d.rect(x + 6, yy, w - 12, 28, "control", 3)
            bg = "control"
        sel = i in on if multi else i == on
        if multi:
            d.checkbox(x + 14, yy + 14, "", sel, bg="raised")
        elif sel:
            d.icon("check", x + 20, yy + 14, "text", bg, 2)
        d.text(x + 40, yy + 14, n, "text", bg, bold=sel)
        d.text(x + w - 16, yy + 14, str(c), "text" if i == hot else "text_dim", bg, 12, anchor="end")


def detail_states(done):
    d = sheet("detail-states", 1240, 700, "Detail panel states")
    for i, (s, t) in enumerate([("remote", "Not on this device"), ("loading", "Loading"), ("failed", "Details not loaded"), ("expanded", "Long text, expanded")]):
        x = 24 + i * 304
        label(d, x, 24, t)
        d.rect(x, 40, 284, 636, "panel", 6)
        detail(d, x, 40, 636, s)
    done(d)


# ---------------------------------------------------------------- settings
def srow(d, x, y, name, help_, w, edited=False, col=400):
    """Label and help on the left. Returns the x of the control column."""
    n = d.text(x, y, name)
    if edited:
        d.text(x + n + 10, y, "Edited", "accent", "panel", 12)
    d.para(x, y + 18, help_, col - 24, "text_dim", size=12, lh=16)
    return x + col


def swatches(d, x, y, sel, mode, w=120):
    for i, f in enumerate(FAMILIES):
        t, X = THEMES[f, mode], x + i * (w + 12)
        d.rect(X, y, w, 80, "raised", 6)
        d.rect(X + 6, y + 6, w - 12, 42, t["bg"], 3)
        d.rect(X + 30, y + 13, w - 42, 28, t["panel"], 3)
        for j, c in enumerate(("olive", "yellow", "orange")):
            d.rect(X + 11 + j * 5, y + 11, 5, 32, t[c], 0)
        d.rect(X + 36, y + 20, 34, 3, t["text"], 1.5)
        d.rect(X + 36, y + 28, 22, 3, t["text_dim"], 1.5)
        on = i == sel
        if on:
            d.rect(X, y, w, 80, r=6, stroke="accent", sw=2)
            d.icon("check", X + 16, y + 64, "text", "raised", 2)
        d.text(X + (28 if on else 12), y + 64, f.capitalize(), "text", "raised", bold=on)


def savebar(d, x0, x1, y, state="clean"):
    d.rect(x0, y, x1 - x0, 1, "border")
    X, cy = x0 + 16, y + 26
    r = x1 - 16
    dirty = state not in ("clean", "saved", "warning")
    r -= d.button(r, y + 12, "Saving…" if state == "saving" else "Save", "primary", "" if dirty and state != "saving" else "disabled", right=True) + 12
    r -= d.button(r, y + 12, "Discard changes", state="" if dirty and state != "saving" else "disabled", right=True)
    if state in ("dirty",):
        d.text(X, cy, "2 unsaved changes", "text_dim", "panel", 12)
    elif state == "saved":
        d.icon("check", X + 7, cy, "ok", "panel", 2)
        d.text(X + 22, cy, "Settings saved", "ok")
    elif state == "warning":
        d.icon("alert", X + 7, cy, "warn")
        d.text(X + 22, cy, "Saved. ROMs folder is not writable.", "warn", w=r - X - 34)
    elif state == "error":
        d.icon("alert", X + 7, cy, "error")
        d.text(X + 22, cy, "Not saved. Fix the marked field.", "error", w=r - X - 34)


def tools(d, x, y, state="idle", title=True):
    ix, iw = x + 16, 252
    if title:
        d.text(ix, y + 26, "Tools", size=16, bold=True)
        y += 24
    items = [("Scan local library", "Finds your local games in RomM so their saves can sync."),
             ("Upload local games", "Adds games to RomM that it does not have yet."),
             ("Check for updates", "Looks for a new romhop version now."),
             ("Run setup wizard", "Connection and folders, step by step.")]
    y += 22
    for i, (b, h) in enumerate(items):
        lab, st = b, ""
        if state == "scanning" and i < 2:
            lab, st = ("Scanning…" if i == 0 else b), "disabled"
        d.button(ix, y, lab, state=st, w=iw)
        y += 28 + 14
        y += d.para(ix, y, h, iw, "text_dim", size=12, lh=16) + 12
        if state == "scanfailed" and i == 0:
            d.icon("alert", ix + 7, y - 6, "error")
            y += d.para(ix + 22, y - 6, "Scan failed: could not reach romm.local. Check the connection, then scan again.", iw - 22, "error", size=12, lh=16) + 8


def settings(done, name="settings", part=0, theme=("moss", "dark"), w=1280, h=800):
    wide = w >= 1080
    s = Shell(name, w, h, theme, route=1, detail=wide, title="Settings")
    x0, x1 = s.x0 + 16, s.cx1 - 16
    s.field(x0, s.top + 14, 280, "", "Search settings", icon="search")
    col = 400 if x1 - x0 > 760 else 290
    cw = x1 - x0 - col - 12
    y = s.top + 72

    def head(t):
        s.text(x0, y, t, size=16, bold=True)
    if part == 0:
        head("Connection")
        y += 30
        X = srow(s, x0, y, "RomM URL", "Address of your RomM server", w, True, col)
        s.field(X, y - 6, cw, "http://romm.local:8080")
        y += 48
        X = srow(s, x0, y, "API token", "Kept in the system keyring", w, col=col)
        s.field(X, y - 6, cw, "", "Stored. Leave empty to keep it.")
        y += 64
        if h < 700:
            head("Folders")
            y += 30
            X = srow(s, x0, y, "ROMs folder", "Where your games are stored", w, col=col)
            b = s.button(x1 - 12, y - 6, "Browse…", right=True)
            s.field(X, y - 6, cw - b - 8, "~/ROMs")
            y += 48
            X = srow(s, x0, y, "Saves folder", "Where RetroArch keeps save files", w, col=col)
            b = s.button(x1 - 12, y - 6, "Browse…", right=True)
            s.field(X, y - 6, cw - b - 8, "~/.config/retroarch/saves")
        else:
            head("Folders")
            y += 30
            for n, hp, v in (("ROMs folder", "Where your games are stored", "~/ROMs"), ("Saves folder", "Where RetroArch keeps save files", "~/.config/retroarch/saves"),
                             ("States folder", "Where RetroArch keeps save states", "~/.config/retroarch/states")):
                X = srow(s, x0, y, n, hp, w, col=col)
                b = s.button(x1 - 12, y - 6, "Browse…", right=True)
                s.field(X, y - 6, cw - b - 8, v)
                y += 48
            y += 16
            head("Appearance")
            y += 30
            X = srow(s, x0, y, "Color theme", "Applies when you save", w, True, col=col)
            swatches(s, X, y - 8, 0, theme[1])
            y += 96
            X = srow(s, x0, y, "Light or dark", "System follows your desktop", w, col=col)
            s.segmented(X, y - 6, ["System", "Light", "Dark"], 0)
    else:
        def box(n, hp, on):
            nonlocal y
            X = srow(s, x0, y, n, hp, w, col=col)
            s.checkbox(X, y + 6, "On" if on else "Off", on)
            y += 44
        if part == 1:
            head("Save sync")
            y += 30
            box("Save sync", "Sends changed saves to RomM after you play", True)
            X = srow(s, x0, y, "Wait before sync", "Time after the last change before a save is sent", w, True, col)
            s.field(X, y - 6, 120, "5s", state="error")
            s.text(X + 132, y + 8, "Enter a number, for example 5", "error", size=12)
            y += 44
            box("Saves sorted by core", "Turn on if RetroArch does the same", False)
            box("States sorted by core", "Turn on if RetroArch does the same", False)
            y += 16
        head("Downloads and uploads")
        y += 30
        for n, hp, v, u in (("Download limit", "0 means no limit", "0", "KB/s"), ("Upload chunk size", "Larger is faster. Lower it if uploads fail.", "10", "MB"),
                            ("Wait for RomM import", "After an upload. 0 skips the import.", "120", "seconds")):
            X = srow(s, x0, y, n, hp, w, col=col)
            s.field(X, y - 6, 120, v)
            s.text(X + 132, y + 8, u, "text_dim", size=12)
            y += 44
        y += 16
        head("App")
        y += 30
        box("Start on login", "Starts hidden in the system tray", False)
        if part == 2:
            box("Desktop notifications", "Sync, downloads and errors, while hidden", False)
            box("Check for updates at start", "Only looks. You decide when to install.", True)
            box("Include pre-releases", "Offers early versions, which may have bugs", False)
            box("Debug log", "Writes more detail to the log file", False)
    sb = s.bot - 52
    s.scrollbar(s.cx1 - 10, s.top + 56, sb - s.top - 64, (0, .3, .54)[part], .46)
    savebar(s, s.x0, s.cx1, sb, ("dirty", "error", "clean")[part])
    if wide:
        s.layer("tools")
        tools(s, s.cx1 + 12, s.top)
    s.layer("footer")
    s.footer("none")
    s.stripes()
    done(s)


def settings_states(done):
    d = sheet("settings-states", 1280, 860, "Settings states")
    y = 24
    label(d, 24, y, "Save bar")
    for i, k in enumerate(["clean", "dirty", "saving", "saved", "warning", "error"]):
        yy = y + 16 + i * 62
        d.rect(24, yy, 700, 52, "panel", 6)
        savebar(d, 24, 724, yy, k)
        d.text(740, yy + 26, k, "text_dim", "bg", 12)
    y = 424
    label(d, 24, y, "API token")
    d.rect(24, y + 16, 700, 122, "panel", 6)
    for i, (t, v, p) in enumerate([("stored", "", "Stored. Leave empty to keep it."), ("not set", "", "rmm_…"), ("typing", "•" * 24, "")]):
        d.text(40, y + 42 + i * 36, t, "text_dim", "panel", 12)
        d.field(140, y + 28 + i * 36, 400, v, p, "focus" if v else "")
    y = 586
    label(d, 24, y, "Search without a hit")
    d.rect(24, y + 16, 700, 190, "panel", 6)
    d.field(40, y + 30, 280, "wallpaper", "", icon="search", clear=True)
    empty(d, 40, y + 92, "No settings match", "Nothing found for “wallpaper”.", ["Clear search"])
    for i, (t, k) in enumerate([("Tools: scan running", "scanning"), ("Tools: scan failed", "scanfailed")]):
        yy = 24 + i * 404
        label(d, 900, yy, t)
        d.rect(900, yy + 16, 284, 376 if i == 0 else 416, "panel", 6)
        tools(d, 900, yy + 16, k)
    done(d)


def activity(done, name="activity", nothing=False):
    s = Shell(name, 1280, 800, route=2, title="Activity")
    x0 = s.x0 + 16
    s.text(x0, s.top + 30, "Activity", size=16, bold=True)
    s.text(x0 + 92, s.top + 31, "Since romhop started, newest first", "text_dim", size=12)
    rows = [("14:32:08", "Downloaded Frog Quest (USA)", 0), ("14:31:40", "Could not download Paper Kingdom: the server closed the connection. romhop continues with the next game.", 1),
            ("14:30:12", "Synced Lantern Bay.srm", 0), ("14:28:55", "Sync failed for Night Courier.state1: RomM has no game for this save. Run a scan in Settings, then play again. If the game is not in RomM yet, upload it first.", 1),
            ("14:25:31", "Pulled saves: 3 written, 1 skipped, 0 kept", 0), ("14:22:10", "Settings saved", 0), ("14:20:03", "Uploaded Copper Gears", 0),
            ("14:19:58", "Save sync is on", 0), ("14:19:57", "Connected to romm.local", 0)]
    y = s.top + 72
    if nothing:
        rows = []
        empty(s, x0, y, "Nothing yet", "Downloads, sync and errors from this session appear here.")
    for t, m, e in rows:
        s.text(x0, y, t, "text_dim", size=12)
        if e:
            s.icon("alert", x0 + 91, y, "error")
        y += s.para(x0 + 108, y, m, 640, "error" if e else "text") + 8
    s.layer("footer")
    s.footer(*(("none",) if nothing else ("failed",)), sync="watching" if nothing else "error")
    s.stripes()
    done(s)


# ---------------------------------------------------------------- downloads
QUEUE = [("Frog Quest (USA)", "Game Boy Advance", "8.2 MB", 1), ("Pixel Harbor", "PlayStation 2", "1.4 GB", 3),
         ("Turbo Marsh GP", "SNES", "2.1 MB", 5), ("Quiet Orbit", "Nintendo 64", "32.0 MB", 12), None,
         ("Red Canyon Rally", "PlayStation 2", "2.7 GB", 13)]
FINISHED = [("Paper Kingdom", "The server closed the connection.", None, 7), ("Owl Detective", "12.4 MB", "14:32", 11),
            ("Copper Gears", "Already local", "14:31", 9)]
UPDATE = "romhop v1.3.0 installs here and restarts."
LATER = " Later games continue after that."
SPEEDS = [.35, .5, .62, .58, .7, .74, .66, .2, .32, .6, .72, .78, .74, .8, .76, .82, .79, .8]
PROBLEMS = {  # reason -> (text on the card, buttons)
    "unreachable": ("Could not reach RomM. The queue continues when it is back.", ["Try again"]),
    "token": ("RomM rejected the API token.", ["Try again", "Open Settings"]),
    "roms": ("ROMs folder '/mnt/roms' is not writable \u2014 no write permission on '/mnt/roms'. "
             "Pick a folder you own, e.g. under your home directory.", ["Try again", "Open Settings"]),
    "roms_long": ("ROMs folder '/mnt/external/retro/library/roms' is not writable \u2014 no write permission on "
                  "'/mnt/external/retro/library/roms'. Pick a folder you own, e.g. under your home directory.",
                  ["Try again", "Open Settings"]),
    "disk": ("The disk is full. Free some space, then try again.", ["Try again"]),
    "server": ("These games were queued from another RomM address.", ["Continue", "Remove all"])}


def speed(d, x, y, w, live=True):
    """Speed history: current value, line, average and peak. `live` False: the last seconds had no download."""
    wide = w > 250
    d.text(x, y + 20, "Speed, last 5 minutes" if wide else "Last 5 min", "text_dim", "raised", 12)
    d.text(x + w, y + 20, "4.0 MB/s" if live else "0.0 MB/s", "text", "raised", 13, True, "end")
    v = SPEEDS if live else SPEEDS[3:] + [0, 0, 0]
    base = y + 92
    line = "L".join(f"{x + w * i / (len(v) - 1):.1f} {base - 56 * a:.1f}" for i, a in enumerate(v))
    d.raw(f'<path d="M{x:g} {base:g}L{line}L{x + w:g} {base:g}z" fill="{d.c("accent")}" fill-opacity=".15"/>')
    d.path("M" + line, "accent", "raised")
    d.rect(x, base, w, 1, "border")
    d.text(x, y + 106, "Average 3.6 MB/s" if wide else "Avg 3.6", "text_dim", "raised", 12)
    d.text(x + w, y + 106, "Peak 4.2 MB/s" if wide else "Peak 4.2", "text_dim", "raised", 12, anchor="end")


def download_card(d, x0, x1, y, state="downloading", small=False):
    """state: downloading | unknown | connecting | finishing | pausing | cancelling | paused | paused_update |
    installing | a key of PROBLEMS."""
    gw = 200 if small else 380
    split = x1 - gw - 32  # left edge of the graph's card
    d.rect(x0, y, split - 8 - x0, 124, "raised", 6)
    d.rect(split, y, x1 - split, 124, "raised", 6)
    tx, r = x0 + 103, split - 8 - 16
    speed(d, split + 16, y, gw, state in ("downloading", "unknown"))
    if state in ("installing", "paused_update"):
        d.rect(x0 + 12, y + 12, 75, 100, "control", 6)
        d.icon("update", x0 + 49.5, y + 62, "accent", "control")
        if state == "installing":
            d.text(tx, y + 20, "Installing the update…", bg="raised", bold=True)
        else:
            d.para(tx, y + 20, UPDATE + LATER, r - tx, bg="raised", size=12, lh=18, most=2)
            d.text(tx, y + 62, "Paused", bg="raised", size=12)
            d.button(tx, y + 84, "Resume", "primary", bg="raised")
        return
    cover(d, x0 + 12, y + 12, 75, 100, 8)
    problem = PROBLEMS.get(state)
    ny = y + (16 if problem else 20)
    n = d.text(tx, ny, "Star Ferry", bg="raised", bold=True)
    d.text(tx + n + 12, ny, "PlayStation 2", "text_dim", "raised", 12)
    if problem:
        text, buttons = problem
        d.icon("alert", tx + 7, y + 35, "error", "raised")
        d.para(tx + 22, y + 35, text, r - tx - 22, "error", "raised", 12, 15, most=4)  # full text: tooltip
        x = tx
        for b in buttons:
            x += d.button(x, y + 90, b, bg="raised") + 8
        return
    frac = {"unknown": 0, "connecting": 0, "finishing": 1}.get(state, .62)
    d.progress(tx, y + 38, r - tx, frac, 8)
    if state == "unknown":
        d.rect(tx + (r - tx) * .35, y + 38, (r - tx) * .3, 8, "accent", 4)
    line = {"downloading": "62% · 1.3 of 2.1 GB", "unknown": "1.3 GB", "connecting": "Connecting…", "finishing": "Finishing…",
            "pausing": "Pausing…", "cancelling": "Cancelling…", "paused": "Paused"}[state]
    d.text(tx, y + 62, line, "text", "raised", 12)
    if state == "downloading":
        d.text(r, y + 62, "about 3 min" if small else "about 3 min left", "text_dim", "raised", 12, anchor="end")
    off = "disabled" if state in ("pausing", "cancelling") else ""
    if state == "paused":
        w = d.button(tx, y + 84, "Resume", "primary", bg="raised")
    else:
        w = d.button(tx, y + 84, "Pause", state=off, bg="raised")
    d.button(tx + w + 8, y + 84, "Cancel", state="disabled" if state == "finishing" else off, bg="raised")


def section(d, x0, x1, y, title, note, action):
    n = d.text(x0, y, title, bold=True)
    d.text(x0 + n + 12, y, note, "text_dim", size=12)
    d.button(x1 + 12, y - 14, action, "ghost", size=12, right=True)


def row_back(d, x0, x1, y, state):
    """state: '' | hover | focus. Returns the row's background and secondary text color."""
    if state == "focus":
        d.ring(x0, y, x1 - x0, 38)
    if state != "hover":
        return "panel", "text_dim"
    d.rect(x0, y, x1 - x0, 38, "control", 3)
    return "control", "text"


def queue_row(d, x0, x1, y, game, state="", top=True):
    """`top`: the row has "Move to top"."""
    name, plat, size, art = game
    cy, mid = y + 19, x0 + (x1 - x0) * .52
    bg, dim = row_back(d, x0, x1, y, state)
    d.icon("grip", x0 + 12.5, cy, "text_dim", bg)
    cover(d, x0 + 28, y + 3, 24, 32, art)
    d.text(x0 + 62, cy, name, bg=bg, w=mid - x0 - 74)
    d.text(mid, cy, plat, dim, bg, 12)
    d.text(x1 - 72, cy, size, dim, bg, 12, anchor="end")
    if top:
        d.icon("to_top", x1 - 44, cy, "text_dim", bg)
    d.icon("x", x1 - 16, cy, "text_dim", bg)


def update_row(d, x0, x1, y, text=UPDATE + LATER, state=""):
    cy = y + 19
    bg, dim = row_back(d, x0, x1, y, state)
    d.rect(x0, y + 2, x1 - x0, 34, r=3, stroke="border_strong", dash="4 4")
    d.icon("grip", x0 + 12.5, cy, "text_dim", bg)
    d.icon("update", x0 + 39, cy, "accent", bg)
    d.text(x0 + 62, cy, text, dim, bg, 12, w=x1 - x0 - 90)
    d.icon("x", x1 - 16, cy, "text_dim", bg)


def finished_row(d, x0, x1, y, entry, state=""):
    """A failed entry has no time; it has "Try again" instead."""
    name, info, when, art = entry
    cy = y + 19
    bg, dim = row_back(d, x0, x1, y, state)
    cover(d, x0 + 28, y + 3, 24, 32, art)
    d.icon(*(("check", x0 + 12, cy, "ok") if when else ("alert", x0 + 12, cy, "error")), bg=bg)
    n = d.text(x0 + 62, cy, name, bg=bg)
    d.text(x0 + 62 + n + 16, cy, info, dim if when else "error", bg, 12, w=x1 - x0 - 62 - n - 128)
    if when:
        d.text(x1 - 8, cy, when, dim, bg, 12, anchor="end")
    else:
        d.button(x1 - 4, y + 5, "Try again", bg=bg, right=True)


def up_next(d, x0, x1, y):
    """The whole list; rows that do not fit above d.limit are left out."""
    section(d, x0, x1, y, "Up next", "Drag to change the order", "Remove all")
    y += 22
    for i, game in enumerate(QUEUE):
        if y + 38 > d.limit:
            break
        if game is None:
            update_row(d, x0, x1, y)
        else:
            queue_row(d, x0, x1, y, game, "hover" if i == 1 else "", top=i > 0)
        y += 40
    return y


def finished_list(d, x0, x1, y):
    section(d, x0, x1, y, "Finished", "1 failed, 2 done", "Clear")
    for i, entry in enumerate(FINISHED):
        finished_row(d, x0, x1, y + 22 + i * 40, entry)


def downloads_title(d, x0, y, numbers=True):
    d.text(x0, y + 28, "Downloads", size=16, bold=True)
    if numbers:
        d.text(x0 + 104, y + 29, "6 games left · 4.9 GB · about 20 min", "text_dim", size=12)


def downloads(done, name="downloads", w=1280, h=800, theme=("moss", "dark")):
    s = Shell(name, w, h, theme, route=None, title="Downloads")
    small = w < 1000
    x0, x1 = s.x0 + 16, s.cx1 - 16
    downloads_title(s, x0, s.top)
    download_card(s, x0, x1, s.top + 52, small=small)
    s.limit = s.bot
    y = up_next(s, x0, x1, s.top + 202)
    if not small:
        finished_list(s, x0, x1, y + 18)
    s.limit = math.inf
    top = s.top + 184
    s.scrollbar(s.cx1 - 10, top, s.bot - top - 8, 0, .5 if small else .95)
    s.layer("footer")
    s.footer("run", state={"downloads": "hover"}, downloads="Hide downloads")
    s.stripes()
    done(s)


def downloads_states(done):
    W = 1400
    s = Shell("downloads-states", W, 100, title="Downloads states")
    s.o.clear()
    s._open = False
    y = 32
    wide, narrow = (84, 1196), (84, 736)  # content edges at 1280 and at 820

    def head(t):
        nonlocal y
        s.text(24, y, t, "accent", "bg", 13, True)
        y += 28

    cards = [("Downloading", "downloading"), ("Downloading, size unknown", "unknown"), ("Connecting", "connecting"),
             ("Finishing", "finishing"), ("Stopping: pausing", "pausing"), ("Stopping: cancelling", "cancelling"),
             ("Paused", "paused"), ("Paused, update at the front", "paused_update"),
             ("Stopped by a problem: RomM not reachable", "unreachable"), ("Stopped by a problem: token rejected", "token"),
             ("Stopped by a problem: ROMs folder unusable", "roms"), ("Stopped by a problem: disk full", "disk"),
             ("Stopped by a problem: other server", "server"), ("Installing the update", "installing")]
    head("Top card at 1280 px")
    for name, state in cards:
        s.text(24, y, name, "text_dim", "bg", 12)
        s.rect(24, y + 12, wide[1] - wide[0] + 32, 140, "panel", 6)
        download_card(s, 40, 40 + wide[1] - wide[0], y + 20, state)
        y += 176
    head("Top card at 820 px")
    cw = narrow[1] - narrow[0]
    for i, (name, state) in enumerate(cards):
        x = 24 + (i % 2) * (cw + 32)
        if state == "roms":
            name, state = "ROMs folder unusable, longest text: cut after 4 lines", "roms_long"
        s.text(x, y, name, "text_dim", "bg", 12)
        s.rect(x, y + 12, cw + 16, 140, "panel", 6)
        download_card(s, x + 8, x + 8 + cw, y + 20, state, True)
        y += 176 * (i % 2)

    for width, (a, b) in (("1280", wide), ("820", narrow)):
        head(f"Screen without a card at {width} px")
        w = b - a
        s.text(24, y, "Nothing to download, some finished", "text_dim", "bg", 12)
        s.rect(24, y + 12, w + 32, 206, "panel", 6)
        downloads_title(s, 40, y + 12, False)
        finished_list(s, 40, 40 + w, y + 74)
        y += 244
        s.text(24, y, "Nothing at all", "text_dim", "bg", 12)
        s.rect(24, y + 12, w + 32, 176, "panel", 6)
        downloads_title(s, 40, y + 12, False)
        empty(s, 40, y + 76, "No downloads yet", "Select games in the library to download them.", ["Go to library"])
        y += 220

    game, pixel = QUEUE[0], QUEUE[1]
    failed, done_, local = FINISHED
    rows = [("Up next: default", lambda *a: queue_row(*a, pixel)),
            ("Up next: hover", lambda *a: queue_row(*a, pixel, "hover")),
            ("Up next: keyboard focus", lambda *a: queue_row(*a, pixel, "focus")),
            ("Up next: first row while a game downloads", lambda *a: queue_row(*a, game, top=False)),
            ("Up next: first row while nothing downloads", lambda *a: queue_row(*a, game)),
            ("Update row, games follow", lambda *a: update_row(*a)),
            ("Update row, last in the queue", lambda *a: update_row(*a, UPDATE)),
            ("Update row, version unknown", lambda *a: update_row(*a, "The romhop update installs here and restarts." + LATER)),
            ("Update row: keyboard focus", lambda *a: update_row(*a, state="focus")),
            ("Finished: failed", lambda *a: finished_row(*a, failed)),
            ("Finished: downloaded", lambda *a: finished_row(*a, done_)),
            ("Finished: already local", lambda *a: finished_row(*a, local)),
            ("Finished: keyboard focus", lambda *a: finished_row(*a, failed, "focus"))]
    for width, (a, b) in (("1280", wide), ("820", narrow)):
        head(f"Rows at {width} px")
        w = b - a
        for name, draw in rows:
            s.text(24, y, name, "text_dim", "bg", 12)
            s.rect(24, y + 12, w + 32, 54, "panel", 6)
            draw(s, 40, 40 + w, y + 20)
            y += 86
        s.text(24, y, "Dragging: the line shows where the row lands", "text_dim", "bg", 12)
        s.rect(24, y + 12, w + 32, 134, "panel", 6)
        queue_row(s, 40, 40 + w, y + 20, game)
        queue_row(s, 40, 40 + w, y + 60, QUEUE[2])
        queue_row(s, 40, 40 + w, y + 100, pixel, "hover")  # the dragged row
        s.rect(40, y + 58, w, 2, "accent")
        y += 174
        s.text(24, y, "Icon button tooltips", "text_dim", "bg", 12)
        s.rect(24, y + 12, w + 32, 86, "panel", 6)
        queue_row(s, 40, 40 + w, y + 20, pixel, "hover")
        s.tooltip(40 + w - 139 - 8 - 96, y + 62, "Move to top")
        s.tooltip(40 + w - 139, y + 62, "Remove from queue")
        y += 126

    footers = [("Running", "run", {}), ("Running, games selected", "run", {"selected": True}),
               ("Running, size unknown", "unknown", {}), ("Running, cancelling", "cancelling", {}),
               ("Paused", "paused", {}), ("Paused, games selected", "paused", {"selected": True}),
               ("Stopped: RomM not reachable", "stopped", {"reason": "unreachable"}),
               ("Stopped: token rejected", "stopped", {"reason": "token"}),
               ("Stopped: ROMs folder", "stopped", {"reason": "roms"}), ("Stopped: disk full", "stopped", {"reason": "disk"}),
               ("Stopped: other server", "stopped", {"reason": "server"}),
               ("Stopped, games selected", "stopped", {"reason": "unreachable", "selected": True}),
               ("Finished with failures", "failed", {}), ("Nothing selected", "none", {}), ("Games selected", "idle", {}),
               ("Finished", "done", {}), ("Cancelled", "cancelled", {}),
               ("On the Downloads screen", "run", {"downloads": "Hide downloads"})]
    for width, x1, bar in (("1280", 966, 922), ("820", 638, 594)):
        head(f"Footer at {width} px")
        for name, dl, k in footers:
            s.rect(56, y, bar, 40, "panel", 6)
            s.footer(dl, y=y, x1=x1, **{"downloads": "Show downloads", **k})
            s.text(56 + bar + 24, y + 20, name, "text_dim", "bg", 12)
            y += 46
        y += 20
    # no room for the label: the list icon, with the label as tooltip
    s.text(24, y + 12, "Footer button without room: tooltip", "text_dim", "bg", 12)
    s.tooltip(280, y, "Show downloads")
    s.tooltip(420, y, "Hide downloads")
    s.h = y + 48
    s.o.insert(0, f'<rect width="{W}" height="{s.h}" fill="{s.c("bg")}"/>')
    done(s)


# ---------------------------------------------------------------- dialogs: each draws into a box
def foot(d, x, y, w, h, btns, left=None):
    """btns right to left: (label, kind, state)."""
    r = x + w - 20
    for l, k, st in btns:
        r -= d.button(r, y + h - 48, l, k, st, right=True, bg="raised") + 12
    return r


def note(d, x, y, s, w, kind="error"):
    d.icon("alert", x + 7, y, kind, "raised")
    return d.para(x + 22, y, s, w - 22, kind, "raised")


def wizard(d, x, y, w, h, page=0, state="", first=True):
    d.card(x, y, w, h, ["Connect to RomM", "Choose your folders", "Ready to go"][page], f"Step {page + 1} of 3")
    bw = (w - 40 - 16) / 3
    for i, c in enumerate(("olive", "yellow", "orange")):
        d.rect(x + 20 + i * (bw + 8), y + 50, bw, 4, c if i <= page else "control", 2)
    ix, iw, yy = x + 20, w - 40, y + 82
    if page == 0:
        d.text(ix, yy, "RomM URL", bg="raised")
        d.field(ix, yy + 14, iw, "" if state == "empty" else "http://romm.local:8080", "http://romm.local:8080", "focus" if state == "empty" else "", "raised")
        d.text(ix, yy + 66, "API token", bg="raised")
        d.field(ix, yy + 80, iw, "" if state == "empty" else "•" * 32, "rmm_…", surface="raised")
        d.text(ix, yy + 122, "Kept in the system keyring, never in a file.", "text_dim", "raised", 12)
        b = d.button(ix, yy + 144, "Testing…" if state == "testing" else "Test connection", state="disabled" if state == "testing" else "", bg="raised")
        if state == "ok":
            d.icon("check", ix + b + 20, yy + 158, "ok", "raised", 2)
            d.text(ix + b + 34, yy + 158, "Connected to romm.local", "ok", "raised")
        elif state == "failed":
            note(d, ix, yy + 192, "Could not reach romm.local. Check the address and that RomM is running.", iw)
        foot(d, x, y, w, h, [("Next", "primary", "disabled" if state == "testing" else ""), ("Cancel", "ghost", "")])
    elif page == 1:
        for i, (n, v) in enumerate((("ROMs folder", "" if state == "notfound" else "~/ROMs"), ("Saves folder", "~/.config/retroarch/saves"), ("States folder", "~/.config/retroarch/states"))):
            if state == "notfound":
                v = ""
            d.text(ix, yy + i * 60, n, bg="raised")
            b = d.button(ix + iw, yy + 14 + i * 60, "Browse…", right=True, bg="raised")
            d.field(ix, yy + 14 + i * 60, iw - b - 8, v, "/home/you/ROMs" if i == 0 else "Default folder", surface="raised")
        b = d.button(ix, yy + 188, "Detect from RetroArch", bg="raised")
        if state == "notfound":
            note(d, ix, yy + 236, "RetroArch not found. Choose the folders by hand.", iw, "warn")
        else:
            d.icon("check", ix + b + 20, yy + 202, "ok", "raised", 2)
            d.text(ix + b + 34, yy + 202, "Folders found", "ok", "raised")
        foot(d, x, y, w, h, [("Next", "primary", "disabled" if state == "notfound" else ""), ("Back", "secondary", ""), ("Cancel", "ghost", "")])
        if state == "notfound":
            d.text(ix, y + h - 34, "Set a ROMs folder first", "text_dim", "raised", 12)
    else:
        d.text(ix, yy, "romhop saves these settings:", bg="raised")
        for i, (k, v) in enumerate((("RomM", "romm.local:8080"), ("ROMs", "~/ROMs"), ("Saves", "~/.config/retroarch/saves"))):
            d.text(ix, yy + 28 + i * 22, k, "text_dim", "raised", 12)
            d.text(ix + 64, yy + 28 + i * 22, v, bg="raised")
        d.checkbox(ix, yy + 110, "Scan the local library now", state != "problem", bg="raised")
        d.para(ix + 24, yy + 132, "Lets saves sync for games you already have.", iw - 24, "text_dim", "raised", 12, 16)
        if state == "problem":
            note(d, ix, yy + 168, "ROMs folder /mnt/roms is not writable. Go back and choose one you own.", iw)
        busy = state == "saving"
        foot(d, x, y, w, h, [("Saving…" if busy else "Finish", "primary", "disabled" if busy else ""), ("Back", "secondary", "disabled" if busy else ""), ("Cancel", "ghost", "disabled" if busy else "")])


def rows_box(d, x, y, w, h, rows, two=False):
    """Checkbox list on `bg`. rows: (name, right text, checked, disabled)."""
    d.rect(x, y, w, h, "bg", 3, stroke="border_strong")
    rh = 44 if two else 28
    for i, (n, p, on, off) in enumerate(rows):
        yy = y + 6 + rh * i + rh / 2
        if yy + rh / 2 > y + h:
            d.scrollbar(x + w - 10, y + 6, h - 12, 0, .35)
            break
        d.checkbox(x + 12, yy, "", on, "disabled" if off else "", bg="bg")
        if two:
            d.text(x + 38, yy - 9, n, "text", "bg", w=w - 60)
            d.text(x + 38, yy + 9, p, "text_dim", "bg", 12)
        else:
            d.text(x + 38, yy, n, "text_dim" if off else "text", "bg", w=w - 70 - tw(p, 12))
            d.text(x + w - 22, yy, p, "text_dim", "bg", 12, anchor="end")


def upload(d, x, y, w, h, state="list"):
    d.card(x, y, w, h, "Upload local games to RomM")
    ix, iw, yy = x + 20, w - 40, y + 54
    if state == "loading":
        d.busy(ix, yy + 12, "Looking for local games…", "raised")
        foot(d, x, y, w, h, [("Upload", "primary", "disabled"), ("Close", "secondary", "")])
        return
    if state == "error":
        note(d, ix, yy + 12, "Local games not loaded: the ROMs folder is not set. Set it in Settings.", iw)
        foot(d, x, y, w, h, [("Open Settings", "primary", ""), ("Close", "secondary", "")])
        return
    if state == "none":
        d.text(ix, yy + 12, "Nothing to upload", bg="raised", bold=True)
        d.para(ix, yy + 34, "Every local game is already in RomM.", iw, "text_dim", "raised")
        foot(d, x, y, w, h, [("Close", "secondary", "")])
        return
    if state == "interrupted":
        yy += note(d, ix, yy + 8, "The last upload was interrupted. Select the games again to continue.", iw, "warn") + 8
    run = state == "running"
    d.select(ix, yy, 176, "All platforms")
    X = ix + 188
    fin = state == "finished"
    X += d.button(X, yy, "Select all", "ghost", "disabled" if run else "", bg="raised") + 8
    d.button(X, yy, "Clear", "ghost", "disabled" if run or fin else "", bg="raised")
    d.text(ix + iw, yy + 14, "0 selected" if fin else "2 selected", "text_dim", "raised", 12, anchor="end")
    yy += 38
    rows = [("Moss Runner", "SNES", True, run), ("Lantern Bay", "Nintendo 64", False, run), ("Paper Kingdom", "In RomM", False, True), ("Star Ferry", "Game Boy Advance", True, run),
            ("Copper Gears", "SNES", False, run), ("Tide Breakers", "PlayStation 2", False, run), ("Owl Detective", "In RomM", False, True), ("Quiet Orbit", "Mega Drive", False, run),
            ("Red Canyon Rally", "PlayStation 2", False, run), ("Clockwork Garden", "SNES", False, run), ("Sable Fortress", "Nintendo 64", False, run), ("Wind Atlas", "SNES", False, run), ("Ivory Maze", "SNES", False, run)]
    if fin:
        rows = [(n, "In RomM", False, True) if on else (n, p, on, off) for n, p, on, off in rows]
    end = y + h - 64 - (44 if state in ("running", "finished") else 0)
    rows_box(d, ix, yy, iw, end - yy, rows)
    if run:
        d.text(ix, end + 16, "1/2 Moss Runner", "text", "raised", 12)
        d.text(ix + iw, end + 16, "1.2 / 4.0 MB · 30%", "text_dim", "raised", 12, anchor="end")
        d.progress(ix, end + 30, iw, .3)
        foot(d, x, y, w, h, [("Stop upload", "secondary", ""), ("Close, keep uploading", "ghost", "")])
    else:
        if state == "finished":
            d.icon("check", ix + 7, end + 22, "ok", "raised", 2)
            d.text(ix + 22, end + 22, "2 games uploaded", "ok", "raised")
        foot(d, x, y, w, h, [("Upload", "primary", "disabled") if fin else ("Upload 2 games", "primary", ""), ("Close", "secondary", "")])


def scan(d, x, y, w, h, state="list"):
    d.card(x, y, w, h, "Scan finished")
    ix, iw, yy = x + 20, w - 40, y + 60
    if state == "all":
        d.icon("check", ix + 7, yy, "ok", "raised", 2)
        d.text(ix + 22, yy, "All 42 games were found in RomM.", bg="raised")
        foot(d, x, y, w, h, [("Close", "primary", "")])
        return
    d.text(ix, yy, "42 games found in RomM, 5 not found.", bg="raised")
    yy += 24
    if state != "uploading":
        yy += note(d, ix, yy, "2 games share a file name. romhop tells their saves apart by RetroArch core.", iw, "warn") + 4
    d.para(ix, yy, "To add the missing games, upload them here, or rename them to match RomM and scan again.", iw, "text_dim", "raised", 12, 16)
    yy += 42
    b = d.button(ix - 12, yy - 8, "Select all", "ghost", bg="raised")
    d.text(ix + iw, yy + 6, "2 selected", "text_dim", "raised", 12, anchor="end")
    yy += 28
    up = state == "uploading"
    end = y + h - 64 - (100 if up else 0)
    rows_box(d, ix, yy, iw, end - yy, [("Copper Gears", "SNES", True, up), ("Glass Archer (Rev 1)", "Game Boy Advance", False, up), ("Ivory Maze", "Nintendo 64", True, up), ("Star Ferry", "Game Boy Advance", False, up), ("Wind Atlas", "SNES", False, up)], True)
    if up:
        d.text(ix, end + 16, "2/2 Ivory Maze", "text", "raised", 12)
        d.text(ix + iw, end + 16, "3.0 / 8.0 MB · 37%", "text_dim", "raised", 12, anchor="end")
        d.progress(ix, end + 30, iw, .37)
        d.text(ix, end + 52, "Uploaded Copper Gears", "text_dim", "raised", 12)
        d.text(ix, end + 68, "RomM created the platform “snes”", "text_dim", "raised", 12)
        foot(d, x, y, w, h, [("Stop upload", "secondary", ""), ("Close, keep uploading", "ghost", "")])
    else:
        foot(d, x, y, w, h, [("Upload 2 games", "primary", ""), ("Close", "secondary", "")])


def conflict(d, x, y, w, h, unknown=False):
    d.card(x, y, w, h, "Which save do you want to keep?")
    ix, iw = x + 20, w - 40
    d.text(ix, y + 60, "Lantern Bay.srm", bg="raised", bold=True)
    d.text(ix, y + 80, "is different on this device and in RomM.", "text_dim", "raised")
    cw = (iw - 12) / 2
    for i, (t, v, tag) in enumerate((("This device", "2026-12-21 14:03", ""), ("RomM", "Time unknown" if unknown else "2026-12-22 09:40", "" if unknown else "Newer"))):
        X = ix + i * (cw + 12)
        d.rect(X, y + 100, cw, 64, "bg", 3, stroke="border_strong")
        d.text(X + 12, y + 120, t, "text_dim", "bg", 12)
        d.text(X + 12, y + 144, v, "text", "bg")
        if tag:
            d.text(X + cw - 12, y + 120, tag, "accent", "bg", 12, True, "end")
    d.para(ix, y + 188, "The RomM save would replace the file on this device. This cannot be undone.", iw, "text_dim", "raised", 12, 16)
    foot(d, x, y, w, h, [("Use RomM save", "secondary", ""), ("Keep this device's save", "secondary", "focus")])


def remove(d, x, y, w, h, state="simple"):
    many = state != "simple"
    d.card(x, y, w, h, "Remove 3 games from this device?" if many else "Remove Frog Quest from this device?")
    ix, iw, yy = x + 20, w - 40, y + 60
    if many:
        yy += note(d, ix, yy, "2 of them are not in RomM. You cannot download them again:", iw) + 4
        d.rect(ix, yy - 6, iw, 60, "bg", 3, stroke="error")
        for i, g in enumerate(("Copper Gears", "Glass Archer (Rev 1)")):
            d.text(ix + 12, yy + 10 + i * 24, g, "text", "bg")
        yy += 78
    else:
        yy += d.para(ix, yy, "This deletes the game files. You can download the game again from RomM.", iw, "text", "raised") + 12
    off = state == "busy"
    d.checkbox(ix, yy, "Also delete save files and savestates", False, "disabled" if off else "", bg="raised")
    yy += 32
    if many:
        on = state in ("ready", "busy", "error")
        d.checkbox(ix, yy, "I understand this cannot be undone", on, "disabled" if off else "", bg="raised")
        yy += 32
    if state == "error":
        note(d, ix, yy, "Not removed: no permission to delete files in ~/ROMs/snes. Check the folder, then try again.", iw)
    lab = "Removing…" if off else ("Remove 3 games" if many else "Remove game")
    foot(d, x, y, w, h, [(lab, "danger", "disabled" if state in ("strong", "busy") else ""), ("Cancel", "secondary", "disabled" if off else ("focus" if state in ("simple", "strong") else ""))])


def in_shell(done, name, fn, size, *a, w=1280, h=800, theme=("moss", "dark"), panel=True, **k):
    s = Shell(name, w, h, theme, detail=panel, title=name)
    x0, x1 = s.x0 + 16, s.cx1 - 16
    y = filterbar(s, x0, x1, s.top + 14, nsel=3)
    grid(s, x0, x1, y, s.bot - 1, (1, 4, 7), (0, 4, 5, 8))
    if panel:
        detail(s, s.cx1 + 12, s.top, s.bot - s.top)
    s.layer("footer")
    s.footer("idle")
    fn(s, *s.dialog(*size), *a, **k)
    s.stripes()
    done(s)


def dialog_sheet(done, name, title, cells, w, h):
    """cells: (label, x, y, w, h, fn, *args)"""
    d = sheet(name, w, h, title)
    for t, x, y, cw, ch, fn, *a in cells:
        label(d, x, y - 14, t)
        fn(d, x, y, cw, ch, *a)
    done(d)


def build(done):
    light = ("moss", "light")
    gallery(done, "gallery")
    gallery(done, "gallery-wide", panel=False, sel=())
    gallery(done, "gallery-light", theme=light)
    gallery(done, "gallery-min", 820, 600)
    downloads(done)
    downloads(done, "downloads-min", 820, 600)
    downloads(done, "downloads-light", theme=("moss", "light"))
    downloads_states(done)
    gallery_states(done)
    detail_states(done)
    settings(done)
    settings(done, "settings-more", 1)
    settings(done, "settings-end", 2)
    settings(done, "settings-min", w=820, h=600)
    settings_states(done)
    activity(done)
    activity(done, "activity-empty", True)
    in_shell(done, "wizard", wizard, (560, 390), 0, "ok")
    in_shell(done, "wizard-light", wizard, (560, 390), 0, "ok", theme=light)
    in_shell(done, "wizard-min", wizard, (560, 390), 0, "ok", w=820, h=600)
    in_shell(done, "upload", upload, (640, 520), "running")
    in_shell(done, "upload-min", upload, (640, 520), "running", w=820, h=600)
    W, H = 560, 390
    c = lambda i, t, *a: (t, 24 + (i % 2) * 584, 48 + (i // 2) * 440, W, H, wizard, *a)
    dialog_sheet(done, "wizard-states", "Setup wizard states", [
        c(0, "Connection: empty", 0, "empty"), c(1, "Connection: testing", 0, "testing"), c(2, "Connection: failed", 0, "failed"),
        c(3, "Folders: found", 1, ""), c(4, "Folders: RetroArch not found", 1, "notfound"), c(5, "Finish", 2, ""),
        c(6, "Finish: folder problem", 2, "problem"), c(7, "Finish: saving", 2, "saving")], 1192, 1800)
    dialog_sheet(done, "upload-states", "Upload states", [
        ("Games to choose, last upload interrupted", 24, 48, 600, 440, upload, "interrupted"), ("Finished", 648, 48, 600, 440, upload, "finished"),
        ("Loading", 24, 536, 392, 170, upload, "loading"), ("Not loaded", 440, 536, 392, 170, upload, "error"), ("Nothing to upload", 856, 536, 392, 170, upload, "none")], 1272, 730)
    dialog_sheet(done, "scan", "Scan result", [
        ("Some games missing, shared file names", 24, 48, 600, 500, scan, "list"), ("Uploading", 648, 48, 600, 500, scan, "uploading"),
        ("Everything found", 24, 596, 600, 130, scan, "all")], 1272, 750)
    dialog_sheet(done, "conflict-remove", "Save conflict and remove", [
        ("Save conflict", 24, 48, 520, 290, conflict), ("Save conflict: RomM time unknown", 568, 48, 520, 290, conflict, True),
        ("Remove, game is in RomM", 24, 386, 520, 210, remove, "simple"), ("Remove, some games only on this device", 568, 386, 520, 290, remove, "strong"),
        ("Confirmed", 24, 724, 520, 290, remove, "ready"), ("Removing", 568, 724, 520, 290, remove, "busy"),
        ("Not removed", 24, 1062, 520, 340, remove, "error")], 1112, 1426)
