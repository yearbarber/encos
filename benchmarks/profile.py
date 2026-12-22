"""
record the optimized encos loops on linux
and draw their inline call stacks.
"""

from __future__ import annotations

import argparse
from collections import Counter
import os
from pathlib import Path
import re
import shutil
import subprocess as sp
import tempfile

ROOT = Path(__file__).resolve().parent
STAGES = {
    "pairs": ("owner_pairs", "borrowed_keys", "resolved_rows"),
    "groups": ("ordered", "nearby", "scattered"),
    "lifecycle": ("spawn_each", "destroy_each", "drop_owners", "flush_queue"),
}

SUBTITLES = {
    "pairs": "32,768 transfers per pass, same pairs in all three loops",
    "groups": "32 groups of 128 targets per pass, same number of visits",
    "lifecycle": "two batches of 4,096 per pass, one destroyed and one dropped then flushed",
}


def output(*cmd):
    return sp.check_output(cmd, text=True)


def frames(exe, offsets, name):
    loads = []
    for line in output("readelf", "-lW", exe).splitlines():
        fields = line.split()
        if fields and fields[0] == "LOAD" and "E" in fields[6:]:
            loads.append(tuple(int(fields[i], 16) for i in (1, 2, 4)))

    def address(ip):
        for start, base, length in loads:
            if start <= ip < start + length:
                return ip - start + base
        return ip

    text = sp.check_output(
        ["addr2line", "-aCfi", "-e", exe],
        input="".join(f"{address(ip):x}\n" for ip in offsets),
        text=True,
    )

    blocks = re.split(r"^0x[0-9a-f]+\n", text, flags=re.MULTILINE)[1:]
    result = {}
    calls = {}
    source_lines = (ROOT / "src/bin/profile.rs").read_text().splitlines()
    for ip, block in zip(offsets, blocks, strict=True):
        lines = block.splitlines()
        names = []
        for fn, path in zip(lines[::2], lines[1::2], strict=True):
            fn = fn.split("::{{closure}}")[0].rsplit("::", 1)[-1]
            file, _, line = path.rpartition(":")
            source = Path(file)
            if source.name == "profile.rs":
                names.append(fn)

                number = line.partition(" ")[0]
                if fn == name and number.isdigit() and 0 < int(number) <= len(source_lines):
                    call = source_lines[int(number) - 1].strip().partition("(")[0]
                    if call in STAGES[name]:
                        calls[ip] = call

            elif (ROOT.parent / "src") in source.parents:
                names.append(f"{source.stem}::{fn}")
            elif "/slice/sort/" in path:
                names.append("slice::sort_unstable")
            elif fn == "get_disjoint_mut":
                names.append("slice::get_disjoint_mut")
        result[ip] = names
    return result, calls


def fold(exe, name):
    data = output("perf", "script", "-i", "perf.data", "--no-inline", "-F", "ip,dso")

    stacks = []
    for sample in re.split(r"\n\s*\n", data.strip()):
        stack = []
        lines = sample.splitlines()
        in_libc = bool(lines and "/libc.so" in lines[0])
        for line in lines:
            if line.endswith(f"({exe})"):
                stack.append(int(line.split()[0], 16))
        stacks.append((stack, in_libc))

    offsets = sorted({ip for stack, _ in stacks for ip in stack})
    symbols, calls = frames(exe, offsets, name)
    counts = Counter()
    recovered = 0

    for stack, in_libc in stacks:
        names = ["libc"] if in_libc else []
        for ip in stack:
            for fn in symbols[ip]:
                if not names or names[-1] != fn:
                    names.append(fn)
        names.reverse()
        for i, fn in enumerate(names):
            if fn in STAGES[name]:
                counts[";".join(names[i:])] += 1
                break
        else:
            if in_libc and stack and stack[0] in calls:
                counts[calls[stack[0]] + ";libc"] += 1
                recovered += 1

    if set(key.split(";")[0] for key in counts) != set(STAGES[name]) or sum(counts.values()) < 0.9 * len(stacks):
        raise RuntimeError(f"couldn't resolve the timed stages of {name}: {counts.most_common(4)}")

    Path("stacks.folded").write_text("".join(f"{k} {v}\n" for k, v in sorted(counts.items())))
    print(f"{name}: {sum(counts.values())} of {len(stacks)} samples in the measured loops"
          f" ({recovered} from call sites)", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("names", nargs="*", default=list(STAGES))
    parser.add_argument("--output", type=Path, default=ROOT / "data" / "profiles")
    parser.add_argument("--rounds", type=int)
    args = parser.parse_args()
    if any(name not in STAGES for name in args.names):
        parser.error("choose pairs, groups or lifecycle")

    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
    env = dict(os.environ, CARGO_TARGET_DIR=str(target), RUSTFLAGS="-C force-frame-pointers=yes")
    sp.run(["cargo", "+stable", "build", "--locked", "--profile", "profiling", "--bin", "profile"],
           check=True, cwd=ROOT, env=env)

    exe = target / "profiling" / "profile"
    cpu = int(os.environ.get("BENCH_CPU", "2"))
    pin = ["taskset", "-c", str(cpu)] if shutil.which("taskset") and cpu in os.sched_getaffinity(0) else []

    for name in args.names:
        with tempfile.TemporaryDirectory() as tmp:
            os.chdir(tmp)
            rounds = [] if args.rounds is None else [str(args.rounds)]

            sp.run(["perf", "record", "-q", "-e", "cpu-clock:u", "-c", "1000000",
                    "--call-graph", "dwarf,16384", "--", *pin, exe, name, *rounds], check=True)
            fold(exe, name)
            shutil.copy("stacks.folded", out / f"{name}.folded")

            sp.run(["flamegraph", "--perfdata", "perf.data", "--no-inline",
                    "--post-process", "cat stacks.folded", "--deterministic", "--palette", "rust",
                    "--min-width", "1.0", "--title", f"encos / {name}", "--subtitle", SUBTITLES[name],
                    "-o", out / f"{name}.svg"], check=True)
            os.chdir(ROOT)


if __name__ == "__main__":
    main()
