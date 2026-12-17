"""Makes the itch.io page art from the game's own painted menu backdrop:
itch/cover.png (630x500, the store thumbnail), itch/banner.png (960x300, page header) and
itch/background.jpg (1920x1200, page background: blurred, darkened, fading to BG at the bottom).
Run with any Python that has Pillow, e.g. ~/.local/share/uv/tools/rembg/bin/python."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "crates/app/assets"
OUT = ROOT / "itch"
GOLD = (240, 196, 92)
# The theme's background colour on itch; the background picture fades into it.
BG = (18, 14, 10)
DARK = (40, 22, 8)


def fit(img, w, h, focus_y=0.45):
    """Scales `img` to cover w x h, cropping around a vertical focus point."""
    s = max(w / img.width, h / img.height)
    img = img.resize((round(img.width * s), round(img.height * s)), Image.LANCZOS)
    x = (img.width - w) // 2
    y = min(max(round(img.height * focus_y - h / 2), 0), img.height - h)
    return img.crop((x, y, x + w, y + h))


def shade(img, top, bottom):
    """Darkens the image towards the top and bottom edges so text reads."""
    w, h = img.size
    grad = Image.new("L", (1, h))
    for y in range(h):
        t = y / (h - 1)
        grad.putpixel((0, y), int(255 * max(top * (1 - t / 0.45), 0, bottom * (t - 0.55) / 0.45)))
    black = Image.new("RGB", img.size, (10, 6, 4))
    return Image.composite(black, img, grad.resize((w, h)))


def title(draw_img, text, font, cx, cy, fill=GOLD, outline=DARK, glow=12):
    """Gold title with a dark outline and a soft shadow, centred on (cx, cy)."""
    layer = Image.new("RGBA", draw_img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    box = d.textbbox((0, 0), text, font=font)
    x, y = cx - (box[0] + box[2]) / 2, cy - (box[1] + box[3]) / 2
    shadow = Image.new("RGBA", draw_img.size, (0, 0, 0, 0))
    ImageDraw.Draw(shadow).text((x, y + 4), text, font=font, fill=(0, 0, 0, 220))
    shadow = shadow.filter(ImageFilter.GaussianBlur(glow))
    d.text((x, y), text, font=font, fill=fill, stroke_width=max(2, font.size // 22), stroke_fill=outline)
    draw_img.alpha_composite(shadow)
    draw_img.alpha_composite(layer)


def rule(img, cx, y, half):
    d = ImageDraw.Draw(img)
    d.line((cx - half, y, cx + half, y), fill=GOLD + (230,), width=2)
    r = 6
    d.polygon([(cx, y - r), (cx + r, y), (cx, y + r), (cx - r, y)], fill=(200, 40, 30), outline=GOLD)


def main():
    OUT.mkdir(exist_ok=True)
    menu = Image.open(ASSETS / "art/backdrop/menu.jpg").convert("RGB")
    sc = str(ASSETS / "font-alegreya/AlegreyaSansSC-Bold.ttf")

    cover = shade(fit(menu, 630, 500, 0.5), 0.75, 0.85).convert("RGBA")
    title(cover, "Realmforge", ImageFont.truetype(sc, 84), 315, 92)
    rule(cover, 315, 148, 150)
    title(cover, "Raise your banner. Take the realm.", ImageFont.truetype(sc, 26), 315, 178, fill=(245, 232, 205), glow=6)
    title(cover, "Turn-based fantasy strategy", ImageFont.truetype(sc, 24), 315, 462, fill=(245, 232, 205), glow=6)
    cover.convert("RGB").save(OUT / "cover.png", optimize=True)

    banner = shade(fit(menu, 960, 300, 0.42), 0.8, 0.6).convert("RGBA")
    title(banner, "Realmforge", ImageFont.truetype(sc, 96), 480, 120)
    rule(banner, 480, 186, 180)
    title(banner, "Raise your banner. Take the realm.", ImageFont.truetype(sc, 28), 480, 218, fill=(245, 232, 205), glow=6)
    banner.convert("RGB").save(OUT / "banner.png", optimize=True)

    # Behind the page's content column: soft and dark so text over it stays readable.
    back = fit(Image.open(ASSETS / "art/backdrop/town.emberkin.jpg").convert("RGB"), 1920, 1200, 0.45)
    back = back.filter(ImageFilter.GaussianBlur(6))
    back = Image.blend(back, Image.new("RGB", back.size, BG), 0.45)
    fade = Image.new("L", (1, 1200))
    for y in range(1200):
        fade.putpixel((0, y), int(255 * min(max((y - 600) / 600, 0), 1) ** 1.4))
    back = Image.composite(Image.new("RGB", back.size, BG), back, fade.resize(back.size))
    back.save(OUT / "background.jpg", quality=86, optimize=True, progressive=True)


if __name__ == "__main__":
    main()
