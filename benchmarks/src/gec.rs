use super::*;
use gecs::prelude::*;
ecs_world! {
    ecs_archetype!(Moving,dyn,Position,Velocity);
    ecs_archetype!(Actor,dyn,Health,Power);
}
pub(super) fn run(b: Bench) {
    let mut w = EcsWorld::default();
    match b.job {
        "move" => {
            for i in 0..b.n {
                w.create::<Moving>(coords(i));
            }
            b.measure(|| {
                let w = black_box(&mut w);
                if b.method == "iter" {
                    ecs_iter!(w, |p: &mut Position, v: &Velocity| {
                        advance(p, v);
                    });
                } else {
                    let slices = w.archetype_mut::<Moving>().get_all_slices_mut();
                    movement(slices.position, slices.velocity);
                }
            });
            b.verify_pos(
                w.archetype_mut::<Moving>()
                    .get_slice::<Position>()
                    .iter()
                    .copied(),
            );
        }
        "transfer" | "all_pairs" => {
            let owners: Vec<_> = (0..b.n)
                .map(|i| w.create::<Actor>((hp(i), Power)))
                .collect();
            if b.job == "transfer" {
                let ops = b.ops_for(|i| owners[i]);
                b.measure(|| {
                    let tab = black_box(&mut w).archetype_mut::<Actor>();
                    let ops = black_box(&ops);
                    match b.method {
                        "pair" => {
                            for &(a, c) in ops {
                                let i = tab.resolve(a).unwrap();
                                let j = tab.resolve(c).unwrap();
                                if let Ok([x, y]) =
                                    tab.get_slice_mut::<Health>().get_disjoint_mut([i, j])
                                {
                                    transfer(x, y)
                                }
                            }
                        }
                        "view" => {
                            for &(a, c) in ops {
                                tab.get_view_mut(a).unwrap().health.0 += 1;
                                tab.get_view_mut(c).unwrap().health.0 -= 1;
                            }
                        }
                        "seq" => {
                            for &(a, c) in ops {
                                let i = tab.resolve(a).unwrap();
                                tab.get_slice_mut::<Health>()[i].0 += 1;
                                let j = tab.resolve(c).unwrap();
                                tab.get_slice_mut::<Health>()[j].0 -= 1;
                            }
                        }
                        _ => unreachable!(),
                    }
                });
            } else {
                b.measure(|| {
                    pairs(
                        black_box(&mut w)
                            .archetype_mut::<Actor>()
                            .get_slice_mut::<Health>(),
                    )
                });
            }
            b.verify_hp(
                w.archetype_mut::<Actor>()
                    .get_slice::<Health>()
                    .iter()
                    .copied(),
            );
        }
        "lifecycle" => {
            let mut ids = Vec::with_capacity(b.n);
            b.measure(|| {
                let w = black_box(&mut w);
                for i in 0..b.n {
                    ids.push(w.create::<Moving>(coords(i)));
                }
                black_box(&ids);
                black_box(&*w);
                for e in ids.drain(..) {
                    w.destroy(e).unwrap();
                }
            });
            assert_eq!(w.archetype::<Moving>().len(), 0);
        }
        _ => unreachable!(),
    }
}
