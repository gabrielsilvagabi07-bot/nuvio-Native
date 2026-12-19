"""Regenerate Noto Color Emoji sprites with Pillow and fontTools on Debian."""
from pathlib import Path

from fontTools.ttLib import TTFont
from PIL import Image, ImageDraw, ImageFont

output = Path(__file__).resolve().parents[1] / "rust-modules/ui/src"
path = "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf"
font = ImageFont.truetype(path, 109)
codes = sorted(
    cp for cp in TTFont(path).getBestCmap()
    if 0x2000 <= cp < 0xE0000 and cp not in (8205, 8419, 65039)
    and not 0x1F1E6 <= cp <= 0x1F1FF
)
assert (len(codes) + 31) // 32 == 44, "Update atlas dimensions in table.rs"
atlas = Image.new("RGBA", (1024, 1408))
for index, code in enumerate(codes):
    tile = Image.new("RGBA", (136, 136))
    ImageDraw.Draw(tile).text((0, 4), chr(code), font=font, embedded_color=True)
    atlas.paste(tile.resize((32, 32), Image.Resampling.LANCZOS),
                (index % 32 * 32, index // 32 * 32))
(output / "noto.rgba").write_bytes(atlas.tobytes())
(output / "noto_codes.in").write_text(str(codes))
