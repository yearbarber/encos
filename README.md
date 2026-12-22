## encos
encos is a statically checked ecs.

an archetype is a list of component types. you define the archetypes your world can have and rust figures out which one an entity belongs to.

```toml
[dependencies]
encos = { git = "https://github.com/yearbarber/encos.git" }
```

### how does it work?

```rust
use encos::prelude::*;

struct Position(i32);
struct Velocity(i32);

registry!(Game {
    Moving: [Velocity, Position],
    Still: [Position],
});

type Movement = request![&mut Position, &Velocity];

fn movement(world: &mut World<'_, Game>) {
    for hlist_pat![position, velocity] in world.query_mut::<Moving, Movement>() {
        position.0 += velocity.0;
    }
}

fn main() {
    World::<Game>::run(|mut world| {
        let ball = world.spawn(hlist![Velocity(3), Position(2)]);
        world.run_system(movement);

        let (ball, _) = world.pluck::<Velocity>(ball);
        world.run_system(movement);

        let position: &Position = world.get(&ball);
        println!("{}", position.0);
    });
}
```

this prints `5`. the first call to `movement` moves the ball from `2` to `5`. plucking `Velocity` moves it from `Moving` to `Still`, so the second call skips it.

notice how `Moving` has `Velocity` first but `Movement` asks for `Position` first. you spawn in the order you declared the components in, but you can borrow them in any order.

`hlist!` puts the components together and `hlist_pat!` takes them apart.

### what does encos check at compile time?

an entity's type tells rust which world and archetype it belongs to.

to try these, keep the line that spawns `ball` above and replace the rest of the closure with one snippet at a time. each one should fail to compile.

**spawning an archetype you didn't declare**

```rust,compile_fail
let _other = world.spawn(hlist![Position(2), Velocity(3)]);
```

`Game` has `[Velocity, Position]` and `[Position]`. the components are in the wrong order for `Moving`.

**getting a component you just removed**

```rust,compile_fail
let (ball, _) = world.pluck::<Velocity>(ball);
let velocity = world.get::<Velocity>(&ball);
```

`pluck` gives you back an entity of a different type. this `ball` belongs to `Still`, which only has `Position`. if you see `Selector<Vec<Velocity>, _>` in the error, that's rust looking for the missing `Velocity` column.

**removing a component you actually have**

```rust,compile_fail
let (ball, _) = world.pluck::<Position>(ball);
```

the ball has a `Position`, so why does this fail? removing it would leave `[Velocity]`. there's nowhere to put that entity unless you add an archetype for it to `Game`.

**reading and writing the same component through two views**

```rust,compile_fail
type Inspect = request![&Position];
let _ = world.views_mut::<HList![Movement, Inspect]>(&ball);
```

`Movement` wants `&mut Position` while `Inspect` wants `&Position`. change `Inspect` to `request![&Velocity]` and it compiles. both views can read `Velocity`.

**using an entity in another world**

```rust,compile_fail
World::<Game>::run(|other| {
    let _ = other.get::<Position>(&ball);
});
```

both worlds use `Game`, but each call to `World::run` gives its entities a distinct lifetime. `ball` belongs to the outer world.

**keeping a reference across a flush**

```rust,compile_fail
let position = world.get::<Position>(&ball);
world.flush();
println!("{}", position.0);
```

`flush` can move rows around, so it needs to borrow `world` mutably. the `println!` keeps the shared borrow alive across that call. move it before the flush and it compiles.

**checking how many archetypes a query matches**

```rust,compile_fail
const _: () = assert!(matching_count!(Game, [&Velocity], with [], without []) == 2);
```

only `Moving` has `Velocity`. this assertion fails at compile time whether you've spawned zero balls or a thousand. you can leave it out if you don't care how many archetypes match.

**using a key after destroying its owner**

```rust,compile_fail
let key = ball.as_ref();
let copy = key;
world.destroy(ball);
println!("{}", world.get::<Position>(copy).0);
```

copying the key keeps `ball` borrowed. move the `println!` above `destroy` and it works. the same rule applies to `drop`, `pluck`, `insert` and `exchange`.

**keeping a row after the table can change**

```rust,compile_fail
let row = world.indexed_mut::<Moving, Movement>().head.resolve(&ball);
world.flush();
let mut positions = world.indexed_mut::<Moving, Movement>().head;
positions[row].0 += 1;
```

`flush` could move another entity into that row. rust keeps the table borrowed until your last use of `row`.

**what's still checked at runtime?**

`world.get_many_mut::<Position>([&ball, &ball])` compiles. the types tell encos that both arguments refer to entities with a `Position`. it checks whether the rows are distinct at runtime and returns `Err` here because you passed the same entity twice.

### are these the same entity?

`a == b` compares two live owners. two worlds can't compare their entities, and two different archetypes can each have a slot `0`. encos only needs to compare slots when both owners belong to the same archetype.

if you know you're targeting yourself, just use `world.get_mut(&a)` or `world.views_mut(&a)`. if the target comes from somewhere else, you can handle both cases in one call.

```rust
use encos::prelude::*;

struct Health(i32);
struct Shield;

registry!(Game = [Shield?, Health]);

fn main() {
    World::<Game>::run(|mut world| {
        let [mut a, mut b] = world.spawn_batch([hlist![Health(10)], hlist![Health(10)]]);
        let c = world.spawn(hlist![Shield, Health(10)]);

        assert_ne!(a, b);
        assert_ne!(a, c);

        for target in [&a, &b] {
            match world.get_pair_mut::<Health>(&a, target) {
                Pair::Same(me) => me.0 += 1,
                Pair::Distinct(me, them) => {
                    me.0 += 2;
                    them.0 -= 2;
                }
            }
        }

        let [x, y] = world.get_distinct_mut::<Health>([&mut a, &mut b]);
        assert_eq!((x.0, y.0), (13, 8));
    });
}
```

`get_pair_mut` also works with `&a` and `&c`. rust knows these must be different because only `c` has a shield.

`get_distinct_mut` takes an array of exclusive borrows of owners from one archetype. try replacing `&mut b` with `&mut a`. rust rejects the second borrow. the slice still checks that the rows don't overlap.

### when do i use an EntityRef?

if you already have `&ball`, just pass it to `world.get`. if you're building a list of targets you'll use a few times, try `ball.as_ref()`.

```rust
let key = ball.as_ref();
world.flush();
world.get_mut::<Position>(key).0 += 1;
assert_eq!(world.get::<Position>(&ball).0, 3);
```

this goes right after spawning `ball` in the first example. `key` is an `EntityRef`. it copies one number, the slot, and keeps `ball` borrowed. it doesn't point back to the owner and dropping a copy doesn't queue anything.

`&Entity` and `EntityRef` both take up one word here. the difference is what you have to read to get to the component.

| input | how encos gets to the component |
|---|---|
| `&Entity` | read the slot from the owner, look up the row, index the column |
| `EntityRef` | look up the row, index the column |
| `RowIndex` | index the column |

the world and archetype are part of the type in all three cases. you don't have to pass them again.

### what's the difference between a slot and a row?

the slot is the number the entity keeps. the row is where its components are right now.

say we spawn three balls and destroy the first one. encos fills the hole with the last ball.

| action | row 0 | row 1 | row 2 |
|---|---|---|---|
| spawn three balls | first, slot 0 | second, slot 1 | third, slot 2 |
| destroy the first ball | third, slot 2 | second, slot 1 | empty |
| spawn another ball | third, slot 2 | second, slot 1 | fourth, slot 0 |

if you kept a key to the third ball, it still says `2`. `id_to_row[2]` now gives you `0`. the next ball you spawn gets slot `0` and goes into row `2`.

`row_to_id` goes the other way. the first `len` entries give you the slot for each live row. the rest are the slots we can reuse. we don't need a separate list of free slots.

### how long can i keep a key?

| what you have | what it keeps borrowed | what you can do with it |
|---|---|---|
| `ball` | nothing in the table | own the entity, move it to another table or destroy it |
| `ball.as_ref()` | `ball` | copy it, put it in a list or use it after unrelated rows move |
| the `EntityRef` from `query.with_ids()` | the query's borrow of the world | compare it with a key or call `id.matches(&ball)` |
| `positions.resolve(key)` | the current table layout | reuse the same `RowIndex` across the columns you borrowed together |

```rust
let hlist_pat![mut positions, velocities] = world.indexed_mut::<Moving, Movement>();
let row = positions.resolve(&ball);
positions[row].0 += velocities[row].0;
```

`resolve` does the slot lookup once. this is useful if you're going to touch the same rows over and over. for a single pass over the whole table, use `query_mut`.

you can also pass a key straight from an iterator. `world.get::<Position>(key)` works whether `key` is an `EntityRef`, a reference to one or a reference to an owner.

### what does fetch_mut give me?

using the players from the health example, rust can tell quite a bit from what you pass in.

| pass this to `world.fetch_mut::<Health>` | you get | why |
|---|---|---|
| `&a` or `a.as_ref()` | `&mut Health` | one target |
| `(&a, &b)` | `Pair<&mut Health>` | two shared borrows of the same type can refer to the same player |
| `(a.as_ref(), b.as_ref())` | `Pair<&mut Health>` | keys can be copied |
| `(&a, &c)` | `[&mut Health; 2]` | the players belong to different tables |
| `(&mut a, &b)` or `(&a, &mut b)` | `[&mut Health; 2]` | one owner is borrowed exclusively |
| `[&a, &b]` | `Result<[&mut Health; 2], _>` | you asked for two separate references |
| `&team` where `team` is an array of owners | `[&mut Health; N]` | the same owner can't be in the array twice |

an exclusive borrow of a copied key wouldn't prove anything. you need the actual owner for that.

rust picks the return type at compile time. two different tables have separate columns, so there's no reason to compare their row numbers. inside one column, safe slice access still checks bounds and makes sure the mutable references don't overlap.

if all you're doing is hitting a few targets one at a time, `health.into_cells()` lets you keep a list of `&Cell<Health>`. the same player can show up as often as you like. [keys](examples/keys.rs) shows both ways of handling repeated targets.

### what if i already have `&mut Entity`?

say you borrowed two balls from an array. `a` and `b` are already mutable references.

```rust
let mut balls = world.spawn_batch([1, 2].map(|x| hlist![Velocity(0), Position(x)]));
let [a, b] = &mut balls;

let [x, y] = world.fetch_mut::<Position>((a.reborrow(), &b));
x.0 += y.0;
assert_eq!(world.get::<Position>(&a).0, 3);

let [x, y] = world.get_distinct_mut::<Position>([a, b]);
y.0 += x.0;
assert_eq!(world.get::<Position>(&b).0, 5);
```

`fetch_mut` takes its argument by value. passing `(a, b)` directly would move both references. `a.reborrow()` gives the call a fresh exclusive borrow, just like `&mut *a`. it still proves the two balls are different. `&b` works for a shared borrow, even if you're going to change the component. the component belongs to the world.

if you have two mutable owner references from the same table, `get_distinct_mut([a, b])` already asks for mutable references. rust reborrows both automatically. for a list of targets you can reuse, keep `a.as_ref()` and `b.as_ref()` instead.

### do i have to look up every pair?

- just spawned a team? `spawn_with_mut::<Health>` gives you the owners and the part of the health column you just filled.
- one player against everyone else? `health.focus(&player)` gives you their health and an iterator over everyone else's. it looks up the player once.
- everyone against everyone? `health.for_each_pair` visits each unordered pair once. with three players it visits `(a, b)`, `(a, c)` and `(b, c)`.
- a team against a boss in another table? `world.across_mut::<Health>(hlist![&team, &boss])` borrows both tables. group the targets from each table together so rust can split the borrow.

[indexed](examples/indexed.rs) shows all four. `focus` and `for_each_pair` visit rows in storage order. removing a player can change that order.

### can i generate all the archetypes?

```rust
use encos::prelude::*;

struct Velocity;
struct Position;

registry_all!(All, [Velocity, Position]);
registry!(Game = [Velocity?, Position]);

const _: () = assert!(matching_count!(All, [], with [], without []) == 4);
const _: () = assert!(matching_count!(Game, [], with [], without []) == 2);
```

`All` gets `[]`, `[Velocity]`, `[Position]` and `[Velocity, Position]`. there's only one ordering of each combination. use `spawn_nil()` for the empty one.

in `Game`, `Velocity` is optional and `Position` is required. that leaves `[Position]` and `[Velocity, Position]`. plucking `Position` still fails to compile in `Game`. it works in `All`.

these macros generate the registry. you can name any table you use often with `type Moving = HList![Velocity, Position];`.

each optional component doubles the number of tables. even empty tables have columns and a queue. seven optional components already make 128 tables. for a larger set, pass `, large` after the list and raise the recursion limit in your crate. if only a few combinations make sense, list those tables directly.

### what happens when i drop an entity?

`world.spawn` gives you ownership of the entity. dropping it queues it for removal. you can still query it until the next `world.flush()`.

this is why `let _slime = world.spawn(...)` keeps the slime around and `let _ = world.spawn(...)` drops it right away.

`world.run_system` flushes before running the system. `world.run_schedule` does this before each system in the schedule.

if you want the components back immediately, use `world.destroy(entity)`.

`flush` returns immediately when all the queues are empty. otherwise it stops once it's emptied the last pending queue. if you dropped every owner in a table and none of its components need a destructor, encos can clear the whole table at once. if a component panics on drop, the remaining ids stay queued.

spawning from an iterator works too. if the iterator knows how many rows it'll give you, encos can reserve space for the whole batch up front.

```rust
let balls = world.spawn_batch_from_iter((0..1000).map(|x| hlist![Velocity(3), Position(x)]));
drop(balls);
assert_eq!(world.flush(), 1000);
```

### can a system remember a specific entity?

yes. say we want to speed up just the ball from the first example before each movement.

```rust
let key = ball.as_ref();
let accelerate = world.system(|w| {
    w.get_mut::<Velocity>(key).0 += 1;
});
let mut tick = hlist![accelerate, movement];

world.run_schedule(&mut tick);
world.run_schedule(&mut tick);
assert_eq!(world.get::<Position>(key).0, 11);
```

`world.system` returns the closure you gave it. it tells rust which world `w` is so the key works inside the closure. it doesn't run anything or keep the world borrowed. the key still borrows `ball`, so you can't destroy it and run `tick` again.

### can i run systems in parallel?

enable the `parallel` feature to use rayon. the default build only needs `frunk_core`.

you can also use [scoped threads](examples/columns.rs) with the default build. borrow the columns first, then send the slices to the workers. the world and its owners stay on the calling thread.

```sh
cargo run --release --features parallel --example parallel
```

there are two ways to split the work.

- split one view by row with `par_for_each_mut`. use `par_chunks_mut` if you want the slices and their range in the table. both work like `query_mut` and leave pending drops alone.
- split a table by column with `run_parallel`. each system gets its own view as slices. encos flushes once before the group, waits for all the systems and returns their results in the order you asked for them.

```rust
world.par_for_each_mut::<Moving, Movement>(4096, |hlist_pat![p, v]| {
    p.0 += v.0;
});
```

`4096` is the minimum number of rows to keep together when splitting. if there aren't enough for two chunks, the whole thing runs on the calling thread. an empty table never calls the closure.

two systems can read `Velocity` while one writes `Position` and the other writes `Distance`. if either tries to write `Velocity` too, it won't compile. only the selected slices and the work you send to other threads need to be safe to send. an unrelated `Rc` in the same table is fine.

### can i await a system?

yes. use `World::run_async` when you want to keep the world alive across an `.await`. here's a function you can add to the first example.

```rust
async fn play(next_speed: impl Future<Output = i32>) -> i32 {
    World::<Game>::run_async(async move |mut world| {
        let ball = world.spawn(hlist![Velocity(0), Position(2)]);
        let key = ball.as_ref();

        world.run_system(async |w| {
            let speed = next_speed.await;
            w.get_mut::<Velocity>(key).0 = speed;
        }).await;

        world.run_system(movement);
        world.get::<Position>(&ball).0
    }).await
}
```

`play(std::future::ready(3)).await` gives you `5`. you can also pass an async function directly, like `world.run_system(load).await`. `world.run_schedule_async(&mut systems).await` runs an hlist of async systems in order, flushing before each system.

use `world.async_system(async |w| { ... })` to save an async closure that uses a key. [async_systems](examples/async_systems.rs) does this to heal the player that just took a hit.

`run_system` flushes when you call it. an async schedule starts on its first poll. a pending system can keep the world borrowed until it finishes or you drop it. cancelling releases that borrow and skips the rest of the schedule. changes already made stay in the world and dropped owners get queued as usual.

encos doesn't start an executor. the world future is local (`!Send`), so await it on the thread running your game. no feature flag is needed. if the game should keep running while you wait for a file or a packet, do that work outside the system and apply its result when it's ready. for splitting up work on the cpu, use the parallel queries above.

### how fast is it?

[one tick](benchmarks/src/tick.rs) moves 49,152 of 65,536 entities, transfers health 4,096 times, then spawns and destroys 256 temporary entities. the list of targets is ready before the timer starts.

| one tick on one thread | release | thin lto, one codegen unit |
|---|---:|---:|
| encos with `EntityRef` | 49.9 µs | 51.4 µs |
| encos with `&Entity` | 57.0 µs | 58.2 µs |
| gecs 0.3.0 | 59.7 µs | 60.0 µs |
| hecs 0.11.4, prepared | 71.4 µs | 71.0 µs |
| bevy_ecs 0.20.1, contiguous | 110.0 µs | 94.2 µs |
| bevy_ecs 0.20.1, ordinary query | 136.1 µs | 120.5 µs |
| shipyard 0.11.5 | 249.7 µs | 250.8 µs |

these are medians from 11 runs on an i3-12100 with rust 1.96.0 on linux. the libraries do different work for things like change tracking and entity validation. this is one small simulation on a warm world. your game can spend most of its time somewhere else.

**does copying the slot actually help?**

here's the time per transfer over 32,768 random pairs of distinct players in release. a single nanosecond per transfer adds up to a millisecond if you do a million of them.

| how you get the two players | 512 players | 65,536 players |
|---|---:|---:|
| `&Entity` | 1.24 ns | 6.88 ns |
| `EntityRef`, built once | 0.94 ns | 3.34 ns |
| make the keys from owner references every pass | 1.47 ns | 5.56 ns |
| resolve the keys into rows every pass | 1.35 ns | 3.72 ns |
| reuse the resolved rows | 0.66 ns | 1.69 ns |

on the small table, building a list of keys just to use it once took longer than using the owners directly. on the larger table, reusing the keys saved about 0.12 ms per pass. those keys stay valid across flushes while their owners are borrowed.

if you need every pair, `for_each_pair` skips the lookups entirely. if you only need nearby pairs, try [sorting by position](examples/contacts.rs). on 4,096 scattered points, checking every pair took 3.99 ms. sorting and stopping when the next point was out of range took 0.24 ms. if all the points are in the same spot you'll still visit every pair.

does it help to split a query across threads? here's how long it took to add velocity to position for every row. each job had at least 4,096 rows.

| rows | `query_mut` | `par_for_each_mut`, 2 workers | `par_for_each_mut`, 4 workers |
|---:|---:|---:|---:|
| 8,192 | 1.87 µs | 4.43 µs | 5.68 µs |
| 65,536 | 27.65 µs | 12.08 µs | 12.91 µs |
| 262,144 | 139.63 µs | 75.25 µs | 38.41 µs |

at 8,192 rows there's so little work that the cost of handing it to another thread is bigger than the savings.

[more results, how to reproduce them and how to read the flamegraphs](benchmarks/README.md) · [pairs](benchmarks/results/pairs.svg) · [groups](benchmarks/results/groups.svg) · [dropping entities](benchmarks/results/lifecycle.svg)

### examples

```sh
cargo run --example movement
```

- [movement](examples/movement.rs) runs the example above.
- [target](examples/target.rs) handles a player targeting themselves or another player.
- [entities](examples/entities.rs) drops one player, destroys another and finds the one that's left.
- [inventory](examples/inventory.rs) picks up a sword, equips it and drops it somewhere else.
- [views](examples/views.rs) borrows `Health` and `Mana` mutably while both views read `Regen`.
- [matching](examples/matching.rs) applies poison to every matching archetype, accounting for resistance and immunity.
- [columns](examples/columns.rs) updates two columns on separate threads while both read `Velocity`.
- [fetch](examples/fetch.rs) lets rust pick the result type from the targets.
- [owner_groups](examples/owner_groups.rs) borrows a whole group of owners at once.
- [indexed](examples/indexed.rs) picks a pivot, visits every pair and borrows from two tables.
- [keys](examples/keys.rs) keeps a list of targets while a different player gets removed.
- [contacts](examples/contacts.rs) sorts rows by position to skip pairs that are too far apart.
- [parallel](examples/parallel.rs) splits work by column and by row. run it with `--features parallel`.
- [async_systems](examples/async_systems.rs) waits for a hit and runs an async schedule. both polls are shown so you can see where the game pauses.

### running the tests

```sh
cargo test --all-targets
cargo test --all-targets --features parallel
python3 benchmarks/run.py --quick
```

[compile.rs](tests/compile.rs) builds small programs against the public api. it checks that the good ones compile and the bad ones fail for the expected reason. the last command runs the [benchmark workloads](benchmarks/README.md) and checks their answers without saving timings.
