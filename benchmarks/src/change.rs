use super::*;
fn check(sum: f32, n: usize) {
    assert_eq!(sum, (0..n).map(|i| coords(i).1.0[0]).sum::<f32>());
}
fn encos_run(b: Bench) {
    use encos::prelude::*;
    type Moving = HList![Position, Velocity];
    type Still = HList![Position];
    World::<HList![Moving, Still]>::run(|mut w| {
        let mut idle = w.spawn_batch_from_vec((0..b.n).map(|i| hlist![coords(i).0]).collect());
        let mut moving = Vec::with_capacity(b.n);
        let mut sum = 0.0;
        b.measure(|| {
            let w = black_box(&mut w);
            for (i, owner) in idle.drain(..).enumerate() {
                moving.push(w.insert::<Moving>(owner, coords(i).1));
            }
            black_box(&*w);
            sum = 0.0;
            for owner in moving.drain(..) {
                let (owner, v) = w.pluck::<Velocity>(owner);
                idle.push(owner);
                sum += v.0[0];
            }
            black_box(sum);
        });
        check(sum, b.n);
        assert_eq!(w.query::<Moving, HNil>().len(), 0);
        assert_eq!(idle.len(), b.n);
        for (i, e) in idle.iter().enumerate() {
            assert_eq!(*w.get::<Position>(e), coords(i).0);
        }
    });
}
fn hecs_run(b: Bench) {
    let mut w = hecs::World::new();
    let ids: Vec<_> = w.spawn_batch((0..b.n).map(|i| (coords(i).0,))).collect();
    let mut sum = 0.0;
    b.measure(|| {
        let w = black_box(&mut w);
        for (i, &e) in ids.iter().enumerate() {
            w.insert_one(e, coords(i).1).unwrap();
        }
        black_box(&*w);
        sum = 0.0;
        for &e in &ids {
            sum += w.remove_one::<Velocity>(e).unwrap().0[0];
        }
        black_box(sum);
    });
    check(sum, b.n);
    assert_eq!(w.query_mut::<&Velocity>().into_iter().count(), 0);
    for (i, &e) in ids.iter().enumerate() {
        assert_eq!(*w.get::<&Position>(e).unwrap(), coords(i).0);
    }
}
fn bevy_run(b: Bench) {
    let mut w = bevy_ecs::prelude::World::new();
    let ids: Vec<_> = w.spawn_batch((0..b.n).map(|i| coords(i).0)).collect();
    let mut sum = 0.0;
    b.measure(|| {
        let w = black_box(&mut w);
        for (i, &e) in ids.iter().enumerate() {
            w.entity_mut(e).insert(coords(i).1);
        }
        black_box(&*w);
        sum = 0.0;
        for &e in &ids {
            sum += w.entity_mut(e).take::<Velocity>().unwrap().0[0];
        }
        black_box(sum);
        w.clear_trackers();
    });
    check(sum, b.n);
    assert_eq!(w.query::<&Velocity>().iter(&w).count(), 0);
    for (i, &e) in ids.iter().enumerate() {
        assert_eq!(*w.get::<Position>(e).unwrap(), coords(i).0);
    }
}
fn shipyard_run(b: Bench) {
    use shipyard::{View, World};
    let mut w = World::new();
    let ids: Vec<_> = w
        .bulk_add_entity((0..b.n).map(|i| (coords(i).0,)))
        .collect();
        w.add_component(ids[0], (coords(0).1,));
    w.remove::<(Velocity,)>(ids[0]);
    let mut sum = 0.0;
    b.measure(|| {
        let w = black_box(&mut w);
        for (i, &e) in ids.iter().enumerate() {
            w.add_component(e, (coords(i).1,));
        }
        black_box(&*w);
        sum = 0.0;
        for &e in &ids {
            sum += w.remove::<(Velocity,)>(e).0.unwrap().0[0];
        }
        black_box(sum);
    });
    check(sum, b.n);
    let (p, v) = w.borrow::<(View<Position>, View<Velocity>)>().unwrap();
    assert!(v.is_empty());
    for (i, &e) in ids.iter().enumerate() {
        assert_eq!(p[e], coords(i).0);
    }
}
pub(super) fn run(b: Bench) {
    match b.engine {
        "encos" => encos_run(b),
        "bevy" => bevy_run(b),
        "hecs" => hecs_run(b),
        "shipyard" => shipyard_run(b),
        _ => unreachable!(),
    }
}
