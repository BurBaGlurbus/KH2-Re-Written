"""List the enemy-script services the room never acts on (#61).

The enemy crate hands requests for other subsystems on as `Event::Service`
with a name (`source/game/enemy/src/traps/service.rs`: `forward_traps!`,
`forward_object_traps!` and direct `forward(...)` calls). The room acts on
the names it matches; every other name is only reported. This script lists
the forwarded traps whose name appears nowhere in `source/main/src`.

With a private script survey (the JSON `enemy_script_survey` writes: each
script's model and its `table:index` traps), it also counts the scripts that
call each one and lists, for the named models, the ones they call.

    python tools/enemy_service_gaps.py [<survey.json> [<model> ...]]
"""

import collections
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SERVICE = ROOT / "source/game/enemy/src/traps/service.rs"
MAIN = ROOT / "source/main/src"


def forwarded():
    """`table:index` -> service name for the traps service.rs forwards."""
    src = SERVICE.read_text(encoding="utf-8")
    label = dict(re.findall(r'^\s*([a-z0-9_]+)\s*=\s*"([a-z0-9_]+)",', src, re.M))
    for fn, name in re.findall(
        r'fn ([a-z0-9_]+)\([^)]*\)[^{]*\{[^}]*?forward\(ctx, m, args, "([a-z0-9_]+)"',
        src,
        re.S,
    ):
        label[fn] = name
    table = src[src.index("pub fn lookup") : src.index("_ => return None")]
    out = {}
    for keys, ident in re.findall(r"((?:\(\d+, \d+\)\s*\|?\s*)+)=>\s*([a-z0-9_]+)", table):
        for t, i in re.findall(r"\((\d+), (\d+)\)", keys):
            if ident in label:
                out[f"{t}:{i}"] = label[ident]
    return out


def shadowed():
    """`table:index` keys an earlier module of `traps::lookup` answers
    first (`traps/mod.rs` asks each module in turn), so service.rs's own
    entry for them never runs."""
    mod = (ROOT / "source/game/enemy/src/traps/mod.rs").read_text(encoding="utf-8")
    earlier = set()
    for name in re.findall(r"(\w+)::lookup\(table, index\)", mod):
        if name == "service":
            break
        src = (ROOT / f"source/game/enemy/src/traps/{name}.rs").read_text(encoding="utf-8")
        start = src.find("pub fn lookup")
        body = src[start : src.find("\n}\n", start)]
        earlier |= {f"{t}:{i}" for t, i in re.findall(r"\((\d+), (\d+)\)", body)}
    return earlier


def named_in_room():
    names = set()
    for f in MAIN.rglob("*.rs"):
        names |= set(re.findall(r'"([a-z0-9_]+)"', f.read_text(encoding="utf-8")))
    return names


def main(argv):
    hidden = shadowed()
    traps = {k: v for k, v in forwarded().items() if k not in hidden}
    room = named_in_room()
    gaps = {k: v for k, v in traps.items() if v not in room}
    print(f"{len(traps)} forwarded traps, {len(gaps)} the room never names:")
    for key, name in sorted(gaps.items(), key=lambda kv: kv[1]):
        print(f"  {key} {name}")
    if len(argv) < 2:
        return 0
    survey = json.loads(pathlib.Path(argv[1]).read_text(encoding="utf-8"))
    use = collections.Counter()
    per = {}
    for s in survey["scripts"]:
        hit = sorted({gaps[t] for t in s["traps"] if t in gaps})
        per[s["model"]] = hit
        use.update(hit)
    print("scripts calling each:", ", ".join(f"{n} {c}" for n, c in use.most_common()))
    clean = sum(1 for v in per.values() if not v)
    print(f"scripts calling none: {clean} of {len(per)}")
    for model in argv[2:]:
        print(f"{model}: {per.get(model)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
