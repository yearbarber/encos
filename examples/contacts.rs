use encos::prelude::*;

struct Point(i32, i32);
struct Contacts(u32);
type Particle = HList![Point, Contacts];
type Game = HList![Particle];
const RANGE: i32 = 8;

fn main() {
    World::<Game>::run(|mut world| {
        let points = [(6, 8), (0, 0), (20, 12), (3, 4), (20, 20)];
        let particles = world.spawn_batch_from_iter(
            points
                .into_iter()
                .map(|(x, y)| hlist![Point(x, y), Contacts(0)]),
        );

        let hlist_pat![points, mut contacts] =
            world.indexed_mut::<Particle, request![&Point, &mut Contacts]>();

                let mut order: Vec<_> = particles.iter().map(|p| points.resolve(p)).collect();
        order.sort_unstable_by_key(|&row| points[row].0);

        for (i, &a) in order.iter().enumerate() {
            for &b in &order[i + 1..] {
                let dx = points[b].0 - points[a].0;
                if dx > RANGE {
                                        break;
                }

                let dy = points[b].1 - points[a].1;
                if dx * dx + dy * dy <= RANGE * RANGE {
                    contacts[a].0 += 1;
                    contacts[b].0 += 1;
                }
            }
        }

        let counts: Vec<_> = particles
            .iter()
            .map(|p| world.get::<Contacts>(p).0)
            .collect();
        assert_eq!(counts, [1, 1, 1, 2, 1]);
        println!("contacts per particle = {counts:?}");
    });
}
