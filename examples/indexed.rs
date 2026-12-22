use encos::prelude::*;

#[derive(Clone, Copy)]
struct Health(i32);
struct Power(i32);
struct Shield;

registry!(Game = [Shield?, Health, Power]);
type Actor = HList![Health, Power];
type Combat = request![&Power, &mut Health];

fn main() {
    World::<Game>::run(|mut world| {
        let (team, [first, second]) = world
            .spawn_with_mut::<Health>([hlist![Health(10), Power(3)], hlist![Health(10), Power(2)]]);
        first.0 += 10;
        second.0 += 5;
        let boss = world.spawn(hlist![Shield, Health(50), Power(8)]);

        let [alice, bob] = &team;
        let hlist_pat![power, mut health] = world.indexed_mut::<Actor, Combat>();
        for target in [alice, bob] {
            health[target].0 -= power[alice].0;
        }

        let (me, others) = health.focus(bob);
        for other in others {
            me.0 += 1;
            other.0 -= 1;
        }

        let [x, y] = health.cells([alice, alice]);
        x.set(Health(x.get().0 + 2));
        assert_eq!(y.get().0, 18);

        health.for_each_pair(|a, b| {
            a.0 -= 1;
            b.0 += 1;
        });

        let hlist_pat![[a, b], enemy] = world.across_mut::<Health>(hlist![&team, &boss]);
        assert_eq!((a.0, b.0, enemy.0), (17, 14, 50));
    });
}
