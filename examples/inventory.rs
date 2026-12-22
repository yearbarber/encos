use encos::prelude::*;

struct Item(&'static str);
struct Position(i32);
struct Slot(&'static str);

registry!(Game {
    OnGround: [Item, Position],
    InInventory: [Item],
    Equipped: [Slot, Item],
});

fn main() {
    World::<Game>::run(|mut world| {
        let sword = world.spawn(hlist![Item("sword"), Position(3)]);

        let (sword, position) = world.pluck::<Position>(sword);
        let item = world.get::<Item>(&sword);
        println!("picked up {} at {}", item.0, position.0);

        let sword = world.insert::<Equipped>(sword, Slot("main hand"));
        let hlist_pat![item, slot] = world.view::<request![&Item, &Slot]>(&sword);
        println!("equipped {} in {}", item.0, slot.0);

        let (sword, hlist_pat![slot]) =
            world.exchange::<OnGround, HList![Slot]>(sword, hlist![Position(8)]);

        let hlist_pat![item, position] = world.view::<request![&Item, &Position]>(&sword);
        println!("dropped {} from {} at {}", item.0, slot.0, position.0);
    });
}
