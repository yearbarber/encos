//! Type-system tests run as a separate crate so they only see the public API.
//! Use Cargo's own temporary directory and cached dependencies. The real manifest
//! and lockfile stay untouched. Match error codes where Rust assigns one.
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
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("encos-ui");
    let bins = dir.join("src/bin");
    fs::create_dir_all(&bins).unwrap();
    let manifest = format!(
        r#"[workspace]
[package]
name = "encos-ui"
version = "0.0.0"
edition = "2024"

[dependencies]
encos = {{ path = {root:?} }}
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

    // Exercise the same methods as the failures before trusting any rejection.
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
            type Destroy = ();
            fn flush(_: &mut Self::Store, _: &Self::Destroy) -> usize { 0 }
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
}
