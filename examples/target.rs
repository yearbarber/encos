use encos::prelude::*;

struct Health(i32);
struct Shield;

registry!(Game = [Shield?, Health]);

fn main() {
    World::<Game>::run(|mut world| {
        let [mut alice, mut bob] = world.spawn_batch([hlist![Health(10)], hlist![Health(10)]]);
        let eve = world.spawn(hlist![Shield, Health(10)]);

        assert_ne!(alice, bob);
        assert_ne!(alice, eve);

        for target in [&alice, &bob] {
            match world.get_pair_mut::<Health>(&alice, target) {
                Pair::Same(me) => me.0 += 1,
                Pair::Distinct(me, them) => {
                    me.0 += 2;
                    them.0 -= 2;
                }
            }
        }

        let [a, b] = world.get_distinct_mut::<Health>([&mut alice, &mut bob]);
        assert_eq!((a.0, b.0), (13, 8));

        let Pair::Distinct(a, e) = world.get_pair_mut::<Health>(&alice, &eve) else {
            unreachable!("only eve has a shield");
        };
        assert_eq!((a.0, e.0), (13, 10));
    });
}
