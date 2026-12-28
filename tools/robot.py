import json
import math
import struct
import sys
import zlib
from pathlib import Path

COLORS = [(242, 140, 64), (58, 64, 82), (230, 234, 240), (92, 214, 190)]
JOINTS = [
    ("Hips", None, (0, 0.92, 0)),
    ("Chest", 0, (0, 0.16, 0)),
    ("Head", 1, (0, 0.48, 0)),
    ("ArmL", 1, (0.27, 0.36, 0)),
    ("HandL", 3, (0, -0.3, 0)),
    ("ArmR", 1, (-0.27, 0.36, 0)),
    ("HandR", 5, (0, -0.3, 0)),
    ("LegL", 0, (0.12, -0.04, 0)),
    ("FootL", 7, (0, -0.42, 0)),
    ("LegR", 0, (-0.12, -0.04, 0)),
    ("FootR", 9, (0, -0.42, 0)),
]
BOXES = [
    (0, 1, (0, 0.02, 0), (0.32, 0.18, 0.2)),
    (1, 0, (0, 0.2, 0), (0.44, 0.44, 0.27)),
    (1, 3, (0, 0.24, 0.14), (0.16, 0.12, 0.03)),
    (2, 2, (0, 0.17, 0), (0.34, 0.28, 0.3)),
    (2, 1, (0, 0.18, 0.15), (0.26, 0.12, 0.02)),
    (2, 3, (0.06, 0.18, 0.162), (0.045, 0.06, 0.01)),
    (2, 3, (-0.06, 0.18, 0.162), (0.045, 0.06, 0.01)),
    (2, 1, (0, 0.35, 0), (0.03, 0.1, 0.03)),
    (2, 0, (0, 0.42, 0), (0.07, 0.07, 0.07)),
    (3, 1, (0, -0.13, 0), (0.1, 0.3, 0.11)),
    (4, 0, (0, -0.12, 0), (0.13, 0.26, 0.14)),
    (4, 2, (0, -0.29, 0), (0.1, 0.09, 0.11)),
    (5, 1, (0, -0.13, 0), (0.1, 0.3, 0.11)),
    (6, 0, (0, -0.12, 0), (0.13, 0.26, 0.14)),
    (6, 2, (0, -0.29, 0), (0.1, 0.09, 0.11)),
    (7, 1, (0, -0.2, 0), (0.12, 0.4, 0.13)),
    (8, 0, (0, -0.19, 0), (0.15, 0.36, 0.16)),
    (8, 2, (0, -0.42, 0.05), (0.16, 0.08, 0.28)),
    (9, 1, (0, -0.2, 0), (0.12, 0.4, 0.13)),
    (10, 0, (0, -0.19, 0), (0.15, 0.36, 0.16)),
    (10, 2, (0, -0.42, 0.05), (0.16, 0.08, 0.28)),
]
FACES = [
    ((1, 0, 0), (0, 0, -1), (0, 1, 0)),
    ((-1, 0, 0), (0, 0, 1), (0, 1, 0)),
    ((0, 1, 0), (1, 0, 0), (0, 0, -1)),
    ((0, -1, 0), (1, 0, 0), (0, 0, 1)),
    ((0, 0, 1), (1, 0, 0), (0, 1, 0)),
    ((0, 0, -1), (-1, 0, 0), (0, 1, 0)),
]


def turn(x=0.0, y=0.0, z=0.0):
    def about(axis, angle):
        half = math.radians(angle) / 2
        out = [0.0, 0.0, 0.0, math.cos(half)]
        out[axis] = math.sin(half)
        return out

    def times(a, b):
        ax, ay, az, aw = a
        bx, by, bz, bw = b
        return [
            aw * bx + ax * bw + ay * bz - az * by,
            aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw,
            aw * bw - ax * bx - ay * by - az * bz,
        ]

    return times(times(about(1, y), about(0, x)), about(2, z))


def wave(phase, shift=0.0):
    return math.sin(2 * math.pi * (phase + shift))


def idle(p):
    return {
        "lift": 0.008 * wave(p),
        "Chest": turn(x=1.5 * wave(p)),
        "Head": turn(y=8 * wave(p), x=-1.5 * wave(p)),
        "ArmL": turn(z=6 + 1.5 * wave(p)),
        "ArmR": turn(z=-6 - 1.5 * wave(p)),
        "HandL": turn(x=-10),
        "HandR": turn(x=-10),
    }


def stride(p, leg, arm, bend, lean, bounce):
    left, right = wave(p), wave(p, 0.5)
    knee = lambda shift: bend * (0.12 + max(0.0, wave(p, shift)))
    return {
        "lift": bounce * abs(wave(p, 0.25)) - bounce,
        "Hips": turn(y=5 * left),
        "Chest": turn(x=lean, y=-9 * left),
        "Head": turn(x=-lean * 0.7, y=4 * left),
        "LegL": turn(x=-leg * left),
        "LegR": turn(x=-leg * right),
        "FootL": turn(x=knee(0.25)),
        "FootR": turn(x=knee(0.75)),
        "ArmL": turn(x=arm * left, z=6),
        "ArmR": turn(x=arm * right, z=-6),
        "HandL": turn(x=-20 - lean * 4),
        "HandR": turn(x=-20 - lean * 4),
    }


def wave_hand(p):
    up = min(1.0, 5 * p, 5 * (1 - p))
    up = up * up * (3 - 2 * up)
    return {
        "Chest": turn(z=3 * up),
        "Head": turn(z=6 * up, y=-6 * up),
        "ArmL": turn(z=6),
        "ArmR": turn(z=-6 - 134 * up),
        "HandL": turn(x=-10),
        "HandR": turn(x=-10 * (1 - up), z=-22 * up * wave(p * 4)),
    }


def jump(p):
    crouch = max(0.0, 1 - abs(p - 0.15) / 0.15) + 0.8 * max(0.0, 1 - abs(p - 0.85) / 0.15)
    air = max(0.0, math.sin(math.pi * (p - 0.27) / 0.46)) if 0.27 < p < 0.73 else 0.0
    return {
        "lift": 0.6 * air - 0.16 * crouch,
        "Chest": turn(x=22 * crouch),
        "LegL": turn(x=-48 * crouch - 20 * air),
        "LegR": turn(x=-48 * crouch + 12 * air),
        "FootL": turn(x=88 * crouch + 40 * air),
        "FootR": turn(x=88 * crouch + 30 * air),
        "ArmL": turn(x=40 * crouch - 130 * air, z=8),
        "ArmR": turn(x=40 * crouch - 130 * air, z=-8),
    }


def fall(p):
    sway = 4 * wave(p)
    return {
        "Chest": turn(x=6),
        "Head": turn(x=8),
        "LegL": turn(x=-30 + sway),
        "LegR": turn(x=14 - sway),
        "FootL": turn(x=48),
        "FootR": turn(x=34),
        "ArmL": turn(x=-14 + sway, z=42),
        "ArmR": turn(x=-14 - sway, z=-42),
        "HandL": turn(x=-24),
        "HandR": turn(x=-24),
    }


def tumble(p):
    down = min(1.0, p / 0.16) if p < 0.7 else max(0.0, 1 - (p - 0.7) / 0.3)
    down = down * down * (3 - 2 * down)
    bent = down * (1 - down) * 4
    return {
        "lift": -0.68 * down,
        "Hips": turn(x=-86 * down),
        "Chest": turn(x=26 * bent),
        "Head": turn(x=12 * bent),
        "LegL": turn(x=-60 * bent - 6 * down),
        "LegR": turn(x=-44 * bent),
        "FootL": turn(x=70 * bent + 14 * down),
        "FootR": turn(x=60 * bent),
        "ArmL": turn(x=30 * bent, z=6 + 48 * down),
        "ArmR": turn(x=30 * bent, z=-6 - 40 * down),
        "HandL": turn(x=-10),
        "HandR": turn(x=-10),
    }


CLIPS = [
    ("Idle", 2.4, idle),
    ("Walk", 1.0, lambda p: stride(p, 28, 24, 42, 3, 0.03)),
    ("Run", 0.62, lambda p: stride(p, 46, 46, 85, 13, 0.07)),
    ("Wave", 1.8, wave_hand),
    ("Jump", 1.1, jump),
    ("Fall", 1.2, fall),
    ("Tumble", 1.7, tumble),
]


class File:
    def __init__(self):
        self.data = bytearray()
        self.views = []
        self.accessors = []

    def put(self, rows, kind, code, target=None, ends=False):
        width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[kind]
        rows = [row if isinstance(row, (list, tuple)) else [row] for row in rows]
        while len(self.data) % 4:
            self.data.append(0)
        start = len(self.data)
        for row in rows:
            self.data += struct.pack(f"<{width}{code}", *row)
        view = {"buffer": 0, "byteOffset": start, "byteLength": len(self.data) - start}
        if target:
            view["target"] = target
        self.views.append(view)
        number = {"f": 5126, "H": 5123, "B": 5121}[code]
        found = {"bufferView": len(self.views) - 1, "componentType": number, "count": len(rows), "type": kind}
        if ends:
            found["min"] = [min(column) for column in zip(*rows)]
            found["max"] = [max(column) for column in zip(*rows)]
        self.accessors.append(found)
        return len(self.accessors) - 1


def world(joint):
    at = [0.0, 0.0, 0.0]
    while joint is not None:
        _, parent, offset = JOINTS[joint]
        at = [a + b for a, b in zip(at, offset)]
        joint = parent
    return at


def picture(path):
    side = 16
    row = b"\0" + b"".join(bytes(color) * side for color in COLORS)
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    head = struct.pack(">IIBBBBB", side * len(COLORS), side, 8, 2, 0, 0, 0)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(row * side, 9)) + chunk(b"IEND", b"")
    )


def main(folder):
    folder.mkdir(parents=True, exist_ok=True)
    places, normals, corners, joints, weights, order = [], [], [], [], [], []
    for joint, color, middle, size in BOXES:
        base = world(joint)
        for normal, right, up in FACES:
            first = len(places)
            for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                at = [
                    base[i] + middle[i] + (normal[i] + right[i] * a + up[i] * b) * size[i] / 2 for i in range(3)
                ]
                places.append(at)
                normals.append(normal)
                corners.append(((color + 0.5 + a * 0.2) / len(COLORS), 0.5 - b * 0.2))
                joints.append((joint, 0, 0, 0))
                weights.append((1.0, 0.0, 0.0, 0.0))
            order += [first, first + 1, first + 2, first, first + 2, first + 3]
    file = File()
    primitive = {
        "attributes": {
            "POSITION": file.put(places, "VEC3", "f", 34962, True),
            "NORMAL": file.put(normals, "VEC3", "f", 34962),
            "TEXCOORD_0": file.put(corners, "VEC2", "f", 34962),
            "JOINTS_0": file.put(joints, "VEC4", "B", 34962),
            "WEIGHTS_0": file.put(weights, "VEC4", "f", 34962),
        },
        "indices": file.put(order, "SCALAR", "H", 34963),
        "material": 0,
    }
    binds = []
    for joint in range(len(JOINTS)):
        x, y, z = world(joint)
        binds.append([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -x, -y, -z, 1])
    skin = {"inverseBindMatrices": file.put(binds, "MAT4", "f"), "joints": list(range(len(JOINTS))), "skeleton": 0}
    nodes = []
    for number, (name, _, offset) in enumerate(JOINTS):
        below = [at for at, joint in enumerate(JOINTS) if joint[1] == number]
        nodes.append({"name": name, "translation": list(offset), **({"children": below} if below else {})})
    nodes.append({"name": "Robot", "mesh": 0, "skin": 0})
    animations = []
    for name, length, pose in CLIPS:
        count = max(9, round(length * 20) + 1)
        phases = [step / (count - 1) for step in range(count)]
        poses = [pose(phase) for phase in phases]
        times = file.put([phase * length for phase in phases], "SCALAR", "f", None, True)
        channels, samplers = [], []

        def track(joint, path, rows, kind):
            samplers.append({"input": times, "output": file.put(rows, kind, "f"), "interpolation": "LINEAR"})
            channels.append({"sampler": len(samplers) - 1, "target": {"node": joint, "path": path}})

        x, y, z = JOINTS[0][2]
        track(0, "translation", [[x, y + pose.get("lift", 0.0), z] for pose in poses], "VEC3")
        for joint, (part, _, _) in enumerate(JOINTS):
            track(joint, "rotation", [pose.get(part, [0, 0, 0, 1]) for pose in poses], "VEC4")
        animations.append({"name": name, "channels": channels, "samplers": samplers})
    document = {
        "asset": {"version": "2.0", "generator": "ThrustEditor tools/robot.py"},
        "scene": 0,
        "scenes": [{"nodes": [0, len(JOINTS)]}],
        "nodes": nodes,
        "meshes": [{"name": "Robot", "primitives": [primitive]}],
        "skins": [skin],
        "materials": [
            {
                "name": "Robot",
                "pbrMetallicRoughness": {
                    "baseColorTexture": {"index": 0},
                    "metallicFactor": 0.0,
                    "roughnessFactor": 0.6,
                },
            }
        ],
        "textures": [{"source": 0}],
        "images": [{"uri": "robot.png"}],
        "animations": animations,
        "buffers": [{"uri": "robot.bin", "byteLength": len(file.data)}],
        "bufferViews": file.views,
        "accessors": file.accessors,
    }
    picture(folder / "robot.png")
    (folder / "robot.bin").write_bytes(file.data)
    (folder / "robot.gltf").write_text(json.dumps(document, separators=(",", ":")), newline="\n")


main(Path(sys.argv[1]))
