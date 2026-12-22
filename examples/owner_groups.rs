use encos::prelude::*;

struct Health(i32);
struct Shield;

registry!(Game = [Shield?, Health]);

fn main() {
    World::<Game>::run(|mut world| {
        let team = world.spawn_batch([hlist![Health(5)], hlist![Health(10)]]);
        let boss = world.spawn(hlist![Shield, Health(20)]);

        let [hero, enemy] = world.get_cross_mut::<Health>(&team[0], &boss);
        hero.0 += 1;
        enemy.0 -= 1;

        let [a, b] = world.get_group_mut::<Health>(&team);
        a.0 += 2;
        b.0 -= 2;
        assert_eq!((a.0, b.0), (8, 8));
        assert_eq!(world.get::<Health>(&boss).0, 19);
    });
}
