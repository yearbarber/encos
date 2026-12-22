use encos::prelude::*;

struct Health(i32);
struct Shield;
registry!(Game = [Shield?, Health]);

fn main() {
    World::<Game>::run(|mut world| {
        let mut team = world.spawn_batch([hlist![Health(5)], hlist![Health(10)]]);
        let boss = world.spawn(hlist![Shield, Health(20)]);

        world.fetch_mut::<Health>(&boss).0 -= 1;
        let [alice, bob] = &mut team;
                let [a, b] = world.fetch_mut::<Health>((alice.reborrow(), &bob));
        a.0 += b.0;

        let [hero, enemy] = world.fetch_mut::<Health>((&alice, &boss));
        hero.0 += 1;
        enemy.0 -= 1;

        assert!(matches!(
            world.fetch_mut::<Health>((&bob, &bob)),
            Pair::Same(_)
        ));
        assert!(world.fetch_mut::<Health>([&bob, &bob]).is_err());

        let [a, b] = world.fetch_mut::<Health>(&team);
        assert_eq!((a.0, b.0), (16, 10));
        assert_eq!(world.get::<Health>(&boss).0, 18);

        let [mut alice, bob] = team;
        let [a, b] = world.fetch_mut::<Health>((&mut alice, &bob));
        a.0 -= 1;
        b.0 += 1;
        assert!(matches!(
            world.fetch_mut::<Health>((&alice, &bob)),
            Pair::Distinct(_, _)
        ));
    });
}
