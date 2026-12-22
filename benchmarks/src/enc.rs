use super::*;
use encos::prelude::*;
type Moving = HList![Position, Velocity];
type Actor = HList![Health, Power];
type Motion = request![&mut Position, &Velocity];
type Hit = request![&mut Health];
type Game = HList![Moving, Actor];

pub(super) fn run(b: Bench) {
    World::<Game>::run(|mut w| match b.job {
        "move" => {
            let owners = w.spawn_batch_from_vec(
                (0..b.n)
                    .map(|i| {
                        let (p, v) = coords(i);
                        hlist![p, v]
                    })
                    .collect(),
            );
            b.measure(|| {
                let w = black_box(&mut w);
                match b.method {
                    "query" => {
                        for hlist_pat![p, v] in w.query_mut::<Moving, Motion>() {
                            advance(p, v)
                        }
                    }
                    "for_each" => w
                        .query_mut::<Moving, Motion>()
                        .for_each(|hlist_pat![p, v]| advance(p, v)),
                    "columns" => {
                        let (_, hlist_pat![q]) = w.columns_mut::<Moving, HList![Motion]>();
                        let hlist_pat![p, v] = q;
                        movement(p, v)
                    }
                    _ => unreachable!(),
                }
            });
            b.verify_pos(w.query::<Moving, request![&Position]>().map(|r| *r.head));
            drop(owners);
        }
        "transfer" | "all_pairs" => {
            let owners = w.spawn_batch_from_vec((0..b.n).map(|i| hlist![hp(i), Power]).collect());
            if b.job == "transfer" && matches!(b.method, "keys" | "pack_each_pass") {
                let refs = b.ops_for(|i| &owners[i]);
                let mut keys = b.ops_for(|i| owners[i].as_ref());
                b.measure(|| {
                    let w = black_box(&mut w);
                    if b.method == "pack_each_pass" {
                        keys.clear();
                        keys.extend(
                            black_box(&refs)
                                .iter()
                                .map(|(a, c)| (a.as_ref(), c.as_ref())),
                        );
                    }
                    for &(a, c) in black_box(&keys) {
                        if let Pair::Distinct(x, y) = w.get_pair_mut::<Health>(a, c) {
                            transfer(x, y)
                        }
                    }
                });
            } else if b.job == "transfer" && matches!(b.method, "cells" | "cells_each_pass") {
                let keys = b.ops_for(|i| owners[i].as_ref());
                let cells = w.indexed_mut::<Actor, Hit>().head.into_cells();
                let mut list = b.ops_for(|i| &cells[&owners[i]]);
                b.measure(|| {
                    if b.method == "cells_each_pass" {
                        list.clear();
                        list.extend(
                            black_box(&keys)
                                .iter()
                                .map(|&(a, c)| (&cells[a], &cells[c])),
                        );
                    }
                    for &(a, c) in black_box(&list) {
                        a.set(Health(a.get().0 + 1));
                        c.set(Health(c.get().0 - 1));
                    }
                });
            } else if b.job == "transfer"
                && matches!(b.method, "resolved" | "resolve_each_pass" | "resolved_seq")
            {
                let keys = b.ops_for(|i| owners[i].as_ref());
                let mut health = w.indexed_mut::<Actor, Hit>().head;
                let mut rows = b.ops_for(|i| health.resolve(&owners[i]));
                b.measure(|| {
                    let health = black_box(&mut health);
                    if b.method == "resolve_each_pass" {
                        rows.clear();
                        rows.extend(
                            black_box(&keys)
                                .iter()
                                .map(|&(a, c)| (health.resolve(a), health.resolve(c))),
                        );
                    }
                    if b.method == "resolved_seq" {
                        for &(a, c) in black_box(&rows) {
                            health[a].0 += 1;
                            health[c].0 -= 1;
                        }
                    } else {
                        for &(a, c) in black_box(&rows) {
                            if let Pair::Distinct(x, y) = health.get_pair_mut(a, c) {
                                transfer(x, y)
                            }
                        }
                    }
                });
            } else if b.job == "transfer" {
                let ops = b.ops_for(|i| &owners[i]);
                b.measure(|| {
                    let w = black_box(&mut w);
                    let ops = black_box(&ops);
                    match b.method {
                        "pair" => {
                            for &(a, c) in ops {
                                if let Pair::Distinct(x, y) = w.get_pair_mut::<Health>(a, c) {
                                    transfer(x, y)
                                }
                            }
                        }
                        "fetch" => {
                            for &(a, c) in ops {
                                if let Pair::Distinct(x, y) = w.fetch_mut::<Health>((a, c)) {
                                    transfer(x, y);
                                }
                            }
                        }
                        "indexed" => {
                            let hlist_pat![mut health] = w.indexed_mut::<Actor, Hit>();
                            for &(a, c) in ops {
                                health[a].0 += 1;
                                health[c].0 -= 1;
                            }
                        }
                        "seq" => {
                            for &(a, c) in ops {
                                w.get_mut::<Health>(a).0 += 1;
                                w.get_mut::<Health>(c).0 -= 1;
                            }
                        }
                        _ => unreachable!(),
                    }
                });
            } else {
                b.measure(|| {
                    let w = black_box(&mut w);
                    match b.method {
                        "columns" => {
                            let (_, hlist_pat![q]) = w.columns_mut::<Actor, HList![Hit]>();
                            pairs(q.head);
                        }
                        "for_each_pair" => {
                            let hlist_pat![mut health] = w.indexed_mut::<Actor, Hit>();
                            health.for_each_pair(exchange);
                        }
                        "lookup" => {
                            let es = black_box(&owners);
                            for (i, a) in es.iter().enumerate() {
                                for c in &es[i + 1..] {
                                    if let Pair::Distinct(x, y) = w.get_pair_mut::<Health>(a, c) {
                                        exchange(x, y)
                                    }
                                }
                            }
                        }
                        _ => unreachable!(),
                    }
                });
            }
            b.verify_hp(w.query::<Actor, request![&Health]>().map(|r| *r.head));
        }
        "churn" => {
            let row = |i| {
                let (p, v) = coords(i);
                hlist![p, v]
            };
            let mut team = w.spawn_batch_from_iter((0..b.n).map(row));
            let mut order: Vec<_> = (0..b.n).collect();
            let mut seed = b.seed;
            for i in (1..b.n).rev() {
                order.swap(i, random(&mut seed) % (i + 1));
            }
            let mut start = 0;
            b.measure(|| {
                let w = black_box(&mut w);
                let team = black_box(&mut team);
                for &i in black_box(&order[start..start + b.ops]) {
                    let old = std::mem::replace(&mut team[i], w.spawn(row(i)));
                    if b.method == "individual" {
                        w.destroy(old);
                    } else {
                        drop(old);
                    }
                }
                if b.method == "deferred" {
                    assert_eq!(w.flush(), b.ops);
                }
                start = (start + b.ops) % b.n;
            });
            assert_eq!(w.query::<Moving, HNil>().len(), b.n);
            assert_eq!(w.flush(), 0);
            for (i, e) in team.iter().enumerate() {
                let hlist_pat![p, v] = w.view::<request![&Position, &Velocity]>(e);
                assert_eq!((*p, *v), coords(i));
            }
        }
        "lifecycle" => {
            let mut ids = Vec::with_capacity(b.n);
            b.measure(|| {
                let w = black_box(&mut w);
                let row = |i| {
                    let (p, v) = coords(i);
                    hlist![p, v]
                };
                match b.method {
                    "array" => {
                        assert_eq!(b.n, 4096);
                        let batch = w.spawn_batch(std::array::from_fn::<_, 4096, _>(row));
                        black_box(&batch);
                        black_box(&*w);
                        for e in batch {
                            w.destroy(e);
                        }
                    }
                    "vec_batch" | "iter_batch" => {
                        let batch = if b.method == "iter_batch" {
                            w.spawn_batch_from_iter((0..b.n).map(row))
                        } else {
                            w.spawn_batch_from_vec((0..b.n).map(row).collect())
                        };
                        black_box(&batch);
                        black_box(&*w);
                        for e in batch {
                            w.destroy(e);
                        }
                    }
                    "individual" | "deferred" => {
                        for i in 0..b.n {
                            ids.push(w.spawn(row(i)));
                        }
                        black_box(&ids);
                        black_box(&*w);
                        if b.method == "individual" {
                            for e in ids.drain(..) {
                                w.destroy(e);
                            }
                        } else {
                            ids.clear();
                            assert_eq!(w.flush(), b.n);
                        }
                    }
                    _ => unreachable!(),
                }
            });
            assert_eq!(w.query::<Moving, HNil>().len(), 0);
            assert_eq!(w.flush(), 0);
        }
        _ => unreachable!(),
    });
}
