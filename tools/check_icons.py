"""Verify the generated icon frames and the artwork embedded in the application."""

from PIL import Image, ImageChops

from make_icons import ACCENTS, ASSETS, ICON_DIR, ICON_SIZES, UI_DIR, draw_icon


def same_pixels(actual: Image.Image, expected: Image.Image) -> bool:
    return not any(band.getbbox() for band in ImageChops.difference(actual, expected).split())


def main() -> None:
    for name in ("app", *ACCENTS):
        path = ASSETS / "icon.ico" if name == "app" else ICON_DIR / f"{name}.ico"
        with Image.open(path) as ico:
            assert ico.ico.sizes() == {(size, size) for size in ICON_SIZES}, f"Missing frame in {path}"
            for size in ICON_SIZES:
                frame = ico.ico.getimage((size, size)).convert("RGBA")
                assert same_pixels(frame, draw_icon(name, size)), f"Unexpected {size}px frame in {path}"
            with Image.open(UI_DIR / f"{name}.png") as png:
                assert same_pixels(png.convert("RGBA"), ico.ico.getimage(png.size).convert("RGBA")), f"UI icon differs for {name}"
        print(f"{name:5} all {len(ICON_SIZES)} frames and the UI icon match")


if __name__ == "__main__":
    main()
