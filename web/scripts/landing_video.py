"""Cuts chosen sections of a race recording into the landing page loop.

Usage (in WSL): python3 -I landing_video.py RECORDING OUTPUT_DIR START-END...
(seconds into the recording). Encodes like WentTheNuxt's muted intro video: 240p,
20 fps, with a slight blur so that it compresses well.

The current loop: the start, the wrecks and explosions, and the finish:
5.5-11 52-57.5 128.5-138 160-163.5 185-193 211-220
"""

import os
import subprocess
import sys
import tempfile

SOURCE, OUT = sys.argv[1], sys.argv[2]
SECTIONS = [tuple(map(float, section.split("-"))) for section in sys.argv[3:]]
if not SECTIONS:
    sys.exit(__doc__)


def run(*args):
    return subprocess.run(
        ["ffmpeg", "-nostdin", "-hide_banner", *args], check=True, capture_output=True, text=True, errors="replace"
    ).stderr


inputs, chains = [], ""
for i, (start, end) in enumerate(SECTIONS):
    inputs += ["-ss", str(start), "-t", str(end - start), "-i", SOURCE]
    chains += f"[{i}:v]scale=422:240:force_original_aspect_ratio=increase,crop=422:240,fps=20,gblur=sigma=0.9,setsar=1[v{i}];"
chains += "".join(f"[v{i}]" for i in range(len(SECTIONS))) + f"concat=n={len(SECTIONS)}:v=1:a=0[v]"

os.makedirs(OUT, exist_ok=True)
common = ["-map_metadata", "-1", "-an", "-pix_fmt", "yuv420p"]
with tempfile.TemporaryDirectory() as work:
    master = os.path.join(work, "master.mkv")
    run("-y", *inputs, "-filter_complex", chains, "-map", "[v]", "-c:v", "libx264", "-qp", "0", master)
    encoders = {
        "race.webm": ["-c:v", "libvpx-vp9", "-b:v", "170k", "-deadline", "best", "-cpu-used", "0", "-row-mt", "1",
                      "-g", "200", "-auto-alt-ref", "1", "-lag-in-frames", "25"],
        "race.mp4": ["-c:v", "libx264", "-preset", "veryslow", "-profile:v", "high", "-b:v", "185k",
                     "-movflags", "+faststart"],
    }
    for name, options in encoders.items():
        stats = os.path.join(work, name)
        run("-y", "-i", master, *common, *options, "-pass", "1", "-passlogfile", stats, "-f", "null", "-")
        run("-y", "-i", master, *common, *options, "-pass", "2", "-passlogfile", stats, os.path.join(OUT, name))
    run("-y", "-ss", "3", "-i", master, "-frames:v", "1", "-q:v", "8", os.path.join(OUT, "race-poster.jpg"))

for name in sorted(os.listdir(OUT)):
    print(f"{name}: {os.path.getsize(os.path.join(OUT, name)) / 1024:.0f} KiB")
