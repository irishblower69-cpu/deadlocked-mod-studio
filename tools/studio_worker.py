#!/usr/bin/env python3
"""Runs the game's own pack tools (extractor/assets.py and overrides.py) for Deadlocked Mod Studio, faster.

  studio_worker.py --engine ENGINE --cache FILE assets|overrides ARGUMENTS...
  studio_worker.py --engine ENGINE --cache FILE picture LEVELS PACKS LEVEL NAME FILE.png
  studio_worker.py --engine ENGINE --cache FILE sound LEVELS PACKS KEY FILE.wav

picture and sound add one replacement to the pack "My pictures" or "My sounds".

The tools read every picture of every level again each time, to find the same picture elsewhere. This
keeps what they found in FILE, by each picture's size and time, and reads only what changed. The tools
themselves are not changed, and a pack is the same as one they make alone."""
import functools
import json
import math
import os
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path


def nearest(points, cell=0.05):
    """assets.nearest with the same answers: past two empty layers it looks at the cells that hold
    something, not at every cell of an ever larger cube (minutes for a model much bigger than its original)."""
    grid = {}
    for i, p in enumerate(points):
        grid.setdefault(tuple(math.floor(c / cell) for c in p), []).append(i)
    cells = sorted(grid)

    def closest(p, found):
        best, distance = None, None
        x, y, z = p
        for i in found:
            a, b, c = points[i]
            d = (a - x) ** 2 + (b - y) ** 2 + (c - z) ** 2
            if distance is None or d < distance:
                best, distance = i, d
        return best

    def find(p):
        cx, cy, cz = (math.floor(c / cell) for c in p)
        for radius in range(3):
            around = range(-radius, radius + 1)
            found = [i for dx in around for dy in around for dz in around
                     if max(abs(dx), abs(dy), abs(dz)) == radius
                     for i in grid.get((cx + dx, cy + dy, cz + dz), ())]
            if found:
                return closest(p, found)
        layers = [max(abs(x - cx), abs(y - cy), abs(z - cz)) for x, y, z in cells]
        layer = min(layers)
        if layer >= 64:
            return closest(p, range(len(points)))
        return closest(p, [i for c, l in zip(cells, layers) if l == layer for i in grid[c]])
    return find


def keep(assets, overrides, levels: Path, packs: Path, name: str, files: dict) -> None:
    """Adds FILES to the studio's own pack NAME, which keeps its place in the list."""
    import tempfile
    identity = "studio:" + name
    old = overrides.export_pack(overrides.ensure(packs), identity)
    pack = assets.Pack(version="ntsc", game="rac4")
    if old:
        root = packs / "packs" / old
        pack.files = {p.relative_to(root).as_posix(): p.read_bytes() for p in root.rglob("*")
                      if p.is_file() and p.name != overrides.MANIFEST}
    pack.files.update(files)
    with tempfile.TemporaryDirectory(prefix=".studio-", dir=packs) as scratch:
        staged = Path(scratch) / "pack"
        assets.write_pack(pack, staged, name, "", "Made with Deadlocked Mod Studio", identity, levels)
        made = overrides.install(staged, packs, replace_export=identity)
    print(f"{name} now holds {len(pack.files)} file(s) ({made}).")


def picture(assets, overrides, rest) -> int:
    levels, packs, level, name, new = Path(rest[0]), Path(rest[1]), int(rest[2]), rest[3], Path(rest[4])
    import pngio
    original = (levels / f"level_{level:02}" / "textures" / f"{name}.png").read_bytes()
    data, report = new.read_bytes(), assets.Report()
    if not assets.check_texture(name, data, list(pngio.size(original)), report, new.name):
        return 1
    places = assets.LevelsIndex(levels).by_hash().get(assets.sha256(original)) or [(level, name)]
    print(f"{name} is in {len(places)} place(s) of the game.")
    keep(assets, overrides, levels, packs, "My pictures",
         {f"level_{lv:02}/textures/{n}.png": data for lv, n in places})
    return 0


def sound(assets, overrides, rest) -> int:
    levels, packs, key, new = Path(rest[0]), Path(rest[1]), rest[2], Path(rest[3])
    import struct
    import audio
    raw = new.read_bytes()
    kind, channels, rate, bits, samples = audio.wav_format(raw)
    body = audio.to_16_bit(samples, kind, bits)
    data = (b"RIFF" + struct.pack("<I", 36 + len(body)) + b"WAVEfmt " + struct.pack(
        "<IHHIIHH", 16, 1, channels, rate, rate * channels * 2, channels * 2, 16) + b"data"
        + struct.pack("<I", len(body)) + body)
    audio.check_wav(data)
    keep(assets, overrides, levels, packs, "My sounds", {f"audio/{key}.wav": data})
    return 0


def main() -> int:
    args = sys.argv[1:]
    if len(args) < 5 or args[0] != "--engine" or args[2] != "--cache":
        print(__doc__)
        return 2
    engine, cache, tool, rest = Path(args[1]), Path(args[3]), args[4], args[5:]
    sys.path[:0] = [str(engine / "extractor"), str(engine / "tools")]
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", errors="replace", line_buffering=True)
    import assets
    import gltf_read
    import overrides
    try:
        from deadrac_common import digest  # the name in the newer builds
    except ImportError:
        from openrac_common import digest

    def by_hash(self):
        if self._by_hash is None:
            try:
                known = json.loads(cache.read_text(encoding="utf-8"))
            except (OSError, ValueError):
                known = {}
            found, new = {}, []
            for level in self.manifests:
                folder = self.levels / f"level_{level:02}" / "textures"
                if not folder.is_dir():
                    continue
                with os.scandir(folder) as entries:
                    for entry in sorted(entries, key=lambda e: e.name):
                        if not entry.name.endswith(".png"):
                            continue
                        stat = entry.stat()
                        key = f"{self.levels.resolve().as_posix()}|{level}|{entry.name}"
                        old = known.get(key)
                        fresh = old is not None and old[0] == stat.st_size and old[1] == stat.st_mtime_ns
                        found[key] = (level, entry.name[:-4], old[2] if fresh else None)
                        if not fresh:
                            new.append((key, entry.path, stat))
            if new:
                print(f"Reading {len(new)} pictures of the game once (kept for the next time)...")
                with ThreadPoolExecutor(8) as pool:
                    hashes = list(pool.map(lambda n: digest.sha256(Path(n[1])), new))
                for (key, _, stat), value in zip(new, hashes):
                    known[key] = [stat.st_size, stat.st_mtime_ns, value]
                    found[key] = (*found[key][:2], value)
                cache.parent.mkdir(parents=True, exist_ok=True)
                part = cache.with_suffix(".part")
                part.write_text(json.dumps(known), encoding="utf-8")
                part.replace(cache)
            self._by_hash = {}
            for level, name, value in found.values():
                self._by_hash.setdefault(value, []).append((level, name))
        return self._by_hash

    assets.LevelsIndex.by_hash = by_hash
    assets.nearest = nearest
    # One model is read several times in a run; the game's own files do not change meanwhile.
    overrides.class_textures = functools.lru_cache(maxsize=None)(overrides.class_textures)
    if tool in ("picture", "sound"):
        try:
            return {"picture": picture, "sound": sound}[tool](assets, overrides, rest)
        except (OSError, ValueError) as exc:
            print(f"{tool}: {exc}", file=sys.stderr)
            return 1
    return {"assets": assets.main, "overrides": overrides.main}[tool](rest) or 0


if __name__ == "__main__":
    sys.exit(main())
