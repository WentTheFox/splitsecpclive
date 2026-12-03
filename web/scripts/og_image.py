"""Makes the picture shown when a link to the site is shared (public/og-image.jpg).

Usage, from web/: python scripts/og_image.py BOLD_FONT REGULAR_FONT
(TrueType files). The current one used Segoe UI: segoeuib.ttf and segoeui.ttf.
"""

import sys

from PIL import Image, ImageDraw, ImageFont

SIZE = (1200, 630)
# The part of the still with the plane and the car, above the race's own readouts.
CROP = (255, 0, 2445, 1150)
LOGO = 132
MARGIN = 56

bold, regular = sys.argv[1:3]
picture = Image.open("resources/video/race-still-2.webp").convert("RGB").crop(CROP).resize(SIZE, Image.LANCZOS)

# Darken the left, where the name goes, fading out before the middle of the plane.
shade = Image.linear_gradient("L").rotate(-90).resize((820, SIZE[1])).point(lambda v: v * 200 // 255)
mask = Image.new("L", SIZE, 0)
mask.paste(shade, (0, 0))
picture.paste((8, 10, 14), (0, 0), mask)

logo = Image.open("../desktop/assets/icon.ico")
logo.size = (256, 256)
logo = logo.convert("RGBA").resize((LOGO, LOGO), Image.LANCZOS)
picture.paste(logo, (MARGIN, MARGIN), logo)

draw = ImageDraw.Draw(picture)
y = MARGIN + LOGO + 28
for text, font, colour in (
    ("Split/Second", ImageFont.truetype(bold, 88), (255, 255, 255)),
    ("Community Multiplayer Server", ImageFont.truetype(regular, 38), (238, 240, 243)),
):
    # A soft edge keeps the letters readable over the sky.
    draw.text((MARGIN + 2, y + 2), text, font=font, fill=(0, 0, 0))
    draw.text((MARGIN, y), text, font=font, fill=colour)
    y += font.size + 20

picture.save("public/og-image.jpg", quality=86, optimize=True, progressive=True)
