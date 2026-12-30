# pages.py <releases> <site>: releases/<version>/ has the zip for Windows and the package for phones. The program fetches both packed with zlib.
import pathlib, sys, zipfile, zlib

releases, site = map(pathlib.Path, sys.argv[1:])
for of in releases.iterdir():
    all = {f"buoy/{of.name}/buoy.exe.z": zipfile.ZipFile(z).read("Buoy/buoy.exe") for z in of.glob("*.zip")}
    all |= {f"phone/{of.name}/buoy.apk.z": a.read_bytes() for a in of.glob("*.apk")}
    if not all: sys.exit(f"{of.name} has nothing")
    for name, b in all.items():
        to = site / name
        to.parent.mkdir(parents=True, exist_ok=True)
        to.write_bytes(zlib.compress(b, 9))
        print(name, to.stat().st_size)
(site / "index.html").write_text('<!doctype html><meta charset="utf-8"><title>Buoy</title><meta http-equiv="refresh" content="0; url=https://buoy-shop.pages.dev/">', encoding="utf-8")
