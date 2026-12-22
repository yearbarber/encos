#![forbid(unsafe_code)]
use encos::{prelude::*, world::Indexed};
use frunk_core::indices::Here;
use std::hint::black_box;

type Actor = HList![u64];
type Game = HList![Actor];
type Owner<'w> = Entity<'w, Here>;
type Key<'a, 'w> = EntityRef<'a, 'w, Here>;
type Row<'a, 'w> = RowIndex<'a, 'w, Here>;

const N: usize = 65_536;
const BASE: u64 = 1_000_000_000;
const SIZE: usize = 128;
const BATCHES: usize = 32;

fn random(s: &mut u64) -> usize {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s as usize
}

#[inline(always)]
fn transfer(pair: Pair<&mut u64>) {
    if let Pair::Distinct(a, b) = pair {
        *a += 1;
        *b -= 1;
    }
}

#[inline(never)]
fn owner_pairs<'w>(w: &mut World<'w, Game>, ops: &[(&Owner<'w>, &Owner<'w>)]) {
    for &(a, b) in ops {
        transfer(w.get_pair_mut::<u64>(a, b));
    }
}

#[inline(never)]
fn borrowed_keys<'w>(w: &mut World<'w, Game>, ops: &[(Key<'_, 'w>, Key<'_, 'w>)]) {
    for &(a, b) in ops {
        transfer(w.get_pair_mut::<u64>(a, b));
    }
}

#[inline(never)]
fn resolved_rows<'w>(
    hp: &mut Indexed<'_, 'w, Here, &mut [u64]>,
    ops: &[(Row<'_, 'w>, Row<'_, 'w>)],
) {
    for &(a, b) in ops {
        transfer(hp.get_pair_mut(a, b));
    }
}

fn pairs(rounds: usize) {
    World::<Game>::run(|mut w| {
        let team = w.spawn_batch_from_iter((0..N).map(|_| hlist![BASE]));
        let mut seed = 17;
        let mut expected = vec![BASE; N];
        let ops = (0..32_768)
            .map(|_| {
                let a = random(&mut seed) % N;
                let r = random(&mut seed) % (N - 1);
                let b = r + usize::from(r >= a);
                expected[a] += rounds as u64 * 3;
                expected[b] -= rounds as u64 * 3;
                (&team[a], &team[b])
            })
            .collect::<Vec<_>>();
        let keys = ops
            .iter()
            .map(|(a, b)| (a.as_ref(), b.as_ref()))
            .collect::<Vec<_>>();
        for _ in 0..rounds {
            owner_pairs(black_box(&mut w), black_box(&ops));
        }
        for _ in 0..rounds {
            borrowed_keys(black_box(&mut w), black_box(&keys));
        }
        let mut hp = w.indexed_mut::<Actor, request![&mut u64]>().head;
        let rows = keys
            .iter()
            .map(|&(a, b)| (hp.resolve(a), hp.resolve(b)))
            .collect::<Vec<_>>();
        for _ in 0..rounds {
            resolved_rows(black_box(&mut hp), black_box(&rows));
        }
        assert_eq!(hp.into_slice(), expected);
    });
}

#[inline(always)]
fn apply<'w>(w: &mut World<'w, Game>, groups: &[[&Owner<'w>; SIZE]]) {
    for &group in groups {
        for (i, item) in w
            .get_many_mut::<u64>(group)
            .unwrap()
            .into_iter()
            .enumerate()
        {
            *item += i as u64 + 1;
        }
    }
}

#[inline(never)]
fn ordered<'w>(w: &mut World<'w, Game>, groups: &[[&Owner<'w>; SIZE]]) {
    apply(w, groups);
}

#[inline(never)]
fn nearby<'w>(w: &mut World<'w, Game>, groups: &[[&Owner<'w>; SIZE]]) {
        apply(w, black_box(groups));
}

#[inline(never)]
fn scattered<'w>(w: &mut World<'w, Game>, groups: &[[&Owner<'w>; SIZE]]) {
    apply(black_box(w), groups);
}

fn groups(rounds: usize) {
    World::<Game>::run(|mut w| {
        let team = w.spawn_batch_from_iter((0..2048).map(|_| hlist![0u64]));
        let mut expected = vec![0; team.len()];
        let mut seed = 17;
        let mut requests = |width: usize| {
            (0..BATCHES)
                .map(|g| {
                    let mut pool: Vec<_> = (0..width).collect();
                    std::array::from_fn(|i| {
                        let row = if width == 0 {
                            g * 19 + 3 * i
                        } else {
                            let j = i + random(&mut seed) % (width - i);
                            pool.swap(i, j);
                            pool[i]
                        };
                        expected[row] += (i + 1) as u64 * rounds as u64;
                        &team[row]
                    })
                })
                .collect::<Vec<_>>()
        };
        let a = requests(0);
        let b = requests(4 * SIZE);
        let c = requests(team.len());
        for _ in 0..rounds {
            ordered(black_box(&mut w), black_box(&a));
            nearby(black_box(&mut w), black_box(&b));
            scattered(black_box(&mut w), black_box(&c));
        }
        assert!(
            w.query::<Actor, request![&u64]>()
                .map(|x| *x.head)
                .eq(expected)
        );
    });
}

#[inline(never)]
fn spawn_each<'w>(w: &mut World<'w, Game>, owners: &mut Vec<Owner<'w>>) {
    for i in 0..4096u64 {
        owners.push(w.spawn(hlist![i]));
    }
}

#[inline(never)]
fn destroy_each<'w>(w: &mut World<'w, Game>, owners: &mut Vec<Owner<'w>>) {
    for e in owners.drain(..) {
        w.destroy(e);
    }
}

#[inline(never)]
fn drop_owners(owners: &mut Vec<Owner<'_>>) {
    owners.clear();
}

#[inline(never)]
fn flush_queue(w: &mut World<'_, Game>) {
    assert_eq!(w.flush(), 4096);
}

fn lifecycle(rounds: usize) {
    World::<Game>::run(|mut w| {
                let retained = w.spawn(hlist![BASE]);
        let mut owners = Vec::with_capacity(4096);
        for _ in 0..rounds {
            spawn_each(&mut w, &mut owners);
            destroy_each(&mut w, &mut owners);
            spawn_each(&mut w, &mut owners);
            drop_owners(&mut owners);
            flush_queue(&mut w);
        }
        assert_eq!(w.destroy(retained).head, BASE);
        assert_eq!(w.query::<Actor, HNil>().count(), 0);
        assert_eq!(w.flush(), 0);
    });
}

fn main() {
    let mut args = std::env::args().skip(1);
    let name = args.next().unwrap_or_default();
    let rounds = args.next().map(|s| s.parse().unwrap());
    match name.as_str() {
        "pairs" => pairs(rounds.unwrap_or(16_384)),
        "groups" => groups(rounds.unwrap_or(100_000)),
        "lifecycle" => lifecycle(rounds.unwrap_or(50_000)),
        _ => panic!("expected pairs, groups or lifecycle, followed by an optional pass count"),
    }
}
