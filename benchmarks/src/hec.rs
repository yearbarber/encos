use super::*;
use hecs::{PreparedQuery, World};
pub(super) fn run(b: Bench) {
    let mut w = World::new();
    match b.job {
        "move" => {
            w.spawn_batch((0..b.n).map(coords)).for_each(drop);
            let mut q = PreparedQuery::<(&mut Position, &Velocity)>::new();
            b.measure(|| {
                let w = black_box(&mut w);
                match b.method {
                    "query" => {
                        for (p, v) in w.query_mut::<(&mut Position, &Velocity)>() {
                            advance(p, v)
                        }
                    }
                    "prepared" => {
                        for (p, v) in q.query_mut(w) {
                            advance(p, v)
                        }
                    }
                    "columns" => {
                        for arch in w.archetypes() {
                            if let (Some(mut p), Some(v)) =
                                (arch.get::<&mut Position>(), arch.get::<&Velocity>())
                            {
                                movement(&mut p, &v);
                            }
                        }
                    }
                    _ => unreachable!(),
                }
            });
            b.verify_pos(w.query_mut::<&Position>().into_iter().copied());
        }
        "transfer" | "all_pairs" => {
            let owners: Vec<_> = w.spawn_batch((0..b.n).map(|i| (hp(i), Power))).collect();
            if b.job == "transfer" {
                let ops = b.ops_for(|i| owners[i]);
                let mut q = PreparedQuery::<&mut Health>::new();
                b.measure(|| {
                    let mut h = q.view_mut(black_box(&mut w));
                    let ops = black_box(&ops);
                    match b.method {
                        "pair" => {
                            for &(a, c) in ops {
                                if a != c {
                                    let [x, y] = h.get_disjoint_mut([a, c]);
                                    transfer(x.unwrap(), y.unwrap());
                                }
                            }
                        }
                        "seq" => {
                            for &(a, c) in ops {
                                h.get_mut(a).unwrap().0 += 1;
                                h.get_mut(c).unwrap().0 -= 1;
                            }
                        }
                        _ => unreachable!(),
                    }
                });
            } else {
                b.measure(|| {
                    for table in black_box(&mut w).archetypes() {
                        if let Some(mut data) = table.get::<&mut Health>() {
                            pairs(&mut data)
                        }
                    }
                });
            }
            b.verify_hp(w.query_mut::<&Health>().into_iter().copied());
        }
        "lifecycle" => {
            let mut ids = Vec::with_capacity(b.n);
            b.measure(|| {
                let w = black_box(&mut w);
                if b.method == "batch" {
                    ids.extend(w.spawn_batch((0..b.n).map(coords)));
                } else {
                    for i in 0..b.n {
                        ids.push(w.spawn(coords(i)));
                    }
                }
                black_box(&ids);
                black_box(&*w);
                for e in ids.drain(..) {
                    w.despawn(e).unwrap();
                }
            });
            assert_eq!(w.len(), 0);
        }
        _ => unreachable!(),
    }
}
