use encos::prelude::*;

struct Name(&'static str);

type Player = HList![Name];
type Game = HList![Player];

fn main() {
    World::<Game>::run(|mut world| {
        let [alice, bob, eve] = world.spawn_batch([
            hlist![Name("alice")],
            hlist![Name("bob")],
            hlist![Name("eve")],
        ]);

        let hlist_pat![name] = world.destroy(alice);
        println!("{} left", name.0);

        drop(bob);

        println!("before flush = {}", world.query::<Player, HNil>().len());
        world.flush();
        println!("after flush = {}", world.query::<Player, HNil>().len());

        for (id, hlist_pat![name]) in world.query::<Player, request![&Name]>().with_ids() {
            assert!(id.matches(&eve));
            println!("{} is still here", name.0);
        }
    });
}
