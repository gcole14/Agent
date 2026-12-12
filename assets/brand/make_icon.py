"""Regenerate the Agent app icon from assets/brand/agent.png (transparent). Requires Pillow."""
from pathlib import Path

from PIL import Image, ImageChops, ImageFilter

here = Path(__file__).resolve().parent
out = here.parents[1] / "crates/launcher/assets"
art = Image.open(here / "agent.png").convert("RGBA")

# Drop stray specks around the figure: a morphological opening keeps only large shapes.
alpha = art.getchannel("A")
solid = alpha.point(lambda a: 255 if a > 24 else 0)
body = solid.filter(ImageFilter.MinFilter(15)).filter(ImageFilter.MaxFilter(21))
art.putalpha(ImageChops.multiply(alpha, body))

bust = art.crop((107, 30, 1147, 1070))  # Head, neck and shoulders for large sizes.
head = art.crop((277, 60, 977, 760))  # Head fills small sizes so the eyes stay visible.


def frame(source: Image.Image, size: int) -> Image.Image:
    return source.resize((size, size), Image.LANCZOS)


frames = [frame(bust if size >= 48 else head, size) for size in (256, 128, 64, 48, 32, 24, 16)]
frames[0].save(here / "agent.ico", sizes=[f.size for f in frames], append_images=frames[1:])
frame(bust, 128).save(out / "agent.png")
art.save(here / "agent-clean.png")
