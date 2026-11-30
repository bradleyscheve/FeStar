#!/usr/bin/env python3
"""Write synthetic RR Lyr observations for the manual's screenshots.

The sandbox that builds the manual cannot reach the AAVSO, so the pictures use
a demo file with RR Lyr's published elements: period 0.56686776 d, V range
about 7.06 to 8.12, and a Blazhko modulation of about 39 d. Replace the file
with a real AAVSO download to redo the screenshots with real data.
"""
import math
import random
import sys

P = 0.56686776      # pulsation period, days
BLAZHKO = 39.1      # modulation period, days
JD0 = 2460310.0     # first night
NIGHTS = 360
OBSERVERS = ["SDB", "HMB", "DKS", "LCOG", "MLF", "BDG"]

random.seed(7)


def shape(phase):
    """Rapid rise to maximum at phase 0, slow decline: an RRab curve."""
    c = 0.337
    total = 0.0
    for k in range(1, 9):
        total += math.exp(-k / 6.0) * math.sin(2 * math.pi * k * phase) / k
    return -c * total * 1.35


def mag(jd, band):
    phase = ((jd - 2460000.123) / P) % 1.0
    mod = 1.0 + 0.18 * math.cos(2 * math.pi * (jd - JD0) / BLAZHKO)
    v = 7.58 + mod * shape(phase)
    return v if band == "V" else v + 0.38 + 0.25 * (v - 7.58)


out = sys.argv[1] if len(sys.argv) > 1 else "RR Lyr.csv"
rows = []
for night in range(NIGHTS):
    if random.random() < 0.35:
        continue  # clouds
    for obs in random.sample(OBSERVERS, random.randint(1, 3)):
        start = JD0 + night + 0.15 + random.random() * 0.15
        for i in range(random.randint(4, 14)):
            jd = start + i * (0.012 + random.random() * 0.01)
            for band, sigma in (("V", 0.025), ("B", 0.04)):
                if band == "B" and random.random() < 0.6:
                    continue
                rows.append((jd, mag(jd, band) + random.gauss(0, sigma), band, obs, sigma))

rows.sort()
with open(out, "w") as f:
    f.write("JD,mag,uncert,band,by\n")
    for jd, m, band, obs, sigma in rows:
        f.write(f"{jd:.5f},{m:.3f},{sigma:.3f},{band},{obs}\n")
print(len(rows), "observations written to", out)
