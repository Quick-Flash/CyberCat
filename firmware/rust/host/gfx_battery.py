#!/usr/bin/env python3
"""Writes a random primitive script for comparing src/gfx.rs with LovyanGFX.
Usage: host/gfx_battery.py <seed> <count> > script"""
import random, sys

rng = random.Random(int(sys.argv[1]))
words = ["Feed", "Play", "CyberCat", "Shop 48", "Name cat", "Bug Hunt!", "z", "Mg~|", "Wi-Fi", "12:05 PM", "Treat Team", "(a)[b]{c}", "@#$%^&*"]

def c(): return rng.randrange(65536)
def x(): return rng.randrange(-40, 280)
def y(): return rng.randrange(-40, 360)
def s(): return rng.randrange(-30, 120)
def r(): return rng.randrange(0, 60)

print(f"screen {c()}")
for _ in range(int(sys.argv[2])):
    k = rng.randrange(20)
    if k == 0: print(f"clip {x()} {y()} {rng.randrange(0, 260)} {rng.randrange(0, 340)}")
    elif k == 1: print("noclip")
    elif k == 2: print(f"rect {x()} {y()} {s()} {s()} {c()}")
    elif k == 3: print(f"frame {x()} {y()} {s()} {s()} {c()}")
    elif k == 4: print(f"hline {x()} {y()} {s()} {c()}")
    elif k == 5: print(f"vline {x()} {y()} {s()} {c()}")
    elif k == 6: print(f"pixel {x()} {y()} {c()}")
    elif k == 7: print(f"circle {x()} {y()} {r()} {c()}")
    elif k == 8: print(f"ellipse {x()} {y()} {r()} {r()} {c()}")
    elif k == 9: print(f"oval {x()} {y()} {r()} {r()} {c()}")
    elif k == 10: print(f"round {x()} {y()} {s()} {s()} {rng.randrange(0, 14)} {c()}")
    elif k == 11: print(f"roundframe {x()} {y()} {rng.randrange(1, 120)} {rng.randrange(1, 120)} {rng.randrange(0, 14)} {c()}")
    elif k == 12: print(f"line {x()} {y()} {x()} {y()} {c()}")
    elif k == 13:
        cx, cy = x(), y()
        print(f"tri {cx + s() // 2} {cy + s() // 2} {cx + s() // 2} {cy + s() // 2} {cx + s() // 2} {cy + s() // 2} {c()}")
    elif k == 14: print(f"alpha {x()} {y()} {s()} {s()} {rng.randrange(256)} {c()}")
    elif k == 15:
        r0 = r()
        print(f"arc {x()} {y()} {r0} {max(0, r0 - rng.randrange(1, 9))} {rng.uniform(-400, 400):.2f} {rng.uniform(-400, 400):.2f} {c()}")
    elif k == 16: print(f"wide {x()} {y()} {x() // 3 + 60} {y() // 3 + 80} {rng.uniform(0.5, 6):.2f} {c()}")
    else:
        font = rng.choice(["0", "2", "9", "12", "18"])
        datum = rng.choice([0, 1, 2, 4, 5, 6, 8, 9, 10, 16, 17, 18])
        print(f"text {font} {datum} {c()} {x()} {y()} {rng.choice(words)}")
for font in ["0", "2", "9", "12", "18"]:
    for w in words:
        print(f"width {font} {w}")

# Art, appended after the primitives so a cat can land on any background.
for _ in range(int(sys.argv[2]) // 6):
    k = rng.randrange(10)
    if k == 0:
        f = lambda a, b: f"{rng.uniform(a, b):.3f}"
        walk = rng.choice(["0", "1", f(0, 1)])
        settle = rng.choice(["0", f(0, 1)])
        print("cat", rng.randrange(-20, 260), rng.randrange(40, 330), settle, f(-1, 1), walk, rng.choice([-1, 1]),
              f(0, 7), rng.choice(["0", f(-1, 1)]), rng.randrange(2), rng.choice(["1", "0.62", f(0.4, 1.3)]),
              c(), c(), c(), c(), rng.randrange(5), rng.randrange(4), rng.randrange(5),
              rng.choice([33, 28, 36]), rng.choice([28, 23, 34, 37]), rng.choice([24, 25, 28]), 7, 9,
              rng.randrange(2), rng.randrange(4), rng.choice(["0", f(-1, 1)]), rng.randrange(4), rng.randrange(-3, 4),
              f(-1, 1), rng.randrange(3), rng.randrange(2), rng.randrange(7),
              rng.choice(["0", f(0, 1)]), f(0, 7), f(-40, 40), rng.choice(["0", f(0, 1)]))
    elif k == 1: print(f"bug {x()} {y()} {rng.choice([-1, 1])} {rng.randrange(2)} {rng.uniform(0.6, 1.3):.2f} {rng.randrange(100000)}")
    elif k == 2: print(f"mouse {x()} {y()} {rng.randrange(-1, 2)} {rng.randrange(-1, 2)} {rng.uniform(0.2, 1):.2f} {rng.randrange(-1, 2)}")
    elif k == 3: print(f"heart {x()} {y()} {rng.randrange(2, 12)} {c()}")
    elif k == 4: print(f"fish {x()} {y()} {rng.randrange(4, 30)} {c()}")
    elif k == 5: print(f"ball {x()} {y()} {rng.randrange(2, 14)} {c()}")
    elif k == 6: print(f"bolt {x()} {y()} {rng.randrange(2, 20)} {c()}")
    elif k == 7: print(f"moon {x()} {y()} {rng.randrange(2, 20)} {c()} {c()}")
    elif k == 8: print(f"bowl {x()} {y()} {rng.randrange(4)}")
    else:
        if rng.randrange(2): print(f"clip {x()} {y()} {rng.randrange(0, 260)} {rng.randrange(0, 340)}")
        print(f"aaline {x()} {y()} {x()} {y()} {rng.uniform(0.5, 5):.2f} {c()}")
        print("noclip")
