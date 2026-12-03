"""Cuts the loudest sections of a race recording into the landing page loop.

Usage (in WSL): python3 -I landing_video.py RECORDING OUTPUT_DIR
Encodes like WentTheNuxt's muted intro video: 240p, 20 fps, about 150 kbit/s.
"""

import os
import re
import subprocess
import sys
import tempfile

SOURCE, OUT = sys.argv[1], sys.argv[2]
WANTED = 48  # seconds of loop


def run(*args):
    return subprocess.run(
        ["ffmpeg", "-nostdin", "-hide_banner", *args], check=True, capture_output=True, text=True, errors="replace"
    ).stderr


# Loudness per second.
log = run("-nostats", "-i", SOURCE, "-vn", "-af", "ebur128", "-f", "null", "-")
totals = {}
for t, m in re.findall(r" t: *([\d.]+) .*? M: *(-?[\d.]+)", log):
    totals.setdefault(int(float(t)), []).append(float(m))
level = [sum(v) / len(v) for _, v in sorted(totals.items())]

# The race is where it is not menu-quiet.
loud = [t for t, v in enumerate(level) if v > -15]
first, last = loud[0] + 3, loud[-1]
smooth = {t: sum(level[t - 1 : t + 2]) / 3 for t in range(first, last)}
limit = sorted(smooth.values())[int(len(smooth) * 0.65)]

# Sustained loud runs of at least 4 s, longest first until there is enough.
runs, start = [], None
for t in range(first, last + 1):
    if smooth.get(t, -99) >= limit:
        start = t if start is None else start
    elif start is not None:
        if t - start >= 4:
            runs.append((t - start, sum(level[start:t]) / (t - start), start))
        start = None
picked, total = [], 0
for length, _, start in sorted(runs, reverse=True):
    if total >= WANTED:
        break
    length = min(length, 10)
    picked.append((start, length))
    total += length
picked.sort()
print("sections (start+length):", " ".join(f"{s}+{n}" for s, n in picked), f"= {total} s")

inputs, chains = [], ""
for i, (start, length) in enumerate(picked):
    inputs += ["-ss", str(start), "-t", str(length), "-i", SOURCE]
    chains += f"[{i}:v]scale=422:240:force_original_aspect_ratio=increase,crop=422:240,fps=20,gblur=sigma=0.9,setsar=1[v{i}];"
chains += "".join(f"[v{i}]" for i in range(len(picked))) + f"concat=n={len(picked)}:v=1:a=0[v]"

os.makedirs(OUT, exist_ok=True)
common = ["-map_metadata", "-1", "-an", "-pix_fmt", "yuv420p"]
with tempfile.TemporaryDirectory() as work:
    master = os.path.join(work, "master.mkv")
    run("-y", *inputs, "-filter_complex", chains, "-map", "[v]", "-c:v", "libx264", "-qp", "0", master)
    encoders = {
        "race.webm": ["-c:v", "libvpx-vp9", "-b:v", "130k", "-deadline", "best", "-cpu-used", "0", "-row-mt", "1",
                      "-g", "200", "-auto-alt-ref", "1", "-lag-in-frames", "25"],
        "race.mp4": ["-c:v", "libx264", "-preset", "veryslow", "-profile:v", "high", "-b:v", "140k",
                     "-movflags", "+faststart"],
    }
    for name, options in encoders.items():
        stats = os.path.join(work, name)
        run("-y", "-i", master, *common, *options, "-pass", "1", "-passlogfile", stats, "-f", "null", "-")
        run("-y", "-i", master, *common, *options, "-pass", "2", "-passlogfile", stats, os.path.join(OUT, name))
    run("-y", "-ss", "3", "-i", master, "-frames:v", "1", "-q:v", "8", os.path.join(OUT, "race-poster.jpg"))

for name in sorted(os.listdir(OUT)):
    print(f"{name}: {os.path.getsize(os.path.join(OUT, name)) / 1024:.0f} KiB")
