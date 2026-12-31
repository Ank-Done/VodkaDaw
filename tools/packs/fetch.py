"""Fetches the source recordings the packs are made of into `out/packs-src`, and the licence text of each source.

    python tools/packs/fetch.py            every source in plan.py
    python tools/packs/fetch.py violin     only what the packs with these ids need

A file that is already there with the right size is not fetched again. Nothing is sent anywhere: the script only
reads public files (GitHub and freepats.zenvoid.org).
"""
import json
import os
import re
import sys
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import plan  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "out" / "packs-src"
AGENT = {"User-Agent": "pack-converter"}


def get(url, to=None, tries=4):
    for n in range(tries):
        try:
            req = urllib.request.Request(url, headers=AGENT)
            with urllib.request.urlopen(req, timeout=120) as r:
                data = r.read()
            if to is None:
                return data
            to.parent.mkdir(parents=True, exist_ok=True)
            part = to.with_name(to.name + ".part")
            part.write_bytes(data)
            os.replace(part, to)
            return None
        except Exception as e:  # the net drops now and then; say which file when it does for good
            if n == tries - 1:
                raise RuntimeError(f"{url}: {e}") from e


def tree(key):
    """Every file of a source with its size: [(path, bytes)]. Asked once from GitHub, then kept."""
    s = plan.SOURCES[key]
    keep = SRC / "_trees" / f"{key}.json"
    if keep.exists():
        return json.loads(keep.read_text("utf-8"))
    url = f"https://api.github.com/repos/{s['repo']}/git/trees/{s['branch']}?recursive=1"
    req = urllib.request.Request(url, headers=dict(AGENT, **({"Authorization": "Bearer " + os.environ["GH_TOKEN"]} if os.environ.get("GH_TOKEN") else {})))
    with urllib.request.urlopen(req, timeout=120) as r:
        got = json.loads(r.read())
    files = [(t["path"], t["size"]) for t in got["tree"] if t["type"] == "blob"]
    keep.parent.mkdir(parents=True, exist_ok=True)
    keep.write_text(json.dumps(files), "utf-8")
    return files


def wanted(pack):
    """[(source key, path in the source)] for one pack."""
    out = []
    for key, folder, pattern in pack["src"]:
        if "archive" in plan.SOURCES[key]:
            continue
        rx = re.compile(pattern)
        for path, _ in tree(key):
            head, _, name = path.rpartition("/")
            if head == folder and name.lower().endswith((".wav", ".flac", ".aif", ".aiff")) and rx.search(name):
                out.append((key, path))
    return out


def local(key, path):
    return SRC / key / path


def fetch_archive(key):
    s = plan.SOURCES[key]
    folder = SRC / key
    if folder.exists() and any(folder.rglob("*.flac")):
        return
    import py7zr
    folder.mkdir(parents=True, exist_ok=True)
    packed = folder / "archive.7z"
    print(f"{key}: fetching the archive", flush=True)
    get(s["archive"], packed)
    with py7zr.SevenZipFile(packed) as z:
        z.extractall(folder)
    packed.unlink()  # the unpacked files are what is used


def main(ids):
    packs = [p for p in plan.PACKS if not ids or p["id"] in ids]
    keys = sorted({k for p in packs for k, _, _ in p["src"]})
    jobs = []
    for key in keys:
        s = plan.SOURCES[key]
        if "archive" in s:
            fetch_archive(key)
            continue
        sizes = dict(tree(key))
        for name in plan.LICENCE_FILES.get(key, []):
            to = SRC / "_licences" / f"{key}.{name}.txt"
            if not to.exists():
                get(f"{plan.RAW}/{s['repo']}/{s['branch']}/{name}", to)
        for p in packs:
            for k, path in wanted(p):
                to = local(k, path)
                if k == key and not (to.exists() and to.stat().st_size == sizes[path]):
                    jobs.append((f"{plan.RAW}/{s['repo']}/{s['branch']}/{urllib.parse.quote(path)}", to))
    jobs = sorted(set(jobs), key=lambda j: str(j[1]))
    print(f"{len(jobs)} files to fetch", flush=True)
    done = 0
    with ThreadPoolExecutor(8) as pool:
        for _ in pool.map(lambda j: get(*j), jobs):
            done += 1
            if done % 100 == 0:
                print(f"  {done}/{len(jobs)}", flush=True)
    total = sum(f.stat().st_size for f in SRC.rglob("*") if f.is_file())
    print(f"out/packs-src holds {total / 1e9:.2f} GB")


if __name__ == "__main__":
    main(set(sys.argv[1:]))
