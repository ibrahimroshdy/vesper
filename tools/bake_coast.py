#!/usr/bin/env python3
"""Bake world coastlines (Natural Earth 110m land, public domain, from the `world-atlas`
npm package) into a compact binary the renderer fills as smooth continents.

    npm pack world-atlas && tar xzf world-atlas-*.tgz
    python3 tools/bake_coast.py package/land-110m.json

crates/vesper-core/assets/coast.bin:
  "VCP1", u32 ring count, then per ring: u16 point count, then points as i16 pairs
  (longitude*100, latitude*100). Rings entirely south of -60 (Antarctica) are dropped.
"""
import json, os, struct, sys

topo = json.load(open(sys.argv[1]))
sx, sy = topo["transform"]["scale"]; tx, ty = topo["transform"]["translate"]
arcs = []
for arc in topo["arcs"]:
    x = y = 0; pts = []
    for dx, dy in arc:
        x += dx; y += dy; pts.append((x * sx + tx, y * sy + ty))
    arcs.append(pts)

def ring(idx):
    out = []
    for i in idx:
        seg = arcs[i] if i >= 0 else arcs[~i][::-1]
        out.extend(seg if not out else seg[1:])
    return out

def polygons(geom):
    if geom["type"] == "Polygon": yield geom["arcs"]
    elif geom["type"] == "MultiPolygon":
        for p in geom["arcs"]: yield p
    elif geom["type"] == "GeometryCollection":
        for g in geom["geometries"]: yield from polygons(g)

def unwrap(pts):
    """Remove the +/-360 jumps where a ring crosses the date line (continuous longitudes)."""
    out = [pts[0]]
    for lon, lat in pts[1:]:
        prev = out[-1][0]
        while lon - prev > 180: lon -= 360
        while lon - prev < -180: lon += 360
        out.append((lon, lat))
    return out

def clip_x(pts, x, keep_greater):
    """Sutherland-Hodgman against one vertical edge."""
    inside = (lambda p: p[0] >= x) if keep_greater else (lambda p: p[0] <= x)
    out = []
    for i, cur in enumerate(pts):
        prev = pts[i - 1]
        if inside(cur) != inside(prev):
            t = (x - prev[0]) / (cur[0] - prev[0])
            out.append((x, prev[1] + t * (cur[1] - prev[1])))
        if inside(cur): out.append(cur)
    return out

def to_map(pts):
    """A ring on the unwrapped line, as pieces inside [-180, 180] (it may spill over either edge)."""
    pieces = []
    for shift in (-360, 0, 360):
        shifted = [(lon + shift, lat) for lon, lat in pts]
        q = clip_x(clip_x(shifted, -180, True), 180, False)
        if len(q) >= 3: pieces.append(q)
    return pieces

rings = []
for obj in topo["objects"].values():
    for poly in polygons(obj):
        for r in poly:
            pts = ring(r)
            if max(p[1] for p in pts) < -60: continue
            rings.extend(to_map(unwrap(pts)))

out = bytearray(b"VCP1" + struct.pack("<I", len(rings)))
total = 0
for pts in rings:
    out += struct.pack("<H", len(pts))
    for lon, lat in pts:
        out += struct.pack("<hh", round(lon * 100), round(lat * 100))
    total += len(pts)
dst = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "crates/vesper-core/assets/coast.bin")
open(dst, "wb").write(out)
print(f"{len(rings)} rings, {total} points, {len(out)} bytes")
