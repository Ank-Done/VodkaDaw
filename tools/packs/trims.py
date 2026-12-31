"""Sets the level of each pack from what the real player measured.

    python tools/packs/trims.py out/packcheck.jsonl

Reads the lines that `packcheck` wrote (wt-sounds: app/desk/examples/packcheck.rs) for the packs as they are built
now, and rewrites `TRIMS` in plan.py: each pack moves so that its middle note is as loud as the synth sounds
(-32 dB in the player's measure) unless its peak would then pass -17.5 dB; then the peak decides. Build again
afterwards. The build itself lets no recording peak above -5 dBFS, so packs whose strokes are sharp (guitars,
basses, plucked strings) stay quieter than that: their loudest moment is as loud as that of the others.
"""
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import plan  # noqa: E402

LOUD, PEAK = -32.0, -17.5


def main(path):
    new = dict(plan.TRIMS)
    for line in Path(path).read_text("utf-8").splitlines():
        got = json.loads(line)
        move = min(LOUD - got["loud"], PEAK - got["peak"])
        report = Path(__file__).parents[2] / "out" / "packs" / "_report" / f"{got['id']}.json"
        held = json.loads(report.read_text("utf-8")).get("pack_gain_down", 0.0) if report.exists() else 0.0
        if held < -0.05:
            # The build already holds this pack down for the peak of its sharpest recording. Asking for more
            # changes nothing. To make it quieter, what was asked in vain has to come off first.
            move = 0.0 if move > 0 else move + held
        new[got["id"]] = round(new.get(got["id"], 0.0) + move, 1)
        print(f"{got['id']:28s} loud {got['loud']:6.1f} peak {got['peak']:6.1f}  moves {move:+5.1f}  trim now {new[got['id']]:+5.1f}")
    known = {p["id"] for p in plan.PACKS}
    new = {k: v for k, v in sorted(new.items()) if k in known}
    file = Path(__file__).with_name("plan.py")
    text = file.read_text("utf-8")
    text = re.sub(r"^TRIMS = \{.*?\}$", "TRIMS = " + json.dumps(new), text, count=1, flags=re.M | re.S)
    file.write_text(text, "utf-8", newline="\n")


if __name__ == "__main__":
    main(sys.argv[1])
