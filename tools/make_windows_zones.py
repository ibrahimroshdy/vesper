#!/usr/bin/env python3
"""Bake Unicode CLDR's Windows time zone table into the file the hub's calendar reader uses to
read an Outlook or Exchange feed's TZID ("Eastern Standard Time") as an IANA zone.

    python3 tools/make_windows_zones.py path/to/windowsZones.xml RELEASE

windowsZones.xml is CLDR's common/supplemental/windowsZones.xml at the release named (for
example release-49, https://github.com/unicode-org/cldr/blob/release-49/common/supplemental/windowsZones.xml).
Only the territory "001" rows are kept: CLDR's one IANA zone for each Windows name. Written to
crates/vesper-server/assets/windows-zones.tsv as "Windows name<TAB>IANA zone", sorted by name;
the first line names the release and the file it came from. The data is under the Unicode
License v3 (crates/vesper-server/assets/cldr-LICENSE, CLDR's own LICENSE at the same release).
"""
import os
import sys
import xml.etree.ElementTree as ET

if len(sys.argv) != 3:
    sys.exit(__doc__)
src, release = sys.argv[1], sys.argv[2]
out = os.path.join(os.path.dirname(__file__), "..", "crates", "vesper-server", "assets", "windows-zones.tsv")

rows = {}
for z in ET.parse(src).getroot().iter("mapZone"):
    if z.get("territory") != "001":
        continue
    name, iana = z.get("other"), z.get("type")
    if " " in iana:
        sys.exit(f"{name}: territory 001 names more than one zone: {iana}")
    if name in rows and rows[name] != iana:
        sys.exit(f"{name}: two zones for territory 001")
    rows[name] = iana

with open(out, "w", encoding="utf-8") as f:
    f.write(
        f"# CLDR {release} common/supplemental/windowsZones.xml, territory 001 "
        f"(https://github.com/unicode-org/cldr/blob/{release}/common/supplemental/windowsZones.xml)\n"
    )
    for name in sorted(rows):
        f.write(f"{name}\t{rows[name]}\n")
print(f"{len(rows)} Windows zones from CLDR {release}")
