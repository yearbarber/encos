use encos::prelude::*;

struct Position(i32);
struct Velocity(i32);
struct Visible(bool);

type Actor = HList![Position, Velocity, Visible];
type Tables = HList![Actor];
type Movement = HList![Write<Position>, Read<Velocity>];
type Visibility = HList![Read<Position>, Write<Visible>];

fn movement(world: &mut World<'_, Tables>) {
    for hlist_pat![p, v] in world.query_mut::<Actor, Movement>() {
        p.0 += v.0;
    }
}
fn visibility(world: &mut World<'_, Tables>) {
    for hlist_pat![p, visible] in world.query_mut::<Actor, Visibility>() {
        visible.0 = p.0 >= 15;
    }
}

#[test]
fn the_next_system_sees_the_new_position() {
    World::<Tables>::run(|mut w| {
        let actor = w.spawn(hlist![Position(10), Velocity(3), Visible(false)]);
        let mut systems = hlist![movement, visibility];
        w.run_schedule(&mut systems);
        assert_eq!(w.get::<Position>(&actor).0, 13);
        assert!(!w.get::<Visible>(&actor).0);
        w.run_schedule(&mut systems);
        assert_eq!(w.get::<Position>(&actor).0, 16);
        assert!(w.get::<Visible>(&actor).0);
    });
}

#[test]
fn a_saved_system_can_keep_a_key_while_the_world_changes() {
    World::<Tables>::run(|mut w| {
        let [first, actor] =
            w.spawn_batch([0, 1].map(|x| hlist![Position(x), Velocity(0), Visible(true)]));
        let key = actor.as_ref();
        let mut step = 0;
        let accelerate = w.system(|w| {
            step += 1;
            w.get_mut::<Velocity>(key).0 += step;
        });
        let mut systems = hlist![accelerate, movement];
        w.run_schedule(&mut systems);
        assert_eq!(w.get::<Position>(key).0, 2);
        w.destroy(first);
        w.run_schedule(&mut systems);
        assert_eq!(w.get::<Position>(key).0, 5);
        assert_eq!(step, 2);
    });
}

#[test]
fn an_owner_discarded_in_system_one_disappears_before_system_two() {
    World::<Tables>::run(|mut w| {
        let mut doomed = Some(w.spawn(hlist![Position(0), Velocity(1), Visible(true)]));
        let release = |world: &mut World<'_, Tables>| {
            drop(doomed.take());
            assert_eq!(world.query::<Actor, HNil>().count(), 1);
        };
        let count =
            |world: &mut World<'_, Tables>| assert_eq!(world.query::<Actor, HNil>().count(), 0);
        w.run_schedule(&mut hlist![release, count]);
        assert_eq!(w.flush(), 0);
    });
}

#[test]
fn a_returned_owner_survives_and_a_temporary_one_expires() {
    World::<Tables>::run(|mut w| {
        let e = w.run_system(|w| w.spawn(hlist![Position(1), Velocity(2), Visible(true)]));
        w.run_system(|w| {
            let _temp = w.spawn(hlist![Position(3), Velocity(4), Visible(true)]);
        });
        w.run_system(movement);
        assert_eq!(w.get::<Position>(&e).0, 3);
        assert_eq!(w.query::<Actor, HNil>().count(), 1);
        drop(e);
        assert_eq!(w.flush(), 1);
    });
}

#[test]
fn an_empty_schedule_runs_no_system_and_empty_tables_are_valid() {
    World::<Tables>::run(|mut w| {
        w.run_schedule(&mut HNil);
        w.run_schedule(&mut hlist![movement, visibility]);
        assert_eq!(w.query::<Actor, HNil>().count(), 0);
    });
}
