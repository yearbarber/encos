#![forbid(unsafe_code)]
use encos::prelude::*;
use std::{hint::black_box, time::Instant};

const MIN: usize = 4096;
const WARMUP: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Position([f32; 3]);
#[derive(Clone, Copy, Debug, PartialEq)]
struct Velocity([f32; 3]);
#[derive(Clone, Copy, Debug, PartialEq)]
struct Prediction([f32; 3]);

type Actor = HList![Position, Velocity, Prediction];
type Game = HList![Actor];
type Motion = request![&mut Position, &Velocity];
type Predict = request![&mut Prediction, &Velocity];
type Together = request![&mut Position, &mut Prediction, &Velocity];

fn actor(i: usize) -> Actor {
    hlist![
        Position([(i % 500) as f32, 3., -2.]),
        Velocity([1., 1. + (i % 11) as f32, -1.]),
        Prediction([2., -7., (i % 200) as f32])
    ]
}

#[inline(always)]
fn update<const STEPS: usize>(p: &mut [f32; 3], v: &Velocity) {
    if STEPS == 1 {
        for (x, y) in p.iter_mut().zip(v.0) {
            *x += y;
        }
    } else {
        for _ in 0..STEPS {
            for (x, y) in p.iter_mut().zip(v.0) {
                *x += (y - *x) * 0.0625;
            }
        }
    }
}

fn positions(hlist_pat![ps, vs]: HList![&mut [Position], &[Velocity]]) {
    for (p, v) in ps.iter_mut().zip(vs) {
        update::<32>(&mut p.0, v);
    }
}
fn predictions(hlist_pat![ps, vs]: HList![&mut [Prediction], &[Velocity]]) {
    for (p, v) in ps.iter_mut().zip(vs) {
        update::<32>(&mut p.0, v);
    }
}

fn run<const STEPS: usize>(n: usize, method: &str, seed: u64, quick: bool) {
    let two = matches!(method, "two_passes" | "fused" | "two_systems");
    let job = if two {
        "systems"
    } else if STEPS == 1 {
        "movement"
    } else {
        "smoothing"
    };
    let rounds = if quick {
        1
    } else {
        1_048_576usize.div_ceil(n * STEPS)
    };
    let trials = if quick { 1 } else { 9 };
    World::<Game>::run(|mut w| {
        let owners = w.spawn_batch_from_iter((0..n).map(actor));
        let mut times = Vec::new();
        for trial in 0..WARMUP + trials {
            let start = Instant::now();
            for _ in 0..rounds {
                let w = black_box(&mut w);
                match method {
                    "serial" => {
                        for hlist_pat![p, v] in w.query_mut::<Actor, Motion>() {
                            update::<STEPS>(&mut p.0, v);
                        }
                    }
                    "rows" => w.par_for_each_mut::<Actor, Motion>(MIN, |hlist_pat![p, v]| {
                        update::<STEPS>(&mut p.0, v);
                    }),
                    "chunks" => w.par_chunks_mut::<Actor, Motion>(MIN, |_, hlist_pat![ps, vs]| {
                        for (p, v) in ps.iter_mut().zip(vs) {
                            update::<STEPS>(&mut p.0, v);
                        }
                    }),
                    "two_passes" => {
                        w.flush();
                        let (_, hlist_pat![ps, ds]) =
                            w.columns_mut::<Actor, HList![Motion, Predict]>();
                        positions(ps);
                        predictions(ds);
                    }
                    "two_systems" => {
                        w.run_parallel::<Actor, HList![Motion, Predict]>(hlist![
                            positions,
                            predictions
                        ]);
                    }
                    "fused" => {
                        w.flush();
                        for hlist_pat![p, prediction, v] in w.query_mut::<Actor, Together>() {
                            update::<32>(&mut p.0, v);
                            update::<32>(&mut prediction.0, v);
                        }
                    }
                    _ => unreachable!(),
                }
            }
            let elapsed = start.elapsed().as_nanos();
            if trial >= WARMUP {
                times.push(elapsed);
            }
        }
        type Check = request![&Position, &Prediction];
        let actual = w.query::<Actor, Check>();
        assert_eq!(actual.len(), n);
        for (i, hlist_pat![p, prediction]) in actual.enumerate() {
            let hlist_pat![mut x, v, mut y] = actor(i);
            for _ in 0..rounds * (WARMUP + trials) {
                update::<STEPS>(&mut x.0, &v);
                if two {
                    update::<32>(&mut y.0, &v);
                }
            }
            assert_eq!(*p, x);
            assert_eq!(*prediction, y);
        }
        drop(owners);
        for (trial, elapsed) in times.into_iter().enumerate() {
            println!("{job},encos,{method},{n},0,{seed},{trial},{rounds},1,{elapsed}");
        }
    });
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let quick = args.iter().any(|s| s == "--quick");
    let seed = args.get(1).map_or(17, |s| s.parse::<u64>().unwrap());
    let mut order = seed | 1;
    let mut jobs = Vec::new();
    for n in [512, 8192, 65_536, 262_144] {
        for method in ["serial", "chunks", "rows"] {
            jobs.push((n, method, 1));
            jobs.push((n, method, 32));
        }
        for method in ["two_passes", "two_systems", "fused"] {
            jobs.push((n, method, 32));
        }
    }
    for i in (1..jobs.len()).rev() {
        order ^= order << 13;
        order ^= order >> 7;
        order ^= order << 17;
        jobs.swap(i, order as usize % (i + 1));
    }
    rayon::broadcast(|_| ());
    println!("job,engine,method,n,self_pct,seed,trial,rounds,operations_per_round,total_ns");
    for (n, method, steps) in jobs {
        if steps == 1 {
            run::<1>(n, method, seed, quick);
        } else {
            run::<32>(n, method, seed, quick);
        }
    }
}
