"""Render the Windows icon frames and the PNGs used by Material Notepad.

Run with `python tools/make_icons.py` (Python 3.10+ and Pillow).
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "assets"
ICON_DIR = ASSETS / "icons"
UI_DIR = ICON_DIR / "ui"
FONTS = ASSETS / "fonts"

ICON_SIZES = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)
ACCENTS = {
    "txt": "#2756A5",
    "cfg": "#9C333C",
    "json": "#994608",
    "md": "#7340A6",
    "ini": "#00675F",
    "log": "#4D596A",
    "csv": "#226742",
}


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    filename = "Roboto-Bold.ttf" if bold else "Roboto-Regular.ttf"
    return ImageFont.truetype(str(FONTS / filename), size)


def draw_icon(name: str, size: int) -> Image.Image:
    # Work in a 32-point grid and downsample for each requested frame.
    scale = size / 4
    art = Image.new('RGBA', (size * 8, size * 8))
    draw = ImageDraw.Draw(art)

    def pt(x, y):
        return (round(x * scale), round(y * scale))

    def box(x, y, w, h, radius, color):
        draw.rounded_rectangle([pt(x, y), pt(x + w, y + h)], round(radius * scale), fill=color)

    def dot(x, y, r, color):
        draw.ellipse([pt(x - r, y - r), pt(x + r, y + r)], fill=color)

    def stroke(points, color, width=2.2):
        draw.line([pt(x, y) for x, y in points], fill=color, width=round(width * scale), joint='curve')
        for x, y in points:
            dot(x, y, width / 2, color)

    def polygon(points, color):
        draw.polygon([pt(x, y) for x, y in points], fill=color)

    if name == 'app':
        box(2, 2, 28, 28, 6, '#62439F')
        box(8, 6, 17, 20, 2.8, '#FCF7FF')
        box(8, 6, 4, 20, 1, '#DAC9FF')
        for y in (10, 16, 22):
            box(5.5, y - 0.9, 5, 1.8, 0.9, '#DAC9FF')
        for (y, w) in ((11, 8), (16, 8), (21, 5)):
            box(14, y - 0.85, w, 1.7, 0.8, '#62439F')
    else:
        accent = ACCENTS[name]
        paper, fold = '#FEFAFF', '#E2D6F1'
        # A visible outline holds the document silhouette on white Explorer backgrounds.
        box(4, 2, 24, 28, 4, '#888092')
        box(5, 3, 22, 26, 3, paper)
        polygon([(20, 2), (29, 1), (29, 11)], (0, 0, 0, 0))
        polygon([(20, 3), (27, 10), (20, 10)], fold)
        stroke([(20, 2.4), (27.5, 10)], '#888092', 0.85)

        if size >= 32:
            box(4, 16, 24, 14, 3, accent)
            label_font = font(round(scale * (8.2 if name == 'json' else 9.2)), True)
            draw.text(pt(16, 23), name.upper(), font=label_font, anchor='mm', fill='white')
        else:
            box(6.7, 10.8, 18.6, 16.3, 3.2, accent)
            white = '#FFFFFF'
            match name:
                case 'txt':
                    for y, right in ((14.7, 21), (19, 21), (23.3, 17.7)):
                        stroke([(11, y), (right, y)], white)
                case 'cfg':
                    for y, x in ((16, 14), (22, 19.5)):
                        stroke([(11, y), (21, y)], white, 1.6)
                        dot(x, y, 2.2, white)
                case 'json':
                    for x, side in ((14.5, 1), (17.5, -1)):
                        stroke([(x, 14.3), (x - 2*side, 15.3), (x - 2*side, 17.7),
                                (x - 4*side, 19), (x - 2*side, 20.3), (x - 2*side, 22.7),
                                (x, 23.7)], white, 1.7)
                case 'md':
                    for x in (14.5, 19.3):
                        stroke([(x, 14.4), (x - 2, 23.5)], white, 1.9)
                    for y in (17.3, 20.9):
                        stroke([(10.8, y), (21.5, y)], white, 1.7)
                case 'ini':
                    for x, side in ((14.5, 1), (17.5, -1)):
                        stroke([(x, 14.7), (x - 3*side, 14.7),
                                (x - 3*side, 23.3), (x, 23.3)], white, 1.9)
                case 'log':
                    for y in (15.2, 19, 22.8):
                        dot(11.7, y, 1.13, white)
                        stroke([(16, y), (21, y)], white, 1.7)
                case 'csv':
                    stroke([(11, 14.5), (21, 14.5), (21, 23.5), (11, 23.5), (11, 14.5)], white, 1.8)
                    stroke([(16, 14.5), (16, 23.5)], white, 1.5)
                    stroke([(11, 19), (21, 19)], white, 1.5)

    return art.resize((size, size), Image.Resampling.LANCZOS)


def save_ico(name: str, path: Path) -> None:
    frames = [draw_icon(name, size) for size in ICON_SIZES]
    frames[-1].save(
        path,
        sizes=[(size, size) for size in ICON_SIZES],
        append_images=frames[:-1],
    )


def save_preview() -> None:
    sheet = Image.new("RGBA", (1120, 440), "#F2EFF6")
    draw = ImageDraw.Draw(sheet)
    draw.text((40, 30), "Material Notepad", fill="#21182D", font=font(36, True))
    draw.text((42, 78), "Windows icons · light and dark backgrounds", fill="#554A61", font=font(18))
    names = ("app", *ACCENTS)
    centers = [230 + 110 * index for index in range(len(names))]
    for x, name in zip(centers, names):
        draw.text((x, 131), "App" if name == "app" else f".{name}",
                  fill="#21182D", font=font(16, True), anchor="mm")
    for y, background, foreground in ((150, "#FFFFFF", "#21182D"), (213, "#242126", "#F0E9FC")):
        draw.rounded_rectangle((40, y, 1080, y + 51), radius=13, fill=background)
        draw.text((56, y + 25), "16 px     24 px", fill=foreground, font=font(15), anchor="lm")
        for x, name in zip(centers, names):
            sheet.alpha_composite(draw_icon(name, 16), (x - 27, y + 17))
            sheet.alpha_composite(draw_icon(name, 24), (x + 5, y + 13))
    draw.text((56, 348), "96 px", fill="#554A61", font=font(15), anchor="lm")
    for x, name in zip(centers, names):
        sheet.alpha_composite(draw_icon(name, 96), (x - 48, 300))
    sheet = sheet.convert("RGB")
    for path in (ICON_DIR / "preview.png", ROOT / "docs" / "screenshots" / "icons-preview.png"):
        sheet.save(path, optimize=True)


def main() -> None:
    UI_DIR.mkdir(parents=True, exist_ok=True)
    save_ico("app", ASSETS / "icon.ico")
    draw_icon("app", 96).save(UI_DIR / "app.png")
    for name in ACCENTS:
        save_ico(name, ICON_DIR / f"{name}.ico")
        draw_icon(name, 24).save(UI_DIR / f"{name}.png")
    save_preview()


if __name__ == "__main__":
    main()
