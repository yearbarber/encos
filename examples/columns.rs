use encos::prelude::*;
use std::thread;

struct Position(i32);
struct Velocity(i32);
struct Distance(u32);

type Particle = HList![Position, Velocity, Distance];
type Game = HList![Particle];

type Movement = request![&mut Position, &Velocity];
type Travel = request![&mut Distance, &Velocity];

fn main() {
    World::<Game>::run(|mut world| {
        let rows = (-512..512)
            .map(|v| hlist![Position(0), Velocity(v), Distance(0)])
            .collect();

        let particles = world.spawn_batch_from_vec(rows);
        let (len, hlist_pat![movement, travel]) =
            world.columns_mut::<Particle, HList![Movement, Travel]>();

        let hlist_pat![positions, velocities] = movement;
        let hlist_pat![distances, speeds] = travel;

        thread::scope(|scope| {
            scope.spawn(move || {
                for (position, velocity) in positions.iter_mut().zip(velocities) {
                    position.0 += velocity.0;
                }
            });

            scope.spawn(move || {
                for (distance, velocity) in distances.iter_mut().zip(speeds) {
                    distance.0 += velocity.0.unsigned_abs();
                }
            });
        });

        let hlist_pat![position, distance] =
            world.view::<request![&Position, &Distance]>(&particles[0]);

        println!("updated {} particles", len);
        println!("position = {}, distance = {}", position.0, distance.0);
    });
}
