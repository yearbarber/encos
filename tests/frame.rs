use encos::prelude::*;
use encos::request;

struct Clock {
    delta: i32,
}

struct Events<E> {
    current: Vec<E>,
    next: Vec<E>,
}

impl<E> Events<E> {
    fn new() -> Self {
        Self {
            current: vec![],
            next: vec![],
        }
    }
    fn send(&mut self, event: E) {
        self.next.push(event);
    }
    fn advance(&mut self) {
        self.current.clear();
        std::mem::swap(&mut self.current, &mut self.next);
    }
}

#[derive(Debug)]
struct Position {
    x: i32,
    revision: u64,
}

impl Position {
    fn set(&mut self, next: i32) {
        if self.x != next {
            self.revision = self.revision.checked_add(1).expect("revision overflow");
            self.x = next;
        }
    }
}

struct Speed(i32);
type Actor = HList![Position, Speed];
type Tables = HList![Actor];

fn movement(world: &mut World<'_, Tables>, clock: &Clock, events: &mut Events<i32>) {
    for hlist_pat![p, v] in world.query_mut::<Actor, request![&mut Position, &Speed]>() {
        let was_below = p.x < 15;
        p.set(p.x + v.0 * clock.delta);
        if was_below && p.x >= 15 {
            events.send(p.x);
        }
    }
}

#[test]
fn clock_changes_the_result_and_the_next_frame_delivers_the_event_once() {
    let clock = Clock { delta: 2 };
    let mut events = Events::new();
    World::<Tables>::run(|mut w| {
        let actor = w.spawn(hlist![Position { x: 10, revision: 0 }, Speed(3)]);
        w.run_system(|world| movement(world, &clock, &mut events));
        assert!(events.current.is_empty());
        assert_eq!(w.get::<Position>(&actor).revision, 1);
        events.advance();
        assert_eq!(events.current, [16]);
        w.run_system(|world| movement(world, &clock, &mut events));
        events.advance();
        assert!(events.current.is_empty());
        assert_eq!(w.get::<Position>(&actor).x, 22);
    });
}

#[test]
fn a_no_op_update_keeps_the_revision_and_a_swap_moves_it_with_the_row() {
    World::<Tables>::run(|mut w| {
        let first = w.spawn(hlist![Position { x: 3, revision: 0 }, Speed(1)]);
        let second = w.spawn(hlist![Position { x: 5, revision: 7 }, Speed(0)]);
        w.get_mut::<Position>(&second).set(5);
        w.destroy(first);
        assert_eq!(w.get::<Position>(&second).revision, 7);
        w.get_mut::<Position>(&second).set(6);
        assert_eq!(w.get::<Position>(&second).revision, 8);
    });
}

// A concrete list of changes that can be built while a query is active.
enum Command<'w> {
    Spawn(Actor),
    Remove(Entity<'w, frunk_core::indices::Here>),
}

fn commit<'w>(
    world: &mut World<'w, Tables>,
    commands: Vec<Command<'w>>,
) -> Vec<Entity<'w, frunk_core::indices::Here>> {
    let mut spawned = Vec::new();
    for command in commands {
        match command {
            Command::Spawn(row) => spawned.push(world.spawn(row)),
            Command::Remove(owner) => {
                world.destroy(owner);
            }
        }
    }
    spawned
}

#[test]
fn commands_run_after_iteration_and_return_new_owners() {
    World::<Tables>::run(|mut w| {
        let old = w.spawn(hlist![Position { x: 6, revision: 0 }, Speed(2)]);
        let mut commands = Vec::new();
        for hlist_pat![p] in w.query::<Actor, request![&Position]>() {
            commands.push(Command::Spawn(hlist![
                Position {
                    x: p.x + 1,
                    revision: 0
                },
                Speed(3)
            ]));
        }
        commands.push(Command::Remove(old));
        let spawned = commit(&mut w, commands);
        assert_eq!(w.flush(), 0);
        assert_eq!(w.query::<Actor, HNil>().count(), 1);
        assert_eq!(w.get::<Position>(&spawned[0]).x, 7);
        drop(spawned);
        assert_eq!(w.flush(), 1);
    });
}
