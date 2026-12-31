"""The space rail and the directory it opens (the user, 2026-12-31).

With the directory hidden, the rail and the bar at the top are one surface, whether the bar is the
page's own header (one tab) or the tab strip (two): the page starts below it. The directory comes back
from the rail (clicking the current space), the opener in the page header / a document top bar / the
strip, or the pin in the floating preview; clicking a top-level folder's name opens its folder page.

Each case runs against a scratch library and a temporary HOME; the shots are checked at the pixel
(ffmpeg). Build with --features devtools (`FDL_BIN`, default target/quick/quiet_md). Cases:

  open         the page header opener opens the directory; the rail current space closes it and opens
               it again; the rail and the top bar share a colour while the directory is hidden
  float        a row clicked in the floating preview opens its page (a document, then a folder name)
  folder_name  clicking a top-level folder name opens its folder page (not just the fold)
  strip        with two tabs the strip opener brings the directory back
  pin          the floating preview pin keeps the directory docked
  doc          a document top bar carries the opener (one tab, new_tab off)
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
from hlib import scratch_dir

here = Path(__file__).resolve().parent
work = scratch_dir("quiet-space-rail-")
BIN = os.environ.get("FDL_BIN") or str(here.parent.parent / "target" / "quick" / "quiet_md")
FFMPEG = shutil.which("ffmpeg") or "/opt/homebrew/bin/ffmpeg"
PREFS = {"appearance": "light", "english": True, "language": "en", "seen_version": "9.9.9", "auto_update": False,
         "quick_hotkey": False, "new_tab": True, "sidebar_closed": True, "opaque_window": True}


def seed(lib: Path):
    (lib / ".quiet").mkdir(parents=True)
    (lib / "Alpha.xml").write_text("<title>Alpha</title>\n<p>alpha</p>\n")
    (lib / "Beta.xml").write_text("<title>Beta</title>\n<p>beta</p>\n")
    (lib / "Folder").mkdir()
    (lib / "Folder" / "One.xml").write_text("<title>One</title>\n<p>one</p>\n")


def run(name: str, steps: str, **prefs):
    """A fresh library and HOME for one case; its folder, log and exit code."""
    out = work / name
    lib = out / "Library"
    seed(lib)
    (lib / ".quiet" / "preferences.json").write_text(json.dumps(dict(PREFS, **prefs)))
    folders = out / "folders.json"
    folders.write_text(json.dumps({"v": 1, "folders": [{"key": "k-library", "path": str(lib), "added": 1}]}))
    (out / "home").mkdir()
    script = out / "s.txt"
    script.write_text("resize 1280 800\nwait 3000\nmove 700 500\nwait 400\n" + steps + "\nquit\n")
    env = {"HOME": str(out / "home"), "QUIET_MD_HOME": str(lib), "QUIET_MD_FOLDERS": str(folders), "FDL_SCRIPT": str(script),
           "FDL_SHOTS": str(out), "PATH": "/opt/homebrew/bin:/usr/bin:/bin", "FDL_NOBLINK": "1", "FDL_ANIMATE": "1"}
    if "TMPDIR" in os.environ: env["TMPDIR"] = os.environ["TMPDIR"]
    code = subprocess.run([BIN], env=env, cwd=out, stdout=open(out / "log", "w"), stderr=subprocess.STDOUT, timeout=180).returncode
    log = (out / "log").read_text(errors="replace")
    assert code == 0, f"{name}: exit {code}\n{log[-1200:]}"
    return out, log


SIZES = {}


def rgb(out: Path, name: str, x: int, y: int):
    """The colour at a point in the 1280x800 window's coordinates, whatever the display's scale factor."""
    shot = out / f"{name}.png"
    assert shot.is_file(), f"no shot {shot}"
    if shot not in SIZES:
        wh = subprocess.check_output(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height",
                                      "-of", "csv=p=0", str(shot)], stderr=subprocess.DEVNULL).decode().strip().split(",")
        SIZES[shot] = (int(wh[0]), int(wh[1]))
    w, h = SIZES[shot]
    scale = w / 1280
    assert abs(h / 800 - scale) < 0.01, f"{shot}: {w}x{h} is not the 1280x800 window"
    px, py = round(x * scale), round(y * scale)
    data = subprocess.check_output([FFMPEG, "-v", "error", "-i", str(shot), "-vf", f"crop=1:1:{px}:{py}", "-f", "rawvideo",
                                    "-pix_fmt", "rgb24", "-"], stderr=subprocess.DEVNULL)
    return tuple(data[:3])


def same(a, b, tol=2):
    return max(abs(x - y) for x, y in zip(a, b)) <= tol


def check(name: str, out: Path, closed: str, opened: str, two: bool = False):
    """The hidden directory: rail and bar one surface, page below; shown: rail and directory one surface."""
    rail, bar = rgb(out, closed, 10, 8), rgb(out, closed, 1000, 8)
    page = rgb(out, closed, 700, 60)
    assert same(rail, bar), f"{name}: rail {rail} and top bar {bar} are two surfaces"
    assert not same(bar, page), f"{name}: the page {page} starts on the bar itself"
    assert same(rgb(out, opened, 10, 8), rgb(out, opened, 150, 8)), f"{name}: rail and directory are two surfaces"
    if two:
        assert not same(rgb(out, closed, 1000, 8), rgb(out, closed, 1000, 60)), f"{name}: the page starts on the strip"


# 1: the page header opener; the rail current space closes and reopens the directory
out, log = run("open", "\n".join([
    "shot closed",
    "anchor open-sidebar", "wait 900", "move 700 500", "wait 400", "hoverrow Library", "shot opened",
    "anchor space-rail-library", "wait 900", "move 700 500", "wait 400", "shot rail_closed",
    "anchor space-rail-library", "wait 900", "move 700 500", "wait 400", "hoverrow Library", "shot rail_opened",
]))
check("open", out, "closed", "opened")
check("open", out, "rail_closed", "rail_opened")
print("open: rail/header surface and the directory opener ok")

# 2: a row clicked in the floating preview opens its page
out, log = run("float", "\n".join([
    "move 8 300", "wait 1000", "shot floating",
    "row Beta", "wait 1300", "move 700 500", "wait 400", "showing Beta", "shot after_row",
    "move 8 300", "wait 1000", "clickat Library 0.2 0.5", "wait 1300", "move 700 500", "wait 400", "showing Library",
]))
print("float: rows in the floating preview open their pages")

# 3: a top-level folder name opens its folder page
out, log = run("folder_name", "\n".join([
    "anchor space-rail-library", "wait 900", "move 700 500", "wait 300",
    "row Beta", "wait 1200", "move 700 500", "wait 300", "showing Beta",
    "clickat Library 0.2 0.5", "wait 1200", "move 700 500", "wait 300", "showing Library",
]))
print("folder_name: the top-level row opens its folder page")

# 4: two tabs: the strip opener brings the directory back
out, log = run("strip", "\n".join([
    "anchor space-rail-library", "wait 900", "move 700 500", "wait 300",
    "row Beta", "wait 1200", "move 700 500", "wait 300",
    "key cmd-alt-b", "wait 900", "move 700 500", "wait 400", "shot closed",
    "anchor open-sidebar", "wait 900", "move 700 500", "wait 400", "hoverrow Library", "shot opened",
]))
check("strip", out, "closed", "opened")
print("strip: the strip's opener opens the directory")

# 5: the floating preview pin keeps the directory docked
out, log = run("pin", "\n".join([
    "move 8 300", "wait 1000", "anchor dir-pin", "wait 900",
    "move 700 500", "wait 400", "hoverrow Library", "shot pinned",
]))
assert same(rgb(out, "pinned", 10, 8), rgb(out, "pinned", 150, 8)), "pin: rail and directory are two surfaces"
print("pin: the floating pin docks the directory")

# 6: a document top bar carries the opener (one tab, new_tab off)
out, log = run("doc", "\n".join([
    "anchor space-rail-library", "wait 900", "move 700 500", "wait 300",
    "row Beta", "wait 1200", "move 700 500", "wait 300", "showing Beta",
    "key cmd-alt-b", "wait 900", "move 700 500", "wait 400", "shot closed",
    "anchor open-sidebar", "wait 900", "move 700 500", "wait 400", "hoverrow Library", "shot opened",
]), new_tab=False)
check("doc", out, "closed", "opened")
print("doc: the document top bar opens the directory")

print("ok", work)
