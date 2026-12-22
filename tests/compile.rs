use std::{fs, path::Path, process::Command};

const SETUP: &str = r#"
#![allow(unused)]
use encos::world::Pluck;
use encos::{access::{Read, Write}, world::{WorldViews, with_world}};
use frunk_core::{HList, hlist};

struct X(i32);
struct Y;
struct Missing;
type Tables = HList![HList![X, Y], HList![X]];
type Reader = HList![Read<X>];
type Writer = HList![Write<X>];

fn main() {
    let _ = with_world::<Tables, _, _>(|mut world| {
        let e = world.spawn(hlist![X(1), Y]);
"#;

#[test]
fn invalid_programs_fail_for_the_expected_reason() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let (name, features) = if cfg!(feature = "parallel") {
        ("encos-ui-parallel", r#"["parallel"]"#)
    } else {
        ("encos-ui", "[]")
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let bins = dir.join("src/bin");
    fs::create_dir_all(&bins).unwrap();
    let manifest = format!(
        r#"[workspace]
[package]
name = "encos-ui"
version = "0.0.0"
edition = "2024"

[dependencies]
encos = {{ path = {root:?}, features = {features} }}
frunk_core = "0.5"
"#
    );
    fs::write(dir.join("Cargo.toml"), manifest).unwrap();
    fs::copy(root.join("Cargo.lock"), dir.join("Cargo.lock")).unwrap();

    let check = |name: &str, body: &str, expected: &str| {
        let program = format!("{SETUP}\n{body}\n    }});\n}}\n");
        fs::write(bins.join(format!("{name}.rs")), &program).unwrap();
        let output = Command::new(env!("CARGO"))
            .current_dir(&dir)
            .args([
                "check",
                "--offline",
                "--quiet",
                "--color=never",
                "--message-format=short",
            ])
            .args(["--target-dir", "target", "--bin", name])
            .output()
            .expect("run cargo check for public API tests");
        let errors = String::from_utf8_lossy(&output.stderr);
        if expected.is_empty() {
            assert!(output.status.success(), "control failed\n{errors}");
        } else {
            assert!(
                !output.status.success()
                    && errors
                        .lines()
                        .any(|line| line.contains(&format!("{name}.rs:"))
                            && line.contains("error")
                            && line.contains(expected)),
                "{name} should fail with {expected}\n{program}\n{errors}"
            );
            if name == "custom_get" {
                assert!(
                    errors.contains("Custom") && errors.contains("Index"),
                    "{errors}"
                );
            }
        }
    };

    check(
        "control",
        r#"
        use encos::world::Components;
        use frunk_core::indices::Here;
        let _: &mut X = Components::<HList![X, Y], _, Here>::get_mut(&mut world, &e);
        let _ = world.view::<Reader>(&e);
        let _ = world.view_mut::<Writer>(&e);
        let _ = world.views_mut::<HList![Reader, Reader]>(&e);
        let (next, _): (_, Y) = world.pluck(e);
        let _ = world.destroy(next);
    "#,
        "",
    );

    check(
        "two_writers",
        "let _ = world.views_mut::<HList![Writer, Writer]>(&e);",
        "E0277",
    );
    check(
        "reader_writer",
        "let _ = world.views_mut::<HList![Reader, Writer]>(&e);",
        "E0277",
    );
    check(
        "writer_reader",
        "let _ = world.views_mut::<HList![Writer, Reader]>(&e);",
        "E0277",
    );
    check(
        "same_view",
        "let _ = world.view_mut::<HList![Read<X>, Write<X>]>(&e);",
        "E0277",
    );
    check(
        "distant_conflict",
        "let _ = world.views_mut::<HList![Reader, HList![Write<Y>], Writer]>(&e);",
        "E0277",
    );
    check(
        "immutable_writer",
        "let _ = world.view::<Writer>(&e);",
        "E0277",
    );
    check(
        "missing_component",
        "let _ = world.view::<HList![Read<Missing>]>(&e);",
        "E0277",
    );
    check(
        "missing_table",
        "let _ = world.spawn(hlist![Missing]);",
        "E0277",
    );
    check(
        "missing_destination",
        "let (_, _): (_, X) = world.pluck(e);",
        "E0277",
    );
    check(
        "double_destroy",
        "let _ = world.destroy(e); let _ = world.destroy(e);",
        "E0382",
    );
    check(
        "old_owner",
        "let (next, _): (_, Y) = world.pluck(e); let _ = world.destroy(e);",
        "E0382",
    );
    check("clone_owner", "let _ = e.clone();", "E0599");
    check(
        "foreign_world",
        "with_world::<Tables, _, _>(|mut other| { other.destroy(e); });",
        "E0521",
    );
    check("escape", "return e;", "lifetime may not live long enough");
    check(
        "write_shared",
        "world.view::<Reader>(&e).head.0 += 1;",
        "E0594",
    );
    check(
        "remove_borrowed",
        "let x = world.view::<Reader>(&e); world.destroy(e); let _n = x.head.0;",
        "E0502",
    );
    check(
        "spawn_borrowed",
        "let x = world.view_mut::<Writer>(&e); let _ = world.spawn(hlist![X(2)]); x.head.0 += 1;",
        "E0499",
    );
    check("private_store", "let _ = world.store;", "E0616");
    check(
        "foreign_access",
        r#"
        struct External;
        impl encos::access::Access for External {
            type Column = ();
            type Item = ();
            type Writes<T> = T;
            fn borrow(_: (), _: usize) {}
        }
    "#,
        "E0277",
    );
    check(
        "foreign_view",
        r#"
        struct External;
        impl encos::view::View for External {
            type Cols = ();
            type Items = ();
            type Writes = ();
            fn borrow(_: (), _: usize) {}
        }
    "#,
        "E0277",
    );
    check(
        "foreign_schema",
        r#"
        struct External;
        impl encos::schema::Schema for External {
            type Cols = HList![];
            fn push(_: &mut Self::Cols, _: Self) {}
            fn clear(_: &mut Self::Cols) {}
            fn try_reserve(_: &mut Self::Cols, _: usize) -> Result<(), std::collections::TryReserveError> { Ok(()) }
            fn swap_remove(_: &mut Self::Cols, _: usize) -> Self { External }
        }
    "#,
        "E0277",
    );
    check(
        "foreign_registry",
        r#"
        struct External;
        impl encos::archlist::ArchList for External {
            type Store = ();
            type Destroy<'d> = ();
            type Links<'d> = ();
            fn queues(_: &std::cell::Cell<usize>) -> () {}
            fn links<'w,'d:'w>(_: &'w ()) -> () {}
            fn flush(_: &mut Self::Store, _: &Self::Links<'_>) -> usize { 0 }
        }
    "#,
        "E0277",
    );
    check(
        "flush_during_view",
        "let x = world.view::<Reader>(&e); world.flush(); let _n = x.head.0;",
        "E0502",
    );

    check(
        "custom_get",
        r#"
        struct Custom;
        impl frunk_core::hlist::Selector<Vec<X>, Custom> for HList![Vec<X>, Vec<Y>] {
            fn get(&self) -> &Vec<X> { &self.head }
            fn get_mut(&mut self) -> &mut Vec<X> { &mut self.head }
        }
        {
            use encos::world::Components;
            let _: &mut X = Components::<HList![X, Y], _, Custom>::get_mut(&mut world, &e);
        }
    "#,
        "E0277",
    );
    check(
        "custom_writes",
        r#"
        use frunk_core::{hlist::Sculptor, indices::Here};
        struct Custom;
        type Both<'a> = HList![&'a mut Vec<X>, &'a mut Vec<Y>];
        type Chosen<'a> = HList![&'a mut Vec<X>];
        impl<'a> Sculptor<Chosen<'a>, Custom> for Both<'a> {
            type Remainder = HList![&'a mut Vec<Y>];
            fn sculpt(self) -> (Chosen<'a>, Self::Remainder) {
                (hlist![self.head], self.tail)
            }
        }
        type Proof = HList![(Custom, HList![Here])];
        let _ = <_ as WorldViews<'_, HList![X,Y], Here, _, Proof>>::view_mut::<Writer>(&mut world, &e);
    "#,
        "E0277",
    );
    check(
        "custom_reorder",
        r#"
        use frunk_core::{hlist::Sculptor, indices::Here};
        struct Custom;
        type Both<'a> = HList![&'a mut Vec<X>, &'a Vec<Y>];
        type Chosen<'a> = HList![&'a mut Vec<X>];
        impl<'a> Sculptor<Chosen<'a>, Custom> for Both<'a> {
            type Remainder = HList![&'a Vec<Y>];
            fn sculpt(self) -> (Chosen<'a>, Self::Remainder) {
                (hlist![self.head], self.tail)
            }
        }
        type Proof = HList![(HList![Here], Custom)];
        let _ = <_ as WorldViews<'_, HList![X,Y], Here, _, Proof>>::view_mut::<Writer>(&mut world, &e);
    "#,
        "E0277",
    );
    check(
        "custom_read",
        r#"
        use frunk_core::{hlist::Sculptor, indices::Here};
        struct Custom;
        type Both<'a> = HList![&'a Vec<X>, &'a Vec<Y>];
        type Chosen<'a> = HList![&'a Vec<X>];
        impl<'a> Sculptor<Chosen<'a>, Custom> for Both<'a> {
            type Remainder = HList![&'a Vec<Y>];
            fn sculpt(self) -> (Chosen<'a>, Self::Remainder) {
                (hlist![self.head], self.tail)
            }
        }
        let _ = <_ as WorldViews<'_, HList![X,Y], Here, _, Custom>>::view::<Reader>(&world, &e);
    "#,
        "E0277",
    );

    check(
        "query_borrow",
        "use encos::world::Query; let mut q = world.query_mut::<HList![X,Y], Writer>(); world.destroy(e); let _ = q.next();",
        "E0499",
    );
    check(
        "query_flush",
        "use encos::world::Query; let mut q = world.query::<HList![X,Y], Reader>(); world.flush(); let _ = q.next();",
        "E0502",
    );
    check(
        "query_writer",
        "use encos::world::Query; let _ = world.query::<HList![X,Y], Writer>();",
        "E0277",
    );
    check(
        "query_duplicate",
        "use encos::world::Query; let _ = world.query_mut::<HList![X,Y], HList![Write<X>, Write<X>]>();",
        "E0277",
    );

    check(
        "escaped_id",
        "use encos::world::Query; let id = world.query::<HList![X,Y], Reader>().with_ids().next().unwrap().0; world.flush(); let _ = id.matches(&e);",
        "E0502",
    );
    check(
        "destroy_borrowed_id",
        "use encos::world::Query; let id = world.query::<HList![X,Y], Reader>().with_ids().next().unwrap().0; world.destroy(id);",
        "E0308",
    );

    check(
        "duplicate_visit",
        "type Actor=HList![X,Y]; type Alias=Actor; encos::for_tables_mut!(world, [Actor,Alias], Writer, |row| {});",
        "E0119",
    );
    check(
        "bad_request",
        "type Bad=encos::request![X];",
        "expected &Component",
    );

    check(
        "twice_in_registry",
        "encos::registry!(Game { T:[X], U:[X] });",
        "E0119",
    );
    check(
        "twice_in_table",
        "encos::registry!(Game { T:[X,X] });",
        "E0119",
    );

    check(
        "lost_component",
        "use encos::world::Exchange; let _ = world.exchange::<HList![X], HList![]>(e, hlist![]);",
        "E0271",
    );
    check(
        "duplicate_insert",
        "use encos::world::Insert; let _ = world.insert::<HList![X,Y]>(e,X(0));",
        "E0283",
    );

    check(
        "custom_pluck_here",
        r#"
        use frunk_core::{hlist::Plucker, indices::Here};
        struct Absent;
        impl Plucker<Absent,Here> for HList![X,Y] {
            type Remainder=HList![X];
            fn pluck(self) -> (Absent, Self::Remainder) { (Absent,hlist![self.head]) }
        }
        let _ = world.pluck::<Absent>(e);
    "#,
        "E0277",
    );
    check(
        "custom_exchange_here",
        r#"
        use frunk_core::{hlist::Plucker, indices::Here};
        use encos::world::Exchange;
        struct Absent;
        impl Plucker<Absent,Here> for HList![X,Y] {
            type Remainder=HList![X];
            fn pluck(self) -> (Absent, Self::Remainder) { (Absent,hlist![self.head]) }
        }
        let _ = world.exchange::<HList![X],HList![Absent]>(e,hlist![]);
    "#,
        "E0277",
    );

    check(
        "wrong_registry",
        r#"
        encos::registry!(Partial { One:[X] });
        encos::for_matching_mut!(world,Partial,[&X],with [],without [],|_r|{});
    "#,
        "E0308",
    );
    check(
        "misspelled",
        r#"
        encos::registry!(Game { Pair:[X,Y], One:[X] });
        encos::for_matching_mut!(world,Game,[&Typo],with [],without [],|_r|{});
    "#,
        "E0425",
    );
    check(
        "impossible_requirement",
        r#"
        encos::registry!(Game { Pair:[X,Y], One:[X] });
        const _: () = assert!(encos::matching_count!(Game,[&Missing],with [], without []) > 0);
    "#,
        "E0080",
    );
    check(
        "column_conflict",
        r#"
        use encos::world::Columns;
        let _=world.columns_mut::<HList![X,Y], HList![Reader,Writer]>();
    "#,
        "E0277",
    );
    check(
        "no_resizing_columns",
        r#"
        use encos::world::Columns;
        let (_, cols)=world.columns_mut::<HList![X,Y], HList![Writer]>();
        cols.head.head.clear();
    "#,
        "E0599",
    );

    check(
        "positive_relations",
        r#"
        use encos::prelude::*;
        let mut a = e;
        let mut b = world.spawn(hlist![X(2), Y]);
        let c = world.spawn(hlist![X(3)]);
        let _ = a == b;
        let _ = a == c;
        let _ = world.get_pair_mut::<X>(&a, &b);
        let _ = world.get_pair_mut::<X>(&a, &c);
        let _ = world.get_distinct_mut::<X>([&mut a, &mut b]);
    "#,
        "",
    );
    check(
        "positive_combinations",
        r#"
        encos::registry_all!(Set, [X, Y]);
        encos::registry!(Required = [X, Y?]);
        const _: () = assert!(encos::matching_count!(Set, [], with [], without []) == 4);
        const _: () = assert!(encos::matching_count!(Required, [], with [], without []) == 2);
        encos::world::World::<Set>::run(|mut w| {
            let a = w.spawn(hlist![X(1), Y]);
            let (b, _) = w.pluck::<X>(a);
            w.destroy(b);
        });
    "#,
        "",
    );
    check(
        "cross_world_comparison",
        r#"
        with_world::<Tables, _, _>(|mut other| {
            let b = other.spawn(hlist![X(1), Y]);
            let _ = e == b;
        });
    "#,
        "E0521",
    );
    check(
        "cross_world_pair",
        r#"
        use encos::world::Pairs;
        with_world::<Tables, _, _>(|mut other| {
            let b = other.spawn(hlist![X(1), Y]);
            let _ = world.get_pair_mut::<X>(&e, &b);
        });
    "#,
        "E0521",
    );
    check(
        "duplicate_exclusive",
        r#"
        use encos::world::Many;
        let mut a = e;
        let _ = world.get_distinct_mut::<X>([&mut a, &mut a]);
    "#,
        "E0499",
    );
    check(
        "pair_missing_left",
        r#"
        use encos::world::Pairs;
        let b = world.spawn(hlist![X(2)]);
        let _ = world.get_pair_mut::<Y>(&b, &e);
    "#,
        "E0277",
    );
    check(
        "pair_missing_right",
        r#"
        use encos::world::Pairs;
        let b = world.spawn(hlist![X(2)]);
        let _ = world.get_pair_mut::<Y>(&e, &b);
    "#,
        "E0277",
    );
    check(
        "pair_alone_does_not_allow_alias",
        r#"
        use encos::world::Pairs;
        let pair = world.get_pair_mut::<X>(&e, &e);
        world.flush();
        drop(pair);
    "#,
        "E0499",
    );
    check(
        "combinations_duplicate_alias",
        "type Alias = X; encos::registry_all!(Set, [X, Alias]);",
        "E0119",
    );
    check(
        "combinations_duplicate_mixed",
        "encos::registry!(Set = [X, Y?, X?]);",
        "E0119",
    );
    check(
        "combinations_wrong_order",
        r#"
        encos::registry_all!(Set, [X, Y]);
        encos::world::World::<Set>::run(|mut w| {
            let _entity = w.spawn(hlist![Y, X(0)]);
        });
    "#,
        "E0277",
    );
    check(
        "combinations_required",
        r#"
        encos::registry!(Set = [X?, Y]);
        encos::world::World::<Set>::run(|mut w| {
            let a = w.spawn(hlist![X(0), Y]);
            let _ = w.pluck::<Y>(a);
        });
    "#,
        "E0277",
    );
    check(
        "combinations_too_large",
        "encos::registry_all!(Set, [u8, u16, u32, u64, i8, i16, i32]);",
        "seventh optional",
    );

    check(
        "pick_group",
        r#"
        use encos::prelude::*;
        let group = world.spawn_batch([hlist![X(2), Y], hlist![X(3), Y]]);
        let [x, y] = world.get_group_mut::<X>(&group);
        x.0 += y.0;
    "#,
        "",
    );
    check(
        "pick_cross",
        r#"
        use encos::prelude::*;
        let b = world.spawn(hlist![X(2)]);
        let [x, y] = world.get_cross_mut::<X>(&e, &b);
        x.0 += y.0;
    "#,
        "",
    );
    check(
        "cross_same_owner",
        r#"
        use encos::prelude::*;
        let _ = world.get_cross_mut::<X>(&e, &e);
    "#,
        "E0271",
    );
    check(
        "cross_same_table",
        r#"
        use encos::prelude::*;
        let b = world.spawn(hlist![X(3), Y]);
        let _ = world.get_cross_mut::<X>(&e, &b);
    "#,
        "E0271",
    );
    check(
        "cross_missing",
        r#"
        use encos::prelude::*;
        let b = world.spawn(hlist![X(2)]);
        let _ = world.get_cross_mut::<Y>(&e, &b);
    "#,
        "E0277",
    );
    check(
        "cross_world_owner",
        r#"
        use encos::prelude::*;
        World::<Tables>::run(|mut other| { let b = other.spawn(hlist![X(3)]);
        let _ = world.get_cross_mut::<X>(&e, &b);
        });
    "#,
        "E0521",
    );
    check(
        "group_shared_refs",
        r#"
        use encos::prelude::*;
        let _ = world.get_group_mut::<X>(&[&e, &e]);
    "#,
        "E0308",
    );
    check(
        "group_duplicate_owner",
        r#"
        use encos::prelude::*;
        let _ = world.get_group_mut::<X>(&[e, e]);
    "#,
        "E0382",
    );
    check(
        "fetch_all",
        r#"
        use encos::prelude::*;
        let mut a = world.spawn(hlist![X(3), Y]);
        let boss = world.spawn(hlist![X(8)]);
        let [left,right] = world.fetch_mut::<X>((&mut a,&e));
        let [left,right] = world.fetch_mut::<X>((&e,&boss));
        let _: Pair<&mut X> = world.fetch_mut((&a,&e));
        let _: &mut X = world.fetch_mut(&e);
    "#,
        "",
    );
    check(
        "fetch_same_exclusive",
        r#"
        use encos::prelude::*;
        let mut a = e;
        let [x, y] = world.fetch_mut::<X>((&mut a, &a));
    "#,
        "E0502",
    );
    check(
        "fetch_hidden_alias",
        r#"
        use encos::prelude::*;
        let mut a = e;
        let alias = &a;
        let [x, y] = world.fetch_mut::<X>((&mut a, alias));
    "#,
        "E0502",
    );
    check(
        "fetch_needs_two",
        r#"
        use encos::prelude::*;
        let b = world.spawn(hlist![X(3), Y]);
        let _: [&mut X; 2] = world.fetch_mut((&e, &b));
    "#,
        "E0308",
    );
    check(
        "fetch_duplicate_array",
        r#"
        use encos::prelude::*;
        let _: [&mut X; 2] = world.fetch_mut([&e, &e]);
    "#,
        "E0308",
    );
    check(
        "fetch_mixed_worlds",
        r#"
        use encos::prelude::*;
        World::<Tables>::run(|mut second| {
            let other = second.spawn(hlist![X(2), Y]);
            let _ = world.fetch_mut::<X>((&e, &other));
        });
    "#,
        "E0521",
    );
    check(
        "fetch_missing",
        r#"
        use encos::prelude::*;
        let _ = world.fetch_mut::<Missing>((&e, &e));
    "#,
        "E0277",
    );
    check(
        "fetch_across_flush",
        r#"
        use encos::prelude::*;
        let b = world.spawn(hlist![X(3)]);
        let [x, y] = world.fetch_mut::<X>((&e,&b));
        world.flush();
        x.0 += y.0;
    "#,
        "E0499",
    );
    check(
        "fetch_named_move",
        r#"
        use encos::prelude::*;
        let mut a = e;
        let b = world.spawn(hlist![X(3), Y]);
        let r = &mut a;
        let [x, y] = world.fetch_mut::<X>((r, &b));
        let _ = world.get::<X>(r);
    "#,
        "E0382",
    );
    check(
        "reborrow_named_owners",
        r#"
        use encos::prelude::*;
        let mut pair = [e, world.spawn(hlist![X(2), Y])];
        let [a, b] = &mut pair;
        let [x, y] = world.fetch_mut::<X>((a.reborrow(), &b));
        let [x, y] = world.fetch_mut::<X>((&a, b.reborrow()));
        let [x, y] = world.get_distinct_mut::<X>([a, b]);
        let _: &X = world.get(&a);
        let _: &X = world.get(&b);
        "#,
        "",
    );
    check(
        "reborrow_twice",
        r#"
        use encos::prelude::*;
        let mut owner = e;
        let a = &mut owner;
        let _ = world.fetch_mut::<X>((a.reborrow(), a.reborrow()));
        "#,
        "E0499",
    );
    check(
        "reborrow_and_same_key",
        r#"
        use encos::prelude::*;
        let mut owner = e;
        let a = &mut owner;
        let key = a.as_ref();
        let _ = world.fetch_mut::<X>((a.reborrow(), key));
        "#,
        "E0502",
    );
    check(
        "borrowed_keys",
        r#"
        use encos::prelude::*;
        let key = e.as_ref();
        world.flush();
        let _: Pair<&mut X> = world.fetch_mut((key, &e));
        let _: &X = world.get(key);
        world.destroy(e);
    "#,
        "",
    );
    for (name, operation) in [
        ("key_after_drop", "drop(e)"),
        ("key_after_destroy", "world.destroy(e)"),
        ("key_after_move", "world.pluck::<Y>(e)"),
    ] {
        check(
            name,
            &format!(
                r#"
            use encos::prelude::*;
            let key = e.as_ref();
            let copy = key;
            {operation};
            let _ = world.get::<X>(copy);
            "#
            ),
            "E0505",
        );
    }
    check(
        "key_wrong_world",
        r#"
        use encos::prelude::*;
        let key = e.as_ref();
        World::<Tables>::run(|other| {
            let _ = other.get::<X>(key);
        });
    "#,
        "E0521",
    );
    check(
        "query_key_across_flush",
        r#"
        use encos::prelude::*;
        let key = world.query::<HList![X, Y], HNil>().with_ids().next().unwrap().0;
        world.flush();
        let _ = world.get::<X>(key);
    "#,
        "E0502",
    );
    check(
        "key_cannot_prove_unique",
        r#"
        use encos::prelude::*;
        let mut key = e.as_ref();
        let copy = key;
        let _ = world.fetch_mut::<X>((&mut key, copy));
    "#,
        "E0277",
    );
    check(
        "key_exclusive_owner_alias",
        r#"
        use encos::prelude::*;
        let mut a = e;
        let key = a.as_ref();
        let _ = world.fetch_mut::<X>((&mut a, key));
    "#,
        "E0502",
    );
    check(
        "key_missing_component",
        r#"
        use encos::prelude::*;
        let _ = world.get::<Missing>(e.as_ref());
    "#,
        "E0277",
    );
    check(
        "key_is_sealed",
        r#"
        use encos::prelude::*;
        struct External;
        impl<'w> EntityKey<'w> for External {
            type Table = frunk_core::indices::Here;
            fn entity_ref(&self) -> EntityRef<'_, 'w, Self::Table> { panic!() }
        }
    "#,
        "E0277",
    );
    check(
        "row_after_flush",
        r#"
        use encos::prelude::*;
        let row = world.indexed_mut::<HList![X, Y], Writer>().head.resolve(&e);
        world.flush();
        let mut xs = world.indexed_mut::<HList![X, Y], Writer>().head;
        xs[row].0 += 1;
    "#,
        "E0499",
    );
    check(
        "row_is_not_an_entity",
        r#"
        use encos::prelude::*;
        let row = world.indexed_mut::<HList![X, Y], Writer>().head.resolve(&e);
        let _ = world.get::<X>(row);
    "#,
        "E0277",
    );
    check(
        "row_in_another_world",
        r#"
        use encos::prelude::*;
        let row = world.indexed_mut::<HList![X, Y], Writer>().head.resolve(&e);
        World::<Tables>::run(|mut other| {
            let mut xs = other.indexed_mut::<HList![X, Y], Writer>().head;
            xs[row].0 += 1;
        });
    "#,
        "E0521",
    );
    check(
        "key_exclusive_right_alias",
        r#"
        use encos::prelude::*;
        let mut a = e;
        let key = a.as_ref();
        let _ = world.fetch_mut::<X>((key, &mut a));
    "#,
        "E0502",
    );
    check(
        "cell_after_flush",
        r#"
        use encos::prelude::*;
        let xs = world.indexed_mut::<HList![X, Y], Writer>().head.into_cells();
        let x = &xs[&e];
        world.flush();
        x.set(X(10));
    "#,
        "E0499",
    );
    for (name, method, kind, run) in [
        ("foreign_saved_system", "system", "", "run_schedule"),
        (
            "foreign_saved_async_system",
            "async_system",
            "async",
            "run_schedule_async",
        ),
    ] {
        check(
            name,
            &format!(
                r#"
            use encos::prelude::*;
            let key = e.as_ref();
            let update = world.{method}({kind} |w| {{ w.get_mut::<X>(key).0 += 1; }});
            let mut systems = hlist![update];
            let _ = world.{run}(&mut systems);
            World::<Tables>::run(|mut other| {{
                let _ = other.{run}(&mut systems);
            }});
            "#
            ),
            "E0521",
        );
    }
    check(
        "async_control",
        r#"
        use encos::prelude::*;
        let _game = World::<Tables>::run_async(async |mut w| {
            let player = w.spawn(hlist![X(1), Y]);
            let key = player.as_ref();
            w.run_system(async |w| {
                std::future::ready(()).await;
                w.get_mut::<X>(key).0 += 1;
            }).await;
            w.destroy(player).head.0
        });
        "#,
        "",
    );
    check(
        "async_escape",
        r#"
        use encos::prelude::*;
        let _game = World::<Tables>::run_async(async |mut w| w.spawn(hlist![X(1), Y]));
        "#,
        "lifetime may not live long enough",
    );
    check(
        "async_foreign_owner",
        r#"
        use encos::prelude::*;
        let _game = World::<Tables>::run_async(async |w| {
            let _ = w.get::<X>(&e);
        });
        "#,
        "lifetime may not live long enough",
    );
    check(
        "pending_system_holds_world",
        r#"
        use encos::prelude::*;
        let task = world.run_system(async |w| {
            std::future::pending::<()>().await;
            w.flush();
        });
        world.flush();
        drop(task);
        "#,
        "E0499",
    );
    check(
        "async_world_is_local",
        r#"
        use encos::prelude::*;
        fn needs_send(_: impl Send) {}
        needs_send(World::<Tables>::run_async(async |mut w| {
            std::future::pending::<()>().await;
            w.flush();
        }));
        "#,
        "E0277",
    );
    #[cfg(feature = "parallel")]
    {
        check(
            "parallel_control",
            r#"
            use encos::prelude::*;
            fn read(_: HList![&[X]]) {}
            fn write(_: HList![&mut [Y]]) {}
            type A = HList![X, Y];
            world.run_parallel::<A, HList![Reader, Reader, request![&mut Y]]>(
                hlist![read, read, write]
            );
            world.par_for_each_mut::<A, Writer>(64, |row| row.head.0 += 1);
        "#,
            "",
        );
        check(
            "parallel_read_and_write",
            r#"
            use encos::prelude::*;
            fn read(_: HList![&[X]]) {}
            fn write(_: HList![&mut [X]]) {}
            world.run_parallel::<HList![X, Y], HList![Reader, Writer]>(hlist![read, write]);
        "#,
            "E0277",
        );
        check(
            "parallel_two_writers",
            r#"
            use encos::prelude::*;
            fn write(_: HList![&mut [X]]) {}
            world.run_parallel::<HList![X, Y], HList![Writer, Writer]>(hlist![write, write]);
        "#,
            "E0277",
        );
        check(
            "parallel_owner",
            r#"
            use encos::prelude::*;
            world.par_for_each_mut::<HList![X, Y], Writer>(8, |_| { let _ = e.as_ref(); });
        "#,
            "E0277",
        );
        check(
            "parallel_non_send_column",
            r#"
            use encos::prelude::*;
            use std::rc::Rc;
            type T = HList![Rc<i32>];
            World::<HList![T]>::run(|mut w| {
                w.par_for_each_mut::<T, request![&mut Rc<i32>]>(1, |_| {});
            });
        "#,
            "E0277",
        );
        check(
            "parallel_non_sync_column",
            r#"
            use encos::prelude::*;
            use std::cell::Cell;
            type T = HList![Cell<i32>];
            World::<HList![T]>::run(|mut w| {
                w.par_for_each_mut::<T, request![&Cell<i32>]>(1, |_| {});
            });
        "#,
            "E0277",
        );
    }
}
