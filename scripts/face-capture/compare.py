"""Sets two face tracking results side by side (Google's from reference.py,
ours from `cargo run --release -p axcenity-facecap --example facecap-track`).

    python scripts/face-capture/compare.py <google.json> <ours.json>

Distances are in shares of the eye span (outer eye corners, points 33 and
263), so they read the same for any picture size.
"""
import json
import math
import sys

google = json.load(open(sys.argv[1]))
ours = json.load(open(sys.argv[2]))
both = [k for k in sorted(google) if google[k] and ours.get(k)]
print(
    f"faces: google {sum(1 for v in google.values() if v)}, "
    f"ours {sum(1 for v in ours.values() if v)}, both {len(both)}"
)
points, depth, weights = [], [], []
for k in both:
    g, o = google[k], ours[k]
    w, h = g["w"], g["h"]
    G, O = g["landmarks"], o["landmarks"]
    span = math.dist((G[33][0] * w, G[33][1] * h), (G[263][0] * w, G[263][1] * h))
    points.append(
        sum(math.dist((G[i][0] * w, G[i][1] * h), (O[i][0] * w, O[i][1] * h)) for i in range(478))
        / 478
        / span
    )
    depth.append(sum(abs(G[i][2] - O[i][2]) * w for i in range(478)) / 478 / span)
    weights.append(max(abs(g["blendshapes"][n] - o["blendshapes"][n]) for n in g["blendshapes"]))
if both:
    points.sort()
    weights.sort()
    mean = lambda v: 100 * sum(v) / len(v)
    print(f"points: mean {mean(points):.2f}% of eye span, worst picture {100 * points[-1]:.2f}%")
    print(f"depth: mean {mean(depth):.2f}% of eye span")
    print(f"weights: median largest difference {weights[len(weights) // 2]:.3f}, worst {weights[-1]:.3f}")
