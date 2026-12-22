use encos::prelude::*;

#[derive(Clone, Copy)]
struct Health(i32);

type Player = HList![Health];
type Game = HList![Player];

fn main() {
    World::<Game>::run(|mut world| {
        let [gone, alice, bob] = world.spawn_batch([0, 10, 20].map(|hp| hlist![Health(hp)]));
        let a = alice.as_ref();
        let b = bob.as_ref();
        let targets = [(a, b), (a, a), (b, a)];

                drop(gone);
        assert_eq!(world.flush(), 1);
        assert_eq!(world.get::<Health>(b).0, 20);

        for (source, target) in targets {
            match world.get_pair_mut::<Health>(source, target) {
                Pair::Same(me) => me.0 += 1,
                Pair::Distinct(me, them) => {
                    me.0 += 2;
                    them.0 -= 2;
                }
            }
        }

                for (id, hlist_pat![hp]) in world.query::<Player, request![&Health]>().with_ids() {
            let name = if id == a { "alice" } else { "bob" };
            println!("{name} has {} health", hp.0);
        }

                let health = world
            .indexed_mut::<Player, request![&mut Health]>()
            .head
            .into_cells();
        let hits = [b, a, b].map(|id| &health[id]);
        for hp in hits {
            hp.set(Health(hp.get().0 - 1));
        }

        assert_eq!(world.destroy(alice).head.0, 10);
        assert_eq!(world.destroy(bob).head.0, 18);
    });
}
