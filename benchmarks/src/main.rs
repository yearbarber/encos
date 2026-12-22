#![deny(unsafe_code)]
use std::{hint::black_box, time::Instant};

mod bev;
mod change;
mod contacts;
mod enc;
mod gec;
mod groups;
mod hec;
mod plain;
mod shi;
mod tick;

#[derive(Clone, Copy, Debug, PartialEq, bevy_ecs::component::Component, shipyard::Component)]
pub struct Position(pub [f32; 3]);
#[derive(Clone, Copy, Debug, PartialEq, bevy_ecs::component::Component, shipyard::Component)]
pub struct Velocity(pub [f32; 3]);
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, bevy_ecs::component::Component, shipyard::Component,
)]
pub struct Health(pub u64);
#[derive(Clone, Copy, Debug, bevy_ecs::component::Component, shipyard::Component)]
pub struct Power;

#[derive(Clone, Copy, Debug)]
struct Bench {
    job: &'static str,
    engine: &'static str,
    method: &'static str,
    n: usize,
    pct: usize,
    seed: u64,
    trials: usize,
    rounds: usize,
    ops: usize,
}
const RANDOM: usize = 32_768;
const WARMUP: usize = 2;

#[inline(always)]
fn coords(i: usize) -> (Position, Velocity) {
    (
        Position([i as f32, 13.0, -90.0]),
        Velocity([
            1.0 + (i % 3) as f32,
            -((1 + i % 5) as f32),
            (i % 7) as f32 - 3.0,
        ]),
    )
}
#[inline(always)]
fn advance(p: &mut Position, v: &Velocity) {
    p.0[0] += v.0[0];
    p.0[1] += v.0[1];
    p.0[2] += v.0[2];
}
#[inline(never)]
fn movement(ps: &mut [Position], vs: &[Velocity]) {
    assert_eq!(ps.len(), vs.len());
    for i in 0..ps.len() {
        advance(&mut ps[i], &vs[i]);
    }
}
#[inline(always)]
fn hp(i: usize) -> Health {
    Health(90_000_001 + 17 * i as u64)
}
#[inline(always)]
fn exchange(a: &mut Health, b: &mut Health) {
    let amount = (a.0 ^ b.0) & 7;
    a.0 += amount;
    b.0 -= amount;
}
#[inline(always)]
fn transfer(a: &mut Health, b: &mut Health) {
    a.0 += 1;
    b.0 -= 1;
}
#[inline(never)]
fn pairs(mut rows: &mut [Health]) {
    while let Some((x, remaining)) = rows.split_first_mut() {
        for y in &mut *remaining {
            exchange(x, y);
        }
        rows = remaining;
    }
}
#[inline(always)]
fn pairs_refs(mut rows: &mut [&mut Health]) {
    while let Some((x, remaining)) = rows.split_first_mut() {
        for y in &mut *remaining {
            exchange(x, y);
        }
        rows = remaining;
    }
}
fn random(s: &mut u64) -> usize {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s as usize
}
impl Bench {
    fn measure(self, mut pass: impl FnMut()) {
        let mut stats = Vec::with_capacity(self.trials);
        for trial in 0..self.trials + WARMUP {
            let start = Instant::now();
            for _ in 0..self.rounds {
                pass();
            }
            let elapsed = start.elapsed().as_nanos();
            if trial >= WARMUP {
                stats.push(elapsed);
            }
        }
        for (trial, elapsed) in stats.into_iter().enumerate() {
            println!(
                "{},{},{},{},{},{},{},{},{},{}",
                self.job,
                self.engine,
                self.method,
                self.n,
                self.pct,
                self.seed,
                trial,
                self.rounds,
                self.ops,
                elapsed
            );
        }
    }
    fn passes(&self) -> usize {
        (WARMUP + self.trials) * self.rounds
    }
    fn ops_for<T>(&self, mut id: impl FnMut(usize) -> T) -> Vec<(T, T)> {
        let mut seed = self.seed | 1;
        (0..RANDOM)
            .map(|_| {
                let a = random(&mut seed) % self.n;
                let r = random(&mut seed) % (self.n - 1);
                let b = if random(&mut seed) % 100 < self.pct {
                    a
                } else {
                    r + usize::from(r >= a)
                };
                (id(a), id(b))
            })
            .collect()
    }
    fn verify_hp(&self, actual: impl IntoIterator<Item = Health>) {
        let mut ref_values = (0..self.n).map(hp).collect::<Vec<_>>();
        if self.job == "transfer" {
            for (a, b) in self.ops_for(|i| i) {
                ref_values[a].0 += self.passes() as u64;
                ref_values[b].0 -= self.passes() as u64;
            }
        } else {
            for _ in 0..self.passes() {
                for a in 0..self.n {
                    for b in (a + 1)..self.n {
                        let delta = (ref_values[a].0 ^ ref_values[b].0) & 7;
                        ref_values[a].0 += delta;
                        ref_values[b].0 -= delta;
                    }
                }
            }
        }
        let mut got = actual.into_iter();
        for (i, expected) in ref_values.into_iter().enumerate() {
            assert_eq!(got.next(), Some(expected), "{self:?}, row {i}");
        }
        assert!(got.next().is_none());
    }
    fn verify_pos(&self, actual: impl IntoIterator<Item = Position>) {
        let mut got = actual.into_iter();
        for i in 0..self.n {
            let (mut p, v) = coords(i);
            for j in 0..3 {
                p.0[j] += self.passes() as f32 * v.0[j];
            }
            assert_eq!(got.next(), Some(p), "{self:?}, row {i}");
        }
        assert!(got.next().is_none());
    }
}
fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let seed = args.get(1).map_or(17, |x| x.parse::<u64>().unwrap());
    let quick = args.iter().any(|x| x == "--quick");
    let mut jobs = vec![];
    let mut add = |job: &'static str,
                   engine: &'static str,
                   methods: &'static [&'static str],
                   n: usize,
                   pct: usize,
                   rounds: usize,
                   ops: usize| {
        for &method in methods {
            if let Ok(pattern) = std::env::var("BENCH_FILTER")
                && !format!("{job}.{engine}.{method}.{n}.{pct}").contains(&pattern)
            {
                continue;
            }
            jobs.push(Bench {
                job,
                engine,
                method,
                n,
                pct,
                seed,
                trials: if quick { 1 } else { 9 },
                rounds: if quick { 1 } else { rounds },
                ops,
            });
        }
    };
    let sizes = [512, 65_536, 1_048_576];
    for n in sizes {
        let r = usize::div_ceil(1_048_576, n);
        add(
            "move",
            "encos",
            &["query", "columns", "for_each"],
            n,
            0,
            r,
            n,
        );
        add(
            "move",
            "hecs",
            &["prepared", "columns", "query"],
            n,
            0,
            r,
            n,
        );
        add(
            "move",
            "bevy",
            &["query", "columns", "untracked", "for_each"],
            n,
            0,
            r,
            n,
        );
        add("move", "shipyard", &["join"], n, 0, r, n);
        add("move", "gecs", &["iter", "columns"], n, 0, r, n);
        add("move", "vec", &["columns", "flat"], n, 0, r, n);
    }
    for n in [512, 65_536] {
        for pct in [0, 50] {
            for e in ["encos", "hecs", "bevy", "shipyard", "gecs"] {
                add("transfer", e, &["pair", "seq"], n, pct, 8, RANDOM);
            }
            add(
                "transfer",
                "encos",
                &[
                    "keys",
                    "pack_each_pass",
                    "resolved",
                    "resolve_each_pass",
                    "resolved_seq",
                    "cells",
                    "cells_each_pass",
                ],
                n,
                pct,
                8,
                RANDOM,
            );
            add(
                "transfer",
                "encos",
                &["fetch", "indexed"],
                n,
                pct,
                8,
                RANDOM,
            );
            add("transfer", "gecs", &["view"], n, pct, 8, RANDOM);
            add(
                "transfer",
                "bevy",
                &["pair_untracked", "seq_untracked"],
                n,
                pct,
                8,
                RANDOM,
            );
            add("transfer", "vec", &["seq"], n, pct, 8, RANDOM);
        }
    }
    let n = 512;
    let count = n * (n - 1) / 2;
    for n in [512, 4096] {
        add(
            "contacts",
            "encos",
            &["all", "sweep"],
            n,
            0,
            if n == 512 { 8 } else { 1 },
            1,
        );
    }
    for e in ["encos", "hecs", "bevy", "gecs", "vec"] {
        add("all_pairs", e, &["columns"], n, 0, 4, count);
    }
    add("all_pairs", "shipyard", &["refs", "apply"], n, 0, 4, count);
    add(
        "all_pairs",
        "bevy",
        &["combinations", "untracked"],
        n,
        0,
        4,
        count,
    );
    add(
        "all_pairs",
        "encos",
        &["lookup", "for_each_pair"],
        n,
        0,
        4,
        count,
    );
    for e in ["encos", "hecs", "bevy", "shipyard", "gecs"] {
        add("lifecycle", e, &["individual"], 4096, 0, 4, 4096);
    }
    add(
        "churn",
        "encos",
        &["individual", "deferred"],
        16_384,
        0,
        4,
        4096,
    );
    for e in ["encos", "hecs", "bevy", "gecs", "shipyard"] {
        add("tick", e, &["standard"], 65_536, 1, 12, 1);
    }
    add("tick", "encos", &["keys"], 65_536, 1, 12, 1);
    add("tick", "bevy", &["columns"], 65_536, 1, 12, 1);
    for n in [8, 128] {
        for e in ["encos", "hecs", "bevy", "gecs"] {
            add("group", e, &["simultaneous"], n, 0, 2048 / n, 32);
        }
    }
    for n in [8, 32, 48, 64, 96, 128, 256] {
        if n != 8 && n != 128 {
            add("group", "encos", &["simultaneous"], n, 0, 2048 / n, 32);
        }
        add(
            "group",
            "encos",
            &["ordered", "scattered", "nearby"],
            n,
            0,
            2048 / n,
            32,
        );
        add(
            "group",
            "vec",
            &["simultaneous", "ordered"],
            n,
            0,
            2048 / n,
            32,
        );
    }
    add(
        "lifecycle",
        "encos",
        &["array", "vec_batch", "iter_batch", "deferred"],
        4096,
        0,
        4,
        4096,
    );
    for e in ["hecs", "shipyard", "bevy"] {
        add("lifecycle", e, &["batch"], 4096, 0, 4, 4096);
    }
    for e in ["encos", "hecs", "shipyard", "bevy"] {
        add("change", e, &["add_remove"], 4096, 0, 4, 4096);
    }
    assert!(!jobs.is_empty());
    let mut order = seed.wrapping_mul(257) | 1;
    for i in (1..jobs.len()).rev() {
        jobs.swap(i, random(&mut order) % (i + 1));
    }
    println!("job,engine,method,n,self_pct,seed,trial,rounds,operations_per_round,total_ns");
    for b in jobs {
        if b.job == "contacts" {
            contacts::run(b);
            continue;
        }
        if b.job == "change" {
            change::run(b);
            continue;
        }
        if b.job == "group" {
            groups::run(b);
            continue;
        }
        if b.job == "tick" {
            tick::run(b);
            continue;
        }
        match b.engine {
            "encos" => enc::run(b),
            "hecs" => hec::run(b),
            "bevy" => bev::run(b),
            "gecs" => gec::run(b),
            "shipyard" => shi::run(b),
            "vec" => plain::run(b),
            _ => unreachable!(),
        }
    }
}
