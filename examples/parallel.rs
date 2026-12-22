use encos::prelude::*;

struct Position(i32);
struct Velocity(i32);
struct Distance(u32);

type Particle = HList![Position, Velocity, Distance];
type Game = HList![Particle];
type Movement = request![&mut Position, &Velocity];
type Travel = request![&mut Distance, &Velocity];

fn movement(hlist_pat![ps, vs]: HList![&mut [Position], &[Velocity]]) -> usize {
    for (p, v) in ps.iter_mut().zip(vs) {
        p.0 += v.0;
    }
    ps.len()
}

fn travel(hlist_pat![ds, vs]: HList![&mut [Distance], &[Velocity]]) {
    for (d, v) in ds.iter_mut().zip(vs) {
        d.0 += v.0.unsigned_abs();
    }
}

fn main() {
    World::<Game>::run(|mut world| {
        let particles = world.spawn_batch_from_iter(
            (-32768..32768).map(|v| hlist![Position(0), Velocity(v), Distance(0)]),
        );

                let hlist_pat![moved, ()] =
            world.run_parallel::<Particle, HList![Movement, Travel]>(hlist![movement, travel]);

                world.par_for_each_mut::<Particle, request![&mut Velocity]>(4096, |hlist_pat![v]| {
            v.0 /= 2;
        });

        world.par_chunks_mut::<Particle, Movement>(4096, |range, columns| {
            assert_eq!(range.len(), movement(columns));
        });

        let first = &particles[0];
        assert_eq!(world.get::<Position>(first).0, -49152);
        assert_eq!(world.get::<Distance>(first).0, 32768);
        println!("moved {moved} particles");
    });
}
