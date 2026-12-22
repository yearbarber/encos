## measuring encos

the [comparison](src/main.rs) runs the same work through encos, gecs, hecs, bevy_ecs and shipyard. the [parallel tests](src/bin/scaling.rs) measure encos on its own. the two suites have separate timings.

[all single-threaded results](results/comparison.csv) · [parallel results](results/scaling.csv) · [source and dependency versions](Cargo.toml)

### running it

from the root of the repo, with rustup, stable rust and python 3.10 or newer installed, run

```sh
python3 benchmarks/run.py --quick
python3 benchmarks/run.py
```

`--quick` checks the results without saving timings. the second command writes the raw intervals and summaries to `benchmarks/data/`. it leaves the results in this readme alone. pass `--suite comparison` or `--suite scaling` to run just one suite. `--runs 3` is useful for trying a change.

you can also pick a single case. the filter matches part of `job.engine.method.n.self_pct`.

```sh
BENCH_FILTER=transfer.encos.keys.65536.0 cargo +stable run --release --locked \
    --manifest-path benchmarks/Cargo.toml --features comparison -- 17
```

the comparison is a separate cargo package. using encos doesn't pull in any of the other ecs crates.

### what does a number mean?

each case warms up twice, then times nine intervals. an interval can contain many passes. divide `total_ns` by `rounds` for a whole pass and by `operations_per_round` again for one operation. each case runs in eleven fresh processes with different seeds. the middle number in the csv is the median of the eleven process medians. `p25_ns` and `p75_ns` describe the middle half of those medians.

the number is an average over a loop. when one iteration takes less than a nanosecond on average, the cpu can be working on several iterations at once. timing a single call in isolation can give you a very different answer.

the runs here used an intel core i3-12100 on x86-64 linux with rust 1.96.0. the comparison ran on logical cpu 2. the runner uses `taskset` when available. `BENCH_CPU` selects the comparison cpu and `BENCH_CPUS` takes a comma-separated list for the parallel suite. the cpu frequency wasn't locked and other programs could run on the machine.

`release` uses cargo's release defaults. `thin` changes two things together, thin link-time optimization and one codegen unit. the runner alternates which build runs first across seeds and shuffles the cases within a run. inputs are generated before the clock starts unless the case says it includes preparation. the benchmarks use `black_box` around inputs and check the results after timing. no profiler was running during the measurements.

### one tick

[the tick](src/tick.rs) updates 49,152 movers, leaves 16,384 stationary, transfers health 4,096 times among movers with a 1% chance of targeting yourself and spawns and immediately removes 256 temporary movers. each implementation checks the positions and health afterwards. encos flushes before the pass and uses `for_matching_mut!` for movement. both encos paths use `get_pair_mut`.

| how the tick runs | release, µs | middle half, µs | thin, µs |
|---|---:|---:|---:|
| encos, `EntityRef` | 49.91 | 49.51–50.93 | 51.42 |
| encos, `&Entity` | 56.95 | 56.54–58.54 | 58.22 |
| gecs 0.3.0 | 59.72 | 59.24–60.72 | 60.03 |
| hecs 0.11.4 | 71.44 | 70.44–71.69 | 70.97 |
| bevy_ecs 0.20.1, contiguous | 110.00 | 109.76–112.96 | 94.25 |
| bevy_ecs 0.20.1, ordinary query | 136.11 | 135.53–140.31 | 120.47 |
| shipyard 0.11.5 | 249.67 | 248.93–255.38 | 250.79 |

the target lists are ready to use. if you rebuild them every frame, include that in your own measurements. rendering, event delivery, finding the targets, change observers and a full game scheduler are outside this tick.

### where does the time go?

these are release medians. a blank means there's no equivalent case in this suite.

| operation | encos | gecs | hecs | bevy_ecs | shipyard |
|---|---:|---:|---:|---:|---:|
| move one of 65,536 actors, ns | 0.42 | 0.68 | 0.68 | 1.17 | 3.49 |
| same movement loop on slices, ns per actor | 0.56 | 0.56 | 0.57 | 0.65 |  |
| distinct pair among 512, ns | 1.24 | 1.61 | 1.82 | 7.09 | 1.97 |
| distinct pair among 65,536, ns | 6.88 | 3.61 | 4.96 | 14.68 | 4.29 |
| 8 simultaneous targets, ns per group | 5.92 | 8.88 | 25.33 | 46.47 |  |
| 128 simultaneous targets, µs per group | 0.52 | 3.01 | 1.24 | 3.12 |  |
| individual spawn and destroy, ns per entity | 6.72 | 6.08 | 27.09 | 48.70 | 64.66 |
| add velocity then remove it, ns per entity | 21.98 |  | 43.59 | 73.66 | 31.05 |

the encos pair rows use `&Entity`. following references to scattered owners was one of the slower ways to do this. the next table shows what happens when you already have the slots.

- [encos](src/enc.rs) uses typed queries and live owners. adding or removing a component moves the entity to a different table and gives you a new owner. an external id that persisted across the move would take extra work.
- [gecs](src/gec.rs) uses generated archetypes with dynamic capacity. it resolves handles before borrowing from a slice. the suite doesn't emulate a change of archetype by replacing an entity.
- [hecs](src/hec.rs) reuses prepared queries and views. it checks for a self-target before calling `get_disjoint_mut`. the csv also has an ordinary movement query.
- [bevy_ecs](src/bev.rs) reuses query state and borrows the query once per pass. only cases with `untracked` in the name bypass change detection. the structural workloads include tracker cleanup.
- [shipyard](src/shi.rs) joins sparse sets for movement and uses `apply_mut` for distinct pairs. the all-pairs `refs` case gathers references in a vector each pass.
- [plain vectors](src/plain.rs) give you a reference for the cost of the arithmetic and slice access. the `columns` cases share the same non-inlined loops. a query that inlines the arithmetic can compile differently.

### how often will you use the list?

[one pass](src/enc.rs) processes 32,768 random pairs. add one to the first player's health and subtract one from the second. the numbers are ns per requested transfer.

| inputs | 512 players | 65,536 players | 65,536 with 50% self-targets |
|---|---:|---:|---:|
| owner references, `get_pair_mut` | 1.24 | 6.88 | 7.32 |
| owner references, `fetch_mut` | 1.23 | 6.78 | 7.21 |
| copy the slots from the references every pass | 1.47 | 5.56 | 6.65 |
| reuse `EntityRef`s | 0.94 | 3.34 | 5.05 |
| resolve the slots every pass | 1.35 | 3.72 | 4.53 |
| reuse row indices, `get_pair_mut` | 0.66 | 1.69 | 3.38 |
| reuse row indices, two separate updates | 0.82 | 1.70 | 1.33 |
| build a list of cell references from keys every pass | 1.37 | 3.88 | 3.42 |
| reuse the cell references | 0.59 | 1.69 | 1.30 |

rebuilding a list reuses the buffer. resolving starts with keys. packing starts with owner references. reusing a row index or cell reference keeps the column borrowed, so you can't move rows in between passes. reusing owner-backed keys leaves the world free to change.

a self-transfer cancels out for this arithmetic. a pair can skip the transfer or do something special for a self-target. two separate updates do both writes. that can change the answer with saturating arithmetic or a custom rule for a self-hit.

### groups and pairs

[the group benchmark](src/groups.rs) borrows every target at once in the order requested, then increments each by its position in that group plus one. each pass runs 32 groups in a table of 2,048 rows. `n` in the csv is the group size. the checks compare every final value.

| ns per group | 8 | 32 | 48 | 64 | 96 | 128 | 256 |
|---|---:|---:|---:|---:|---:|---:|---:|
| every third row in order | 5.85 | 71 | 112 | 106 | 157 | 224 | 414 |
| the same rows shuffled | 5.92 | 183 | 267 | 381 | 435 | 523 | 1,058 |
| random distinct rows within the first `4 * n` | 5.91 | 184 | 260 | 362 | 424 | 528 | 1,033 |
| random distinct rows across the table | 5.87 | 188 | 351 | 424 | 657 | 896 | 2,057 |
| plain slice, every third row shuffled, `get_disjoint_mut` | 4.88 | 253 | 378 | 951 | 1,678 | 3,111 | 9,859 |
| encos, every third row shuffled, thin lto | 5.89 | 171 | 221 | 298 | 434 | 546 | 1,062 |

the first five rows use `release`. compare the second and last rows. for 64 shuffled targets, thin lto with one codegen unit took 298 ns against 381 ns in release. at 128 targets the order flipped. if you're picking a group size, measure that size with the build settings you'll ship.

the slice already has row numbers. encos starts with owners. [`get_many_mut`](../src/archetype.rs) knows the array length at compile time. for fewer than 24 targets it goes straight to `get_disjoint_mut`. the compiler can leave out the code for larger groups entirely.

for larger groups, encos first checks if the rows are already in increasing order. if they are, it splits off one reference at a time as it walks the column. otherwise it uses the standard slice check through 32 targets. above that, nearby rows fit in a bitset. for scattered rows it sorts the requests and puts the references back in the original order. duplicates still return an error on every path.

the cutoffs came from experiments on this machine. keeping the small case inline lets the compiler combine the slot lookups and the slice access. keeping the large case separate lets tables with the same component type and group size share that code.

for 512 actors there are 130,816 unordered pairs. with a transfer amount that depends on both current values, looking up each pair by owner took 1.92 ns per pair. `for_each_pair` walked the column directly in 0.67 ns per pair. both still visit every pair.

[the contact test](src/contacts.rs) asks a different question. which points on a 1,024 by 1,024 grid are within 8 units of each other? sorting by x lets the inner loop stop early. for 4,096 points, checking every pair took 3.99 ms. resolving the rows, sorting and checking the candidates took 0.24 ms. the buffer is reused but rebuilt and sorted on every pass. the test checks each point's count against the exhaustive loop. this works best when most points are far apart.

### creating and removing entities

each pass spawns 4,096 entities with position and velocity in a warmed world. it keeps all the owners alive, removes the entities and checks the table is empty. the time includes both ends of the lifetime.

| encos path | release, ns per entity | thin, ns per entity |
|---|---:|---:|
| individual `spawn` and `destroy` | 6.72 | 7.64 |
| `spawn_batch_from_iter` and `destroy` | 6.38 | 6.10 |
| build a vector, `spawn_batch_from_vec` and `destroy` | 10.55 | 10.66 |
| build an array, `spawn_batch` and `destroy` | 11.03 | 7.22 |
| individual `spawn`, drop the owners and `flush` | 5.53 | 6.41 |

for rows without destructors, a fully queued table can clear all its columns at once. a partial queue still removes individual rows. when components have destructors, encos handles each row separately so an unwind leaves the other ids queued.

[the churn test](src/enc.rs) replaces a random quarter of 16,384 owners each pass. it spawns each replacement before removing its predecessor, then checks every surviving owner. immediate destruction took 11.61 ns per replacement. dropping the old owners and flushing once per pass took 14.55 ns. [changing tables](src/change.rs) is a separate operation, adding a velocity to every stationary entity and removing it again.

### when do more threads help?

[the parallel suite](src/bin/scaling.rs) uses two rayon workers on logical cpus 0 and 2, then four on 0, 2, 4 and 6. those are separate physical cores on this machine. the pool starts before timing. handing work to the pool and waiting for completion are included. each row below is a complete pass in µs. the serial column is the ordinary query measured in the four-worker process.

| job | rows | serial | `par_for_each_mut` with 2 workers | `par_for_each_mut` with 4 workers |
|---|---:|---:|---:|---:|
| movement | 8,192 | 1.87 | 4.43 | 5.68 |
| movement | 65,536 | 27.65 | 12.08 | 12.91 |
| movement | 262,144 | 139.63 | 75.25 | 38.41 |
| smoothing | 8,192 | 302.78 | 153.68 | 162.52 |
| smoothing | 65,536 | 2,427.98 | 1,255.77 | 642.10 |
| smoothing | 262,144 | 9,729.04 | 4,879.47 | 2,530.39 |

movement adds three floats. smoothing takes 32 steps towards a target for each of those floats. both use 4,096 as the minimum chunk size. at 8,192 rows that leaves just two chunks. for cheap work, raising the minimum lets more small tables stay on the caller. for heavy work, smaller chunks can keep more workers busy. the [full results](results/scaling.csv) also include `par_chunks_mut` and tables with just 512 rows.

`run_parallel` splits different work across the same rows. here both systems read velocity. one writes position and the other writes a prediction. on 65,536 rows, two serial passes took 5.03 ms, fusing the two loops took 4.90 ms and running both systems on two workers took 2.57 ms. there are only two jobs, so adding two more workers didn’t help.

### flamegraphs

width is the share of samples that included that call. start at the bottom and read upwards. the boxes above a function are part of its time. left to right doesn't tell you when a call happened. open the svg locally in a browser to zoom or search.

**random pairs** · [svg](results/pairs.svg) · [stacks](results/pairs.folded)

![three ways to visit the same random pairs](results/pairs.svg)

each loop processes the same 32,768 pairs per pass. of 6,123 samples in those loops, 56.2% were in `owner_pairs`, 28.7% in `borrowed_keys` and 15.1% in `resolved_rows`. each step removes a lookup. preparation happens outside these loops. use the transfer table above if you need to rebuild the list.

**groups of 128** · [svg](results/groups.svg) · [stacks](results/groups.folded)

![ordered, nearby and scattered groups](results/groups.svg)

of 5,309 samples, 56.2% were in the scattered case. 1,597 samples included sorting. the ordered and nearby paths avoid sorting. if you already have the requests in row order, preserve it.

the group run recorded 5,315 samples in total. 270 of them landed in `libc` with a missing caller. the call sites in the outer loop let us include those in the right group. six samples fell outside the identified stages and are left out of the graph.

**entity lifetime** · [svg](results/lifecycle.svg) · [stacks](results/lifecycle.folded)

![spawning, destroying, dropping and flushing entities](results/lifecycle.svg)

each pass spawns two batches of 4,096. one is destroyed immediately, the other is dropped and flushed. one extra entity stays alive so the flush has to process individual rows. spawning runs twice, accounting for 42.9% of the 1,559 samples. immediate destruction took 21.6%, queueing took 21.7% and flushing took 13.7%. this profile uses a single `u64` component. the lifecycle timing table uses position and velocity.

**making the graphs**

on linux with `perf`, gnu `readelf`, `addr2line` and the [flamegraph cli](https://github.com/flamegraph-rs/flamegraph) installed, run

```sh
python3 benchmarks/profile.py
```

you can also pass `pairs`, `groups` or `lifecycle` to record just one. the script builds [the profiling loops](src/bin/profile.rs) in release mode with debug line information and frame pointers. it samples user-space cpu time every millisecond using `cpu-clock:u` and dwarf call stacks. linux needs to allow profiling your own process.

[the script](profile.py) resolves inlined calls with `addr2line` and keeps samples from the named loops. it counts each sample once and hides most standard library calls. `libc` means the sample landed in the c library. if a stack skips the caller there, the script checks which function the outer loop was calling on that line. it prints how many samples it could place and how many needed that extra step.

the folded stacks and interactive svgs go in `benchmarks/data/profiles/`. the raw perf recording is temporary. the graphs show where the cpu sampled instructions. they can't tell you how many cache misses occurred or how long one bounds check took.

### what would i try next?

- **if the targets change every frame**, store `EntityRef`s when you pick them. compare that with building a list of `&Entity`s first and copying their slots later. the `pack_each_pass` case measures the second approach.
- **if the same group gets hit a lot**, resolve its rows once and reuse the result of `get_many_mut` for as many updates as you can. if order affects the result, keep the original order. the group benchmark measures borrowing the whole group again each time.
- **if the points move slowly**, try keeping the last sorted list of keys while the same owners stay alive. measure how long it takes to update that order after movement. the sweep here sorts from scratch every pass.
- **if you're tuning a parallel system**, try 1,024, 4,096 and 16,384 rows per chunk on your own data. measure the whole system, including the time it takes to hand work to the pool.
