use super::*;
use bevy_ecs::prelude::{DetectChangesMut, World};
pub(super) fn run(b: Bench) {
    let mut w = World::new();
    match b.job {
        "move" => {
            w.spawn_batch((0..b.n).map(coords)).for_each(drop);
            let mut q = w.query::<(&mut Position, &Velocity)>();
            b.measure(|| {
                let w = black_box(&mut w);
                match b.method {
                    "for_each" => q.iter_mut(w).for_each(|(mut p, v)| advance(&mut p, v)),
                    "query" => {
                        for (mut p, v) in q.iter_mut(w) {
                            advance(&mut p, v)
                        }
                    }
                    "columns" => {
                        for (mut ps, vs) in q.contiguous_iter_mut(w).unwrap() {
                            movement(&mut ps, vs)
                        }
                    }
                    "untracked" => {
                        for (mut ps, vs) in q.contiguous_iter_mut(w).unwrap() {
                            movement(ps.bypass_change_detection(), vs)
                        }
                    }
                    _ => unreachable!(),
                }
            });
            b.verify_pos(w.query::<&Position>().iter(&w).copied());
        }
        "transfer" | "all_pairs" => {
            let owners: Vec<_> = w.spawn_batch((0..b.n).map(|i| (hp(i), Power))).collect();
            let mut q = w.query::<&mut Health>();
            if b.job == "transfer" {
                let ops = b.ops_for(|i| owners[i]);
                b.measure(|| {
                    let mut h = q.query_mut(black_box(&mut w));
                    let ops = black_box(&ops);
                    match b.method {
                        "pair" => {
                            for &(a, c) in ops {
                                if let Ok([mut x, mut y]) = h.get_many_mut([a, c]) {
                                    transfer(&mut x, &mut y);
                                }
                            }
                        }
                        "pair_untracked" => {
                            for &(a, c) in ops {
                                if let Ok([mut x, mut y]) = h.get_many_mut([a, c]) {
                                    transfer(
                                        x.bypass_change_detection(),
                                        y.bypass_change_detection(),
                                    );
                                }
                            }
                        }
                        "seq" => {
                            for &(a, c) in ops {
                                h.get_mut(a).unwrap().0 += 1;
                                h.get_mut(c).unwrap().0 -= 1;
                            }
                        }
                        "seq_untracked" => {
                            for &(a, c) in ops {
                                h.get_mut(a).unwrap().bypass_change_detection().0 += 1;
                                h.get_mut(c).unwrap().bypass_change_detection().0 -= 1;
                            }
                        }
                        _ => unreachable!(),
                    }
                });
            } else {
                b.measure(|| {
                    let w = black_box(&mut w);
                    match b.method {
                        "combinations" => {
                            let mut iter = q.iter_combinations_mut::<2>(w);
                            while let Some([mut a, mut c]) = iter.fetch_next() {
                                exchange(&mut a, &mut c)
                            }
                        }
                        "columns" => {
                            for mut h in q.contiguous_iter_mut(w).unwrap() {
                                pairs(&mut h)
                            }
                        }
                        "untracked" => {
                            for mut h in q.contiguous_iter_mut(w).unwrap() {
                                pairs(h.bypass_change_detection())
                            }
                        }
                        _ => unreachable!(),
                    }
                });
            }
            b.verify_hp(w.query::<&Health>().iter(&w).copied());
        }
        "lifecycle" => {
            let mut ids = Vec::with_capacity(b.n);
            let initial_count = w.entities().count_spawned();
            b.measure(|| {
                let w = black_box(&mut w);
                if b.method == "batch" {
                    ids.extend(w.spawn_batch((0..b.n).map(coords)));
                } else {
                    for i in 0..b.n {
                        ids.push(w.spawn(coords(i)).id());
                    }
                }
                black_box(&ids);
                black_box(&*w);
                for e in ids.drain(..) {
                    assert!(w.despawn(e));
                }
                w.clear_trackers();
            });
            assert_eq!(w.entities().count_spawned(), initial_count);
            assert_eq!(w.query::<&Position>().iter(&w).count(), 0);
        }
        _ => unreachable!(),
    }
}
