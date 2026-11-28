"""Genera assets/icon.png (256x256) y assets/icon.ico.
Dibujo: un chip con dos bloques de memoria de distinto tamaño (los dos nodos NUMA)."""
import os
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
S = 1024  # se dibuja grande y se achica para que quede suave


def draw():
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle([40, 40, S - 40, S - 40], radius=200, fill=(24, 28, 38, 255))
    # chip central
    cx0, cy0, cx1, cy1 = 300, 330, 724, 754
    for i in range(5):  # patitas
        x = cx0 + 50 + i * 75
        d.rectangle([x, cy1, x + 36, cy1 + 70], fill=(150, 160, 175, 255))
    d.rounded_rectangle([cx0, cy0, cx1, cy1], radius=40, fill=(70, 78, 95, 255))
    d.rounded_rectangle([cx0 + 60, cy0 + 60, cx1 - 60, cy1 - 60], radius=24, fill=(110, 120, 140, 255))
    # nodo 0 (grande, azul) y nodo 1 (chico, naranja)
    d.rounded_rectangle([150, 130, 610, 270], radius=30, fill=(76, 154, 255, 255))
    d.rounded_rectangle([650, 130, 874, 270], radius=30, fill=(242, 140, 40, 255))
    for x in range(190, 590, 60):
        d.rectangle([x, 165, x + 30, 235], fill=(30, 70, 140, 255))
    for x in range(690, 850, 60):
        d.rectangle([x, 165, x + 30, 235], fill=(130, 70, 15, 255))
    # conexiones a cada nodo
    d.rectangle([370, 270, 400, 330], fill=(76, 154, 255, 255))
    d.rectangle([745, 270, 775, 330], fill=(242, 140, 40, 255))
    d.rectangle([640, 300, 775, 330], fill=(242, 140, 40, 255))
    return im


if __name__ == "__main__":
    big = draw()
    png = big.resize((256, 256), Image.LANCZOS)
    png.save(os.path.join(HERE, "icon.png"))
    png.save(os.path.join(HERE, "icon.ico"), sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
    print("icon.png e icon.ico listos")
