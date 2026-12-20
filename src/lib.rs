#![forbid(unsafe_code)]

pub mod world;
pub mod archetype;
pub mod entity;
pub mod schema;
pub mod archlist;
pub mod system;
pub mod access;
pub mod view;
pub mod syntax;
pub mod matching;

pub(crate) type Invariant<T> = fn(T) -> T;

mod sealed {
    pub trait Access {}
    pub trait View {}

    use frunk_core::{
        hlist::{HCons, HNil},
        indices::{Here, There},
    };

    pub trait Index {}
    impl Index for Here {}
    impl<I: Index> Index for There<I> {}

    pub trait Indices {}
    impl Indices for HNil {}
    impl<I: Index, Rest: Indices> Indices for HCons<I, Rest> {}

    pub trait Schema {}
    pub trait ArchList {}
}

pub mod prelude {
    pub use crate::{
        access::{Read, Write},
        entity::{Entity, EntityRef},
        world::{
            Columns, Components, Exchange, Insert, Many, Pluck, Query, World, WorldViews,
            with_world,
        },
    };
    pub use crate::{for_matching_mut, for_tables_mut, matching_count, registry, request};

    pub use frunk_core::{HList, hlist, hlist::HNil, hlist_pat};
}
