import json
import random
import sys

seed, template, root, count = int(sys.argv[1]), sys.argv[2], sys.argv[3], int(sys.argv[4])
wide, high = (int(side) for side in sys.argv[5].split("x"))
dice = random.Random(seed)
ZONES = [
    (0.25, (0.0, 0.18), (0.05, 0.71)),
    (0.25, (0.8, 1.0), (0.05, 0.71)),
    (0.2, (0.0, 1.0), (0.71, 0.97)),
    (0.1, (0.0, 1.0), (0.0, 0.05)),
    (0.2, (0.18, 0.8), (0.05, 0.71)),
]
ACTS = """play stop step undo redo delete duplicate focus game camera log prefab files library scenes
materials scripts project editor exporting speed history versions here drop rows join wire controls key
unkey motion push pull usual code keep save copy paste headset rendering search""".split()
KEYS = "enter escape down up delete backspace tab home end left right".split()
WORDS = ["7", "-1e9", "abc", "Мост é 🙂", "", "0", "box", "light", "(", '"', ".5", "1/0", " ", "cube 2", "9" * 21]


def spot():
    _, across, down = dice.choices(ZONES, [zone[0] for zone in ZONES])[0]
    return [int(dice.uniform(*across) * wide), int(dice.uniform(*down) * high)]


def step():
    kinds = {
        "click": lambda: {"click": spot()},
        "menu": lambda: {"click": spot(), "right": True},
        "drag": lambda: {"drag": [spot(), spot()]},
        "type": lambda: {"type": dice.choice(WORDS)},
        "key": lambda: {"key": dice.choice(KEYS)},
        "shortcut": lambda: {"shortcut": dice.choice("zyacvxdkgfsb,")},
        "scroll": lambda: {"scroll": dice.choice([-5, 5, -50, 50])},
        "act": lambda: {"act": dice.choice(ACTS)},
    }
    return kinds[dice.choices(list(kinds), [42, 10, 12, 8, 10, 6, 5, 7])[0]]()


steps = [{"new": {"folder": root, "name": "Wild", "template": template}}, {"frames": 30}]
for _ in range(count):
    steps.append(step())
    if dice.random() < 0.3:
        steps.append({"frames": dice.choice([1, 2, 5])})
steps.append({"shot": root + "/end.png"})
json.dump(steps, sys.stdout)
