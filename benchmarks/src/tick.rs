use super::*;

pub const ACTIVE: usize = 49_152;
pub const HITS: usize = 4096;
pub const SPAWNS: usize = 256;

fn moving(i: usize) -> (Position, Velocity, Health) {
    let (p, v) = coords(i);
    (p, v, hp(i))
}
fn stationary(i: usize) -> (Position, Health) {
    (coords(i).0, hp(i))
}
fn hits<T>(b: Bench, id: impl FnMut(usize) -> T) -> Vec<(T, T)> {
    let mut ops = Bench { n: ACTIVE, ..b }.ops_for(id);
    ops.truncate(HITS);
    ops
}
fn verify(b: Bench, items: impl IntoIterator<Item = (Position, Health)>) {
    let mut expected: Vec<_> = (0..b.n).map(stationary).collect();
    for (i, (position, _)) in expected[..ACTIVE].iter_mut().enumerate() {
        let v = coords(i).1;
        for j in 0..3 {
            position.0[j] += b.passes() as f32 * v.0[j];
        }
    }
    for (i, j) in hits(b, |i| i) {
        expected[i].1.0 += b.passes() as u64;
        expected[j].1.0 -= b.passes() as u64;
    }
    let mut got = items.into_iter();
    for (i, want) in expected.into_iter().enumerate() {
        assert_eq!(got.next(), Some(want), "{b:?} at row {i}");
    }
    assert!(got.next().is_none());
}

fn encos_run(b: Bench) {
    use encos::prelude::*;
    registry!(Game {
        Moving: [Position, Velocity, Health],
        Still: [Position, Health]
    });
    World::<Game>::run(|mut w| {
        let active = w.spawn_batch_from_vec(
            (0..ACTIVE)
                .map(|i| {
                    let (p, v, h) = moving(i);
                    hlist![p, v, h]
                })
                .collect(),
        );
        let still = w.spawn_batch_from_vec(
            (ACTIVE..b.n)
                .map(|i| {
                    let (p, h) = stationary(i);
                    hlist![p, h]
                })
                .collect(),
        );
        let owners = hits(b, |i| &active[i]);
        let keys = hits(b, |i| active[i].as_ref());
        let mut temp = Vec::with_capacity(SPAWNS);
        b.measure(|| {
            let w = black_box(&mut w);
            w.flush();
            for_matching_mut!(w, Game, [&mut Position,&Velocity], with [], without [], |row|{
                let hlist_pat![p,v]=row;
                advance(p,v);
            });
            macro_rules! transfers {
                ($ops:expr) => {
                    for &(a, c) in black_box(&$ops) {
                        if let Pair::Distinct(x, y) = w.get_pair_mut::<Health>(a, c) {
                            transfer(x, y)
                        }
                    }
                };
            }
            match b.method {
                "standard" => transfers!(owners),
                "keys" => transfers!(keys),
                _ => unreachable!(),
            }
            for i in 0..SPAWNS {
                let (p, v, h) = moving(i);
                temp.push(w.spawn(hlist![p, v, h]));
            }
            black_box(&temp);
            black_box(&*w);
            for e in temp.drain(..) {
                w.destroy(e);
            }
        });
        type Check = request![&Position, &Health];
        verify(
            b,
            w.query::<Moving, Check>()
                .chain(w.query::<Still, Check>())
                .map(|row| (*row.head, *row.tail.head)),
        );
        drop(still);
    });
}

fn hecs_run(b: Bench) {
    use hecs::{PreparedQuery, World};
    let mut w = World::new();
    let active: Vec<_> = w.spawn_batch((0..ACTIVE).map(moving)).collect();
    w.spawn_batch((ACTIVE..b.n).map(stationary)).for_each(drop);
    let ops = hits(b, |i| active[i]);
    let mut pos = PreparedQuery::<(&mut Position, &Velocity)>::new();
    let mut health = PreparedQuery::<&mut Health>::new();
    let mut temp = Vec::with_capacity(SPAWNS);
    b.measure(|| {
        let w = black_box(&mut w);
        for (p, v) in pos.query_mut(w) {
            advance(p, v);
        }
        let mut h = health.view_mut(w);
        for &(a, c) in black_box(&ops) {
            if a != c {
                let [x, y] = h.get_disjoint_mut([a, c]);
                transfer(x.unwrap(), y.unwrap());
            }
        }
        for i in 0..SPAWNS {
            temp.push(w.spawn(moving(i)));
        }
        black_box(&temp);
        black_box(&*w);
        for e in temp.drain(..) {
            w.despawn(e).unwrap();
        }
    });
    verify(
        b,
        w.query_mut::<(&Position, &Health)>()
            .into_iter()
            .map(|(p, h)| (*p, *h)),
    );
}

fn shipyard_run(b: Bench) {
    use shipyard::{IntoIter, View, ViewMut, World};
    let mut w = World::new();
    let active: Vec<_> = w.bulk_add_entity((0..ACTIVE).map(moving)).collect();
    w.bulk_add_entity((ACTIVE..b.n).map(stationary))
        .for_each(drop);
    let ops = hits(b, |i| active[i]);
    let mut temp = Vec::with_capacity(SPAWNS);
    b.measure(|| {
        let w = black_box(&mut w);
        {
            let (mut p, v, mut h) = w
                .borrow::<(ViewMut<Position>, View<Velocity>, ViewMut<Health>)>()
                .unwrap();
            for (p, v) in (&mut p, &v).iter() {
                advance(p, v);
            }
            for &(a, c) in black_box(&ops) {
                if a != c {
                    h.apply_mut(a, c, transfer);
                }
            }
        }
        for i in 0..SPAWNS {
            temp.push(w.add_entity(moving(i)));
        }
        black_box(&temp);
        black_box(&*w);
        for e in temp.drain(..) {
            assert!(w.delete_entity(e));
        }
    });
    let (p, h) = w.borrow::<(View<Position>, View<Health>)>().unwrap();
    verify(b, (&p, &h).iter().map(|(p, h)| (*p, *h)));
}

fn bevy_run(b: Bench) {
    use bevy_ecs::prelude::World;
    let mut w = World::new();
    let active: Vec<_> = w.spawn_batch((0..ACTIVE).map(moving)).collect();
    w.spawn_batch((ACTIVE..b.n).map(stationary)).for_each(drop);
    let ops = hits(b, |i| active[i]);
    let mut pos = w.query::<(&mut Position, &Velocity)>();
    let mut health = w.query::<&mut Health>();
    let mut temp = Vec::with_capacity(SPAWNS);
    b.measure(|| {
        let w = black_box(&mut w);
        if b.method == "columns" {
            for (mut ps, vs) in pos.contiguous_iter_mut(w).unwrap() {
                movement(&mut ps, vs);
            }
        } else {
            for (mut p, v) in pos.iter_mut(w) {
                advance(&mut p, v);
            }
        }
        let mut h = health.query_mut(&mut *w);
        for &(a, c) in black_box(&ops) {
            if let Ok([mut x, mut y]) = h.get_many_mut([a, c]) {
                transfer(&mut x, &mut y);
            }
        }
        for i in 0..SPAWNS {
            temp.push(w.spawn(moving(i)).id());
        }
        black_box(&temp);
        black_box(&*w);
        for e in temp.drain(..) {
            assert!(w.despawn(e));
        }
        w.clear_trackers();
    });
    verify(
        b,
        w.query::<(&Position, &Health)>()
            .iter(&w)
            .map(|(p, h)| (*p, *h)),
    );
}

mod static_game {
    use super::*;
    use gecs::prelude::*;
    ecs_world! {
        ecs_archetype!(MovingUnit,dyn,Position,Velocity,Health);
        ecs_archetype!(StillUnit,dyn,Position,Health);
    }
    pub(super) fn run(b: Bench) {
        let mut w = EcsWorld::default();
        let active: Vec<_> = (0..ACTIVE)
            .map(|i| w.create::<MovingUnit>(moving(i)))
            .collect();
        for i in ACTIVE..b.n {
            w.create::<StillUnit>(stationary(i));
        }
        let ops = hits(b, |i| active[i]);
        let mut temp = Vec::with_capacity(SPAWNS);
        b.measure(|| {
            let w = black_box(&mut w);
            ecs_iter!(w, |p: &mut Position, v: &Velocity| {
                advance(p, v);
            });
            let t = w.archetype_mut::<MovingUnit>();
            for &(a, c) in black_box(&ops) {
                let i = t.resolve(a).unwrap();
                let j = t.resolve(c).unwrap();
                if let Ok([x, y]) = t.get_slice_mut::<Health>().get_disjoint_mut([i, j]) {
                    transfer(x, y);
                }
            }
            for i in 0..SPAWNS {
                temp.push(w.create::<MovingUnit>(moving(i)));
            }
            black_box(&temp);
            black_box(&*w);
            for e in temp.drain(..) {
                w.destroy(e).unwrap();
            }
        });
        let mut items = Vec::with_capacity(b.n);
        ecs_iter!(w, |p: &Position, h: &Health| {
            items.push((*p, *h));
        });
        verify(b, items);
    }
}

pub(super) fn run(b: Bench) {
    match b.engine {
        "encos" => encos_run(b),
        "bevy" => bevy_run(b),
        "shipyard" => shipyard_run(b),
        "gecs" => static_game::run(b),
        "hecs" => hecs_run(b),
        _ => unreachable!(),
    }
}
