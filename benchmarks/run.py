"""
run the benchmarks with stable rust
all the timings are in nanoseconds
"""

from __future__ import annotations

import argparse
from collections import defaultdict
import csv
import os
from pathlib import Path
import shutil
import statistics
import subprocess as sp
import time

ROOT = Path(__file__).resolve().parent
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
SEEDS = [17, 503, 941, 109, 777, 41, 233, 283, 1229, 10007, 5521]
KEY = ["job", "engine", "method", "n", "self_pct"]
TRIALS = 9


def physical_cores():
    available = sorted(getattr(os, "sched_getaffinity", lambda _: range(os.cpu_count() or 1))(0))
    if os.getenv("BENCH_CPUS"):
        return [int(i) for i in os.environ["BENCH_CPUS"].split(",")]

    cores = {}
    for cpu in available:
        path = Path(f"/sys/devices/system/cpu/cpu{cpu}/topology/thread_siblings_list")
        siblings = path.read_text().strip() if path.exists() else str(cpu)
        cores.setdefault(siblings, cpu)

    return list(cores.values())[:4]


def build(suite, profile, env):
    name, features = ("encos-comparison", "comparison") if suite == "comparison" else ("scaling", "parallel")
    sp.run(["cargo", "+stable", "build", "--locked", "--profile", profile,
            "--features", features, "--bin", name], cwd=ROOT, check=True, env=env)

    return TARGET / profile / (name + (".exe" if os.name == "nt" else ""))


def summarize(out, suite, timings):
    with (out / f"{suite}.csv").open("w", newline="") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        writer.writerow(["profile", *KEY, "processes", "samples", "p25_ns", "median_ns", "p75_ns"])
        for key, processes in sorted(timings.items()):
            medians = [statistics.median(values) for values in processes.values()]
            quantiles = (statistics.quantiles(medians, n=4, method="inclusive")
                         if len(medians) > 1 else medians * 3)
            writer.writerow([*key, len(medians), TRIALS * len(medians), *[round(x, 6) for x in quantiles]])


def run(suite, args):
    env = dict(os.environ, CARGO_TARGET_DIR=str(TARGET))
    env.pop("BENCH_FILTER", None)
    cpus = physical_cores()
    can_pin = shutil.which("taskset") and hasattr(os, "sched_getaffinity")
    if suite == "comparison":
        allowed = getattr(os, "sched_getaffinity", lambda _: set(cpus))(0)
        cpu = int(os.environ.get("BENCH_CPU", 2 if 2 in allowed else cpus[0]))
        profiles = ["release"] if args.quick else ["release", "thin"]
        runs = [(p, build(suite, p, env), [cpu]) for p in profiles]
    else:
        binary = build(suite, "release", env)
        counts = sorted({min(2, len(cpus)), len(cpus)})
        runs = [(f"{n}_workers", binary, cpus[:n]) for n in counts]

    cases = set()
    timings = defaultdict(lambda: defaultdict(list))
    seeds = SEEDS[:args.runs]
    written = False
    for i, seed in enumerate([SEEDS[0], *seeds]):
        if i and args.quick:
            break
        for profile, binary, mask in runs[::(-1)**i]:
            pin = ",".join(map(str, mask))
            command = ["taskset", "-c", pin] if can_pin else []
            command += [str(binary), str(seed)]
            if suite == "scaling":
                env["RAYON_NUM_THREADS"] = str(len(mask))
            if not i:
                command.append("--quick")
            start = time.perf_counter()
            lines = sp.check_output(command, cwd=ROOT, env=env, text=True).splitlines()
            rows = list(csv.DictReader(lines))
            if not cases:
                cases = {tuple(row[k] for k in KEY) for row in rows}
            trials = TRIALS if i else 1
            seen = set()
            for row in rows:
                key = tuple(row[k] for k in KEY)
                trial = int(row["trial"])
                assert key in cases and int(row["seed"]) == seed
                assert 0 <= trial < trials and (key, trial) not in seen
                seen.add((key, trial))
                if i:
                    operations = int(row["rounds"]) * int(row["operations_per_round"])
                    ns = int(row["total_ns"]) / operations
                    timings[(profile, *key)][seed].append(ns)
            assert cases and len(seen) == len(cases) * trials
            tag = "check" if not i else f"{seed:5}"
            print(f"{profile:10} {tag}   {len(cases)} cases   {time.perf_counter()-start:5.2f}s"
                  f"   cpus {pin if can_pin else 'unpinned'}", flush=True)
            if i:
                raw = args.output / f"{suite}-raw.tmp"
                with raw.open("a" if written else "w", newline="") as stream:
                    writer = csv.writer(stream, lineterminator="\n")
                    if not written:
                        writer.writerow(["profile", *rows[0]])
                    writer.writerows([profile, *row.values()] for row in rows)
                    written = True

    if args.quick:
        return
    assert len(timings) == len(cases) * len(runs)
    assert all(set(processes) == set(seeds) for processes in timings.values())
    (args.output / f"{suite}-raw.tmp").replace(args.output / f"{suite}-raw.csv")
    summarize(args.output, suite, timings)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--suite", choices=["all", "comparison", "scaling"], default="all")
    parser.add_argument("--output", type=Path, default=ROOT / "data")
    parser.add_argument("--quick", action="store_true", help="check the results without saving timings")
    parser.add_argument("--runs", type=int, choices=range(1, len(SEEDS) + 1), default=len(SEEDS))
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    print(sp.check_output(["rustc", "+stable", "--version"], text=True).strip(), flush=True)
    for suite in ["comparison", "scaling"]:
        if args.suite in ("all", suite):
            run(suite, args)


if __name__ == "__main__":
    main()
