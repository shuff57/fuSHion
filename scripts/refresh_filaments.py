#!/usr/bin/env python3
"""Refresh fuSHion's bundled filament colour snapshot from FilamentColors.xyz.

FilamentColors.xyz (https://filamentcolors.xyz) photographs printed swatches of thousands of
filaments and measures their colour. Its data is licensed CC BY 4.0; the snapshot keeps the
credit in crates/sf-core/data/filaments.csv's header comment and in NOTICE.

Usage: python3 scripts/refresh_filaments.py   (writes crates/sf-core/data/filaments.csv)
"""
import csv
import io
import json
import time
import urllib.parse
import urllib.request
from pathlib import Path

API = "https://filamentcolors.xyz/api/swatch/?format=json&page_size=100&page={}"
OUT = Path(__file__).resolve().parent.parent / "crates/sf-core/data/filaments.csv"
HEADERS = {"User-Agent": "fushion-filament-snapshot/1.0"}


def clean(url):
    """Drops affiliate and tracking parameters from a link."""
    parts = urllib.parse.urlsplit(url)
    keep = [(k, v) for k, v in urllib.parse.parse_qsl(parts.query, keep_blank_values=True)
            if k.lower() not in {"aff", "tag", "ref", "linkid", "camp", "creative", "linkcode", "creativeasin"}
            and not k.lower().startswith("utm_")]
    return urllib.parse.urlunsplit(parts._replace(query=urllib.parse.urlencode(keep)))


def fetch(page):
    req = urllib.request.Request(API.format(page), headers=HEADERS)
    with urllib.request.urlopen(req, timeout=60) as r:
        return json.load(r)


def main():
    rows, page = [], 1
    while True:
        d = fetch(page)
        for s in d["results"]:
            if not s.get("published", True) or not s.get("hex_color"):
                continue
            ft = s.get("filament_type") or {}
            rows.append({
                "id": s["id"],
                "brand": (s.get("manufacturer") or {}).get("name", "").strip(),
                "name": s.get("color_name", "").strip(),
                "material": (ft.get("name") or "").strip(),
                "family": ((ft.get("parent_type") or {}).get("name") or "").strip(),
                "hex": s["hex_color"].strip().lstrip("#").upper(),
                # Measured CIELAB (empty when the site has none: fuSHion then uses the hex).
                **{k: ("" if s.get(k) is None else round(float(s[k]), 3)) for k in ("lab_l", "lab_a", "lab_b")},
                "td": s.get("td") if s.get("td") is not None else "",
                "available": 1 if s.get("is_available", True) else 0,
                # The maker's page, else the swatch's own page (not the site's affiliate links).
                "url": clean(s.get("mfr_purchase_link") or f"https://filamentcolors.xyz/swatch/{s['slug']}/"),
            })
        if not d.get("next"):
            break
        page += 1
        time.sleep(0.5)  # be gentle with a volunteer-run site
    rows.sort(key=lambda r: (r["brand"].lower(), r["material"].lower(), r["name"].lower(), r["id"]))
    buf = io.StringIO()
    buf.write("# Filament colours measured by FilamentColors.xyz (https://filamentcolors.xyz), "
              f"CC BY 4.0. Snapshot of {time.strftime('%Y-%m-%d')}, {len(rows)} swatches.\n")
    w = csv.DictWriter(buf, fieldnames=list(rows[0]), lineterminator="\n")
    w.writeheader()
    w.writerows(rows)
    OUT.write_text(buf.getvalue())
    brands = len({r["brand"] for r in rows})
    print(f"wrote {OUT} with {len(rows)} swatches from {brands} brands")


if __name__ == "__main__":
    main()
