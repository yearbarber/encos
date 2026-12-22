use super::*;
use shipyard::{IntoIter, View, ViewMut, World};
pub(super) fn run(b: Bench) {
    let mut w = World::new();
    match b.job {
        "move" => {
            w.bulk_add_entity((0..b.n).map(coords)).for_each(drop);
            b.measure(|| {
                let (mut ps, vs) = black_box(&mut w)
                    .borrow::<(ViewMut<Position>, View<Velocity>)>()
                    .unwrap();
                for (p, v) in (&mut ps, &vs).iter() {
                    advance(p, v);
                }
            });
            b.verify_pos(
                w.borrow::<View<Position>>()
                    .unwrap()
                    .as_slice()
                    .iter()
                    .copied(),
            );
        }
        "transfer" | "all_pairs" => {
            let owners: Vec<_> = w
                .bulk_add_entity((0..b.n).map(|i| (hp(i), Power)))
                .collect();
            if b.job == "transfer" {
                let ops = b.ops_for(|i| owners[i]);
                b.measure(|| {
                    let mut h = black_box(&mut w).borrow::<ViewMut<Health>>().unwrap();
                    let ops = black_box(&ops);
                    match b.method {
                        "seq" => {
                            for &(a, c) in ops {
                                h[a].0 += 1;
                                h[c].0 -= 1;
                            }
                        }
                        "pair" => {
                            for &(a, c) in ops {
                                if a != c {
                                    h.apply_mut(a, c, transfer);
                                }
                            }
                        }
                        _ => unreachable!(),
                    }
                });
            } else {
                b.measure(|| {
                    let mut h = black_box(&mut w).borrow::<ViewMut<Health>>().unwrap();
                    match b.method {
                        "refs" => {
                            let mut items: Vec<_> = (&mut h).iter().collect();
                            pairs_refs(&mut items);
                        }
                        "apply" => {
                            let owners = black_box(&owners);
                            for (i, &a) in owners.iter().enumerate() {
                                for &c in &owners[i + 1..] {
                                    h.apply_mut(a, c, exchange);
                                }
                            }
                        }
                        _ => unreachable!(),
                    }
                });
            }
            b.verify_hp(
                w.borrow::<View<Health>>()
                    .unwrap()
                    .as_slice()
                    .iter()
                    .copied(),
            );
        }
        "lifecycle" => {
            let mut ids = Vec::with_capacity(b.n);
            b.measure(|| {
                let w = black_box(&mut w);
                if b.method == "batch" {
                    ids.extend(w.bulk_add_entity((0..b.n).map(coords)));
                } else {
                    for i in 0..b.n {
                        ids.push(w.add_entity(coords(i)));
                    }
                }
                black_box(&ids);
                black_box(&*w);
                for e in ids.drain(..) {
                    assert!(w.delete_entity(e));
                }
            });
            assert!(w.borrow::<View<Position>>().unwrap().is_empty());
        }
        _ => unreachable!(),
    }
}
