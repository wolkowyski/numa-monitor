"""Draws assets/icon.png (256 x 256) and assets/icon.ico.

Mixed RAM on a green board: node 0 has two rows of chips, one per channel, and node 1 only
one, half as much memory. The colors are the ones of the window.
"""
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).parent
SIZE = 1024  # drawn large and scaled down, so the edges are smooth
GROUND, SOCKET, SILK = "#0F2A21", "#345E4E", "#ECF1E8"
GOLD, BLUE = "#E0A91B", "#3C9BD6"


def draw():
    image = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    d = ImageDraw.Draw(image)
    d.rounded_rectangle([24, 24, 1000, 1000], radius=190, fill=GROUND)

    def chips(top, rows, color):
        for column in range(3):
            for row in range(rows):
                x, y = 400 + column * 162, top + row * 162
                d.rounded_rectangle([x, y, x + 136, y + 136], radius=24, fill=color)

    # The socket, with the mark of pin 1.
    d.rounded_rectangle([118, 220, 304, 518], radius=30, fill=SOCKET)
    d.polygon([(142, 244), (200, 244), (142, 302)], fill=SILK)
    # A trace per channel: two for node 0 and one for node 1.
    d.rectangle([304, 275, 400, 301], fill=GOLD)
    d.rectangle([304, 437, 400, 463], fill=GOLD)
    d.line([(211, 518), (211, 699), (248, 736), (400, 736)], fill=BLUE, width=26, joint="curve")
    chips(220, 2, GOLD)
    chips(668, 1, BLUE)
    return image


if __name__ == "__main__":
    icon = draw().resize((256, 256), Image.LANCZOS)
    icon.save(HERE / "icon.png", optimize=True)
    icon.save(HERE / "icon.ico", sizes=[(s, s) for s in (16, 24, 32, 48, 64, 128, 256)])
