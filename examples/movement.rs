use encos::prelude::*;

struct Position(i32);
struct Velocity(i32);

registry!(Game {
    Moving: [Velocity, Position],
    Still: [Position],
});

type Movement = request![&mut Position, &Velocity];

fn movement(world: &mut World<'_, Game>) {
    for hlist_pat![position, velocity] in world.query_mut::<Moving, Movement>() {
        position.0 += velocity.0;
    }
}

fn main() {
    World::<Game>::run(|mut world| {
        let ball = world.spawn(hlist![Velocity(3), Position(2)]);
        world.run_system(movement);

        let (ball, _) = world.pluck::<Velocity>(ball);
        world.run_system(movement);

        let position: &Position = world.get(&ball);
        println!("{}", position.0);
    });
}
