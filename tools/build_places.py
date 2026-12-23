#!/usr/bin/env python3
"""Build data/places.tsv.gz and data/countries.tsv from a GeoNames dump.

Usage:
    curl -O https://download.geonames.org/export/dump/cities1000.zip   # then unzip
    curl -O https://download.geonames.org/export/dump/countryInfo.txt
    curl -O https://download.geonames.org/export/dump/admin1CodesASCII.txt
    python3 tools/build_places.py <dir with those files> data/

GeoNames data is licensed under CC BY 4.0 (https://www.geonames.org).
Output columns: name, ascii name, country code, admin1 (state) name,
latitude, longitude, population, IANA time zone. Sorted by population.
"""
import gzip
import os
import sys


def main(src, out):
    countries = {}
    with open(os.path.join(src, "countryInfo.txt"), encoding="utf-8") as f:
        for line in f:
            if line.startswith("#"):
                continue
            cols = line.rstrip("\n").split("\t")
            countries[cols[0]] = cols[4]

    admin1 = {}
    with open(os.path.join(src, "admin1CodesASCII.txt"), encoding="utf-8") as f:
        for line in f:
            code, name, _ascii, _id = line.rstrip("\n").split("\t")
            admin1[code] = name

    rows = []
    with open(os.path.join(src, "cities1000.txt"), encoding="utf-8") as f:
        for line in f:
            c = line.rstrip("\n").split("\t")
            name, ascii_name, lat, lon, cc, a1, pop, tz = c[1], c[2], c[4], c[5], c[8], c[10], c[14], c[17]
            if not tz or cc not in countries:
                continue
            rows.append((int(pop or 0), name, ascii_name, cc, admin1.get(f"{cc}.{a1}", ""),
                         f"{float(lat):.4f}", f"{float(lon):.4f}", tz))
    rows.sort(key=lambda r: -r[0])

    with gzip.open(os.path.join(out, "places.tsv.gz"), "wt", encoding="utf-8", compresslevel=9) as f:
        for pop, name, ascii_name, cc, a1, lat, lon, tz in rows:
            f.write("\t".join([name, ascii_name, cc, a1, lat, lon, str(pop), tz]) + "\n")
    with open(os.path.join(out, "countries.tsv"), "w", encoding="utf-8") as f:
        for cc, name in sorted(countries.items()):
            f.write(f"{cc}\t{name}\n")
    print(f"{len(rows)} places, {len(countries)} countries")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
