import json
import math
import random
import struct
import sys
import zlib
from pathlib import Path

COLORS = [(96, 66, 44), (52, 92, 44), (84, 128, 52), (124, 122, 118), (160, 158, 150), (150, 170, 62)]
LETTERS = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz-_"
CELLS, SIZE = 112, 112.0


class Shape:
    def __init__(self):
        self.points, self.normals, self.corners = [], [], []

    def face(self, color, corners):
        a, b, c = corners
        u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
        n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
        size = math.sqrt(sum(x * x for x in n)) or 1.0
        for point in corners:
            self.points.append(point)
            self.normals.append([x / size for x in n])
            self.corners.append(((color + 0.5) / len(COLORS), 0.5))

    def cone(self, color, low, high, wide, top=0.0, sides=9, turn=0.0, jag=0.0, center=(0, 0)):
        ring = lambda y, r: [
            (
                center[0] + math.cos(turn + 2 * math.pi * s / sides) * r * (1 + jag * (s % 2)),
                y - jag * wide * 0.3 * (s % 2),
                center[1] + math.sin(turn + 2 * math.pi * s / sides) * r * (1 + jag * (s % 2)),
            )
            for s in range(sides)
        ]
        under, over = ring(low, wide), ring(high, top)
        for s in range(sides):
            n = (s + 1) % sides
            self.face(color, (under[s], over[s], under[n]))
            if top > 0:
                self.face(color, (over[s], over[n], under[n]))
            self.face(color, (under[s], under[n], (center[0], low, center[1])))

    def blob(self, color, middle, size, chance, rough=0.18):
        t = (1 + math.sqrt(5)) / 2
        base = [(-1, t, 0), (1, t, 0), (-1, -t, 0), (1, -t, 0), (0, -1, t), (0, 1, t)]
        base += [(0, -1, -t), (0, 1, -t), (t, 0, -1), (t, 0, 1), (-t, 0, -1), (-t, 0, 1)]
        faces = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4)]
        faces += [(11, 10, 2), (10, 7, 6), (7, 1, 8), (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8)]
        faces += [(3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1)]
        known = {}

        def place(way):
            length = math.sqrt(sum(x * x for x in way))
            key = tuple(round(x / length, 4) for x in way)
            if key not in known:
                far = 1 + chance.uniform(-rough, rough)
                known[key] = tuple(middle[i] + key[i] * size[i] * far for i in range(3))
            return known[key]

        for face in faces:
            a, b, c = (base[i] for i in face)
            ab, bc, ca = ([(p + q) / 2 for p, q in zip(x, y)] for x, y in ((a, b), (b, c), (c, a)))
            for corners in ((a, ab, ca), (b, bc, ab), (c, ca, bc), (ab, bc, ca)):
                self.face(color, tuple(place(corner) for corner in corners))


def pine(chance):
    shape = Shape()
    shape.cone(0, -0.3, 1.6, 0.2, 0.13, 7)
    for step in range(5):
        shape.cone(1, 0.9 + step * 0.95, 2.5 + step * 1.05, 1.65 - step * 0.28, 0.0, 12, step * 0.7, 0.16)
    return shape


def tree(chance):
    shape = Shape()
    shape.cone(0, -0.3, 2.6, 0.24, 0.14, 8)
    for middle, size in [((0, 3.6, 0), 1.5), ((0.9, 3.0, 0.3), 1.0), ((-0.8, 3.1, -0.4), 1.05), ((0.1, 3.1, -1.0), 0.95)]:
        shape.blob(2, middle, (size, size * 0.85, size), chance)
    return shape


def bush(chance):
    shape = Shape()
    for middle, size in [((0, 0.35, 0), 0.6), ((0.45, 0.25, 0.2), 0.42), ((-0.4, 0.28, 0.15), 0.45)]:
        shape.blob(5, middle, (size, size * 0.8, size), chance)
    return shape


def rock(chance):
    shape = Shape()
    shape.blob(3, (0, 0.25, 0), (0.85, 0.55, 0.65), chance, 0.28)
    shape.blob(4, (0.75, 0.1, 0.35), (0.38, 0.28, 0.34), chance, 0.28)
    return shape


def picture(path):
    side = 16
    row = b"\0" + b"".join(bytes(color) * side for color in COLORS)
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    head = struct.pack(">IIBBBBB", side * len(COLORS), side, 8, 2, 0, 0, 0)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(row * side, 9)) + chunk(b"IEND", b"")
    )


def write(folder, name, shape):
    data, views, accessors = bytearray(), [], []
    for rows, kind in ((shape.points, "VEC3"), (shape.normals, "VEC3"), (shape.corners, "VEC2")):
        start = len(data)
        for row in rows:
            data += struct.pack(f"<{len(row)}f", *row)
        views.append({"buffer": 0, "byteOffset": start, "byteLength": len(data) - start, "target": 34962})
        accessors.append({"bufferView": len(views) - 1, "componentType": 5126, "count": len(rows), "type": kind})
    accessors[0]["min"] = [min(column) for column in zip(*shape.points)]
    accessors[0]["max"] = [max(column) for column in zip(*shape.points)]
    start = len(data)
    data += struct.pack(f"<{len(shape.points)}H", *range(len(shape.points)))
    views.append({"buffer": 0, "byteOffset": start, "byteLength": len(data) - start, "target": 34963})
    accessors.append({"bufferView": 3, "componentType": 5123, "count": len(shape.points), "type": "SCALAR"})
    look = {"baseColorTexture": {"index": 0}, "metallicFactor": 0.0, "roughnessFactor": 0.85}
    primitive = {"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}
    document = {
        "asset": {"version": "2.0", "generator": "ThrustEditor tools/meadow.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": name, "mesh": 0}],
        "meshes": [{"name": name, "primitives": [primitive]}],
        "materials": [{"name": name, "pbrMetallicRoughness": look}],
        "textures": [{"source": 0}],
        "images": [{"uri": "nature.png"}],
        "buffers": [{"uri": f"{name}.bin", "byteLength": len(data)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    (folder / f"{name}.bin").write_bytes(data)
    (folder / f"{name}.gltf").write_text(json.dumps(document, separators=(",", ":")), newline="\n")


def smooth(low, high, value):
    t = max(0.0, min(1.0, (value - low) / (high - low)))
    return t * t * (3 - 2 * t)


def relief():
    chance = random.Random(4)
    waves = [(chance.uniform(0.03, 0.11), chance.uniform(0, 6.3), chance.uniform(0, 6.3)) for _ in range(9)]

    def height(x, z):
        away = math.hypot(x, z)
        rolling = sum(math.sin((x * math.cos(t) + z * math.sin(t)) * f + p) for f, p, t in waves) / 4
        rim = smooth(34, 54, away) * (9 + 5 * math.sin(math.atan2(z, x) * 3 + 1) + 3 * rolling)
        knoll = 7.5 * math.exp(-((x + 20) ** 2 + (z + 16) ** 2) / 120)
        pond = -1.6 * math.exp(-((x - 17) ** 2 + (z + 12) ** 2) / 60)
        return 0.55 * rolling * smooth(6, 18, away) + rim + knoll + pond

    def paint(x, z):
        way = abs(x - 6 * math.sin(z * 0.09))
        if math.hypot(x - 17, z + 12) < 7:
            return 2
        if way < 1.5 and abs(z) < 38 or math.hypot(x, z) < 3.6:
            return 1
        if height(x, z) > 15.5:
            return 4
        if height(x, z) > 11.5:
            return 3
        return 0

    return height, paint


def thing(number, name, position, parent=0, turn=0.0, size=1.0, **parts):
    size = size if isinstance(size, list) else [size] * 3
    place = {"position": [round(x, 3) for x in position], "rotation": [0, round(turn, 1), 0], "scale": size}
    return {"id": number, "parent": parent, "parts": {"Name": {"text": name}, "Place": place, **parts}}


def scene():
    height, paint = relief()
    step = SIZE / CELLS
    heights, layers = [], []
    for row in range(CELLS + 1):
        for column in range(CELLS + 1):
            x, z = column * step - SIZE / 2, row * step - SIZE / 2
            number = round(height(x, z) * 1024) + (1 << 17)
            heights += [LETTERS[number >> shift & 63] for shift in (12, 6, 0)]
            layers.append(str(paint(x, z)))
    land = {"size": SIZE, "cells": CELLS, "grass": 9.0, "heights": "".join(heights), "paint": "".join(layers)}
    fixed = {"motion": "Fixed"}
    things = [thing(1, "Meadow", (0, 0, 0), Land=land, Body=fixed)]
    person = {"Body": {"motion": "Free", "density": 1.0}, "Person": {}}
    person["Sound"] = {"file": "sounds/step.wav", "volume": 0.3}
    things.append(thing(2, "Player", (0, height(0, 9) + 0.05, 9), **person))
    things.append(thing(3, "Camera", (0.3, height(0, 12) + 1.9, 12.3), Camera={}))
    model = lambda path: {"shape": "Model", "model": path}
    actor = {"standing": "Idle", "walking": "Walk", "running": "Run", "walk_speed": 1.2, "run_speed": 3.2}
    for number, (name, x, z, walker) in enumerate(
        [("Robot friend", 3, 4, {"follow": "Player", "speed": 3.0, "near": 2.2}), ("Wanderer", -6, -6, {"wander": 12.0})]
    ):
        own = {"Look": model("models/robot/robot.gltf"), "Actor": actor, "Walker": walker}
        things.append(thing(4 + number, name, (x, height(x, z), z), size=0.8, **own))
    chance, taken, number = random.Random(11), [], 10
    kinds = [("pine", 70, 3.2, 1.0), ("tree", 26, 4.5, 1.0), ("rock", 22, 3.0, 1.0), ("bush", 34, 2.0, 1.0)]
    for name, count, gap, scale in kinds:
        left = count
        while left:
            x, z = chance.uniform(-50, 50), chance.uniform(-50, 50)
            slope = math.hypot(height(x + 0.5, z) - height(x - 0.5, z), height(x, z + 0.5) - height(x, z - 0.5))
            if paint(x, z) not in (0, 3) or slope > 0.6 or any(math.hypot(x - a, z - b) < gap for a, b in taken):
                continue
            if math.hypot(x, z - 6) < 8 or name == "pine" and math.hypot(x, z) < 20:
                continue
            taken.append((x, z))
            size = round(scale * chance.uniform(0.75, 1.3), 2)
            own = {"Look": model(f"models/nature/{name}.gltf"), **({} if name == "bush" else {"Body": fixed})}
            title = name.capitalize() if left == count else f"{name.capitalize()} {count - left + 1}"
            place = (x, height(x, z) - 0.05, z)
            things.append(thing(number, title, place, 1, chance.uniform(0, 360), size, **own))
            number, left = number + 1, left - 1
    weather = {"hour": 16.0, "clouds": 0.35, "mist": 0.06, "wind": 0.5}
    return {"version": 1, "world": {"Weather": weather}, "things": things}


def main(folder):
    nature = folder / "assets" / "models" / "nature"
    nature.mkdir(parents=True, exist_ok=True)
    picture(nature / "nature.png")
    for name, make in (("pine", pine), ("tree", tree), ("bush", bush), ("rock", rock)):
        write(nature, name, make(random.Random(3)))
    (folder / "scenes").mkdir(exist_ok=True)
    text = json.dumps(scene(), indent=1)
    (folder / "scenes" / "main.scene.json").write_text(text + "\n", newline="\n", encoding="utf-8")


main(Path(sys.argv[1]))
