#!/usr/bin/env python3
"""Bake the tz database's country tables (public domain) into the two small files vesper-core
reads: which country a zone is in and where its city is, and each country's English name.

    python3 tools/make_countries.py /usr/share/zoneinfo

crates/vesper-core/assets/countries.tsv: "CC<TAB>name", sorted by code (iso3166.tab; a dozen
of its parenthesised names, "Britain (UK)", replaced by the usual one, "United Kingdom").
crates/vesper-core/assets/zone-countries.tsv: "zone<TAB>CC<TAB>lat<TAB>lon", sorted by zone
(zone.tab, which names one country per zone and the coordinates of the city it is named for;
zone1970.tab, where a zone can serve several, is not used).
The tz release they came from is the first line of each file.
"""
import os, re, sys

src = sys.argv[1] if len(sys.argv) > 1 else "/usr/share/zoneinfo"
here = os.path.join(os.path.dirname(__file__), "..", "crates", "vesper-core", "assets")
version = "unknown"
vf = os.path.join(src, "+VERSION")
if os.path.exists(vf):
    version = open(vf).read().strip()

def rows(name):
    for line in open(os.path.join(src, name), encoding="utf-8"):
        if line.startswith("#") or not line.strip():
            continue
        yield line.rstrip("\n").split("\t")

def degrees(iso6709):
    """zone.tab's "+4024-00341" (degrees, minutes, sometimes seconds) as ("40.4", "-3.6833")."""
    def one(sign, s, whole):
        d, m, sec = int(s[:whole]), int(s[whole:whole + 2]), int(s[whole + 2:] or 0)
        v = f"{d + m / 60 + sec / 3600:.4f}".rstrip("0").rstrip(".")
        return "-" + v if sign == "-" and v != "0" else v
    a, lat, b, lon = re.fullmatch(r"([+-])(\d{4}|\d{6})([+-])(\d{5}|\d{7})", iso6709).groups()
    return one(a, lat, 2), one(b, lon, 3)

# The tz names sort well but read oddly on a screen ("Britain (UK)"): the usual English name instead.
USUAL = {
    "AS": "American Samoa", "CD": "DR Congo", "CG": "Congo", "GB": "United Kingdom",
    "KP": "North Korea", "KR": "South Korea", "MF": "Saint Martin", "MM": "Myanmar",
    "SX": "Sint Maarten", "SZ": "Eswatini", "VG": "British Virgin Islands",
    "VI": "US Virgin Islands", "WS": "Samoa",
}
names = sorted((r[0], USUAL.get(r[0], r[1])) for r in rows("iso3166.tab"))
zones = sorted((r[2], r[0], *degrees(r[1])) for r in rows("zone.tab"))
with open(os.path.join(here, "countries.tsv"), "w", encoding="utf-8") as f:
    f.write(f"# tz {version} iso3166.tab\n")
    for cc, n in names:
        f.write(f"{cc}\t{n}\n")
with open(os.path.join(here, "zone-countries.tsv"), "w", encoding="utf-8") as f:
    f.write(f"# tz {version} zone.tab\n")
    for z, cc, lat, lon in zones:
        f.write(f"{z}\t{cc}\t{lat}\t{lon}\n")
print(len(names), "countries,", len(zones), "zones, tz", version)
