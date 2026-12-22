#![forbid(unsafe_code)]

pub mod access;
pub mod archetype;
pub mod archlist;
pub mod entity;
pub mod matching;
pub mod schema;
pub mod syntax;
pub mod system;
pub mod view;
pub mod world;

pub(crate) type Invariant<T> = fn(T) -> T;

mod sealed {
    pub trait EntityKey {}
    pub trait Access {}
    pub trait View {}

    use frunk_core::{
        hlist::{HCons, HNil},
        indices::{Here, There},
    };

    pub trait Index {
        const POSITION: usize;
    }

    impl Index for Here {
        const POSITION: usize = 0;
    }
    impl<I: Index> Index for There<I> {
        const POSITION: usize = 1 + I::POSITION;
    }

    pub trait Indices {}
    impl Indices for HNil {}
    impl<I: Index, Rest: Indices> Indices for HCons<I, Rest> {}

    pub trait Schema {}
    pub trait ArchList {}
}

pub mod prelude {
    #[cfg(feature = "parallel")]
    pub use crate::world::{Parallel, RunParallel};
    pub use crate::{
        access::{Read, Write},
        entity::{Entity, EntityKey, EntityRef},
        world::{
            Across, Columns, Components, Exchange, FetchMut, Fresh, IndexedColumns, Insert, Many,
            Pair, Pairs, Pluck, Query, RowIndex, World, WorldViews, with_world,
        },
    };
    pub use crate::{
        for_matching_mut, for_tables_mut, matching_count, registry, registry_all, request,
    };

    pub use frunk_core::{HList, hlist, hlist::HNil, hlist_pat};
}
