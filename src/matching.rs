#[macro_export]
macro_rules! registry {
    ($registry:ident { $($table:ident : [$($col:ident),* $(,)?]),* $(,)? }) => {
        $(
            type $table = $crate::prelude::HList![$($col),*];
            $crate::__encos_registry!(@unique $registry OneColumn [$($col,)*]);
        )*
        $crate::__encos_registry!(@unique $registry OneTable [$($table,)*]);
        $crate::__encos_registry!($registry [$($table,)*]);
    };
    ($registry:ident = [$($items:tt)*] $(,)?) => {
        $crate::__encos_combinations!(@build $registry [] [] [[]] ; $($items)* ,);
    };
    ($registry:ident = [$($items:tt)*], large $(,)?) => {
        $crate::__encos_combinations!(@build $registry [large] [] [[]] ; $($items)* ,);
    };
}

#[macro_export]
macro_rules! registry_all {
    ($registry:ident, [$($component:ident),* $(,)?] $(, $mode:ident)? $(,)?) => {
        $crate::registry!($registry = [$($component?),*] $(, $mode)?);
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __encos_combinations {
    (@build $reg:ident [+ + + + + +] $seen:tt $tables:tt ; $next:ident ?, $($rest:tt)*) => {
        compile_error!(concat!(
            "a seventh optional component generates at least 128 archetypes. ",
            "Make a component required, use named tables, or pass `, large` and ",
            "raise the recursion limit in the calling crate."
        ));
    };
    (@build $reg:ident [$($count:tt)*] [$($seen:ident,)*] [$([$($col:ident,)*])*] ;
        $next:ident ?, $($rest:tt)*) => {
        $crate::__encos_combinations!(@build $reg [$($count)* +] [$($seen,)* $next,]
            [$([$($col,)*])* $([$($col,)* $next,])*] ; $($rest)*);
    };
    (@build $reg:ident [$($count:tt)*] [$($seen:ident,)*] [$([$($col:ident,)*])*] ;
        $next:ident, $($rest:tt)*) => {
        $crate::__encos_combinations!(@build $reg [$($count)*] [$($seen,)* $next,]
            [$([$($col,)* $next,])*] ; $($rest)*);
    };
    (@build $reg:ident [$($count:tt)*] [$($seen:ident,)*] [$([$($col:ident,)*])*] ; $(,)?) => {
        $crate::__encos_registry!(@unique $reg OneComponent [$($seen,)*]);
        $crate::__encos_registry!($reg [$($crate::prelude::HList![$($col),*],)*]);
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __encos_registry {
    (@unique $registry:ident $check:ident [$($item:ident,)*]) => {
        const _: () = {
            #[allow(non_snake_case)]
            mod $registry {
                #[allow(dead_code)]
                pub trait $check {}
            }
            $(impl $registry::$check for $item {})*
        };
    };
    ($registry:ident [$($table:ty,)*]) => {
        type $registry = $crate::prelude::HList![$($table),*];
        #[allow(unused_macros)]
        macro_rules! $registry {
            ((@count $filter:tt)) => {{
                0usize $(+ $crate::matching::check::count(&|| {
                    $crate::__encos_match!(@plan $table, $filter)
                }))*
            }};
            (($w:ident $visit:tt)) => {{
                let tables = $w.__encos_tables();
                $(
                    let (table, tables): ($crate::world::tables::Table<'_, $table>, _) = tables.split();
                    $crate::__encos_match!(@table $table, table $visit);
                )*
            }};
        }
    };
}

#[macro_export]
macro_rules! for_matching_mut {
    ($world:expr, $registry:ident, [$($req:tt)*],
        with [$($extra:ident),* $(,)?], without [$($skip:ident),* $(,)?],
        $($visit:tt)+) => {{
        use $crate::world::tables::QueryOne as _;
        let world: &mut $crate::world::World<'_, $registry> =
            ($world).__encos_reborrow();
        $crate::__encos_match!(@collect $registry
            (world [$($req)*] ($($visit)+)) [$($skip,)*] [$($extra,)*]; $($req)* ,);
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __encos_match {
    (@collect $reg:ident $job:tt $skip:tt [$($need:ident,)*]; &mut $c:ident, $($rest:tt)*) => {
        $crate::__encos_match!(@collect $reg $job $skip [$($need,)* $c,]; $($rest)*)
    };
    (@collect $reg:ident $job:tt $skip:tt [$($need:ident,)*]; &$c:ident, $($rest:tt)*) => {
        $crate::__encos_match!(@collect $reg $job $skip [$($need,)* $c,]; $($rest)*)
    };
    (@collect $reg:ident (@count) [$($skip:ident,)*] [$($need:ident,)*]; $(,)?) => {{
        const _: ::core::marker::PhantomData<($($need,)* $($skip,)*)> = ::core::marker::PhantomData;
        $reg!((@count ([$($skip,)*] [$($need,)*])))
    }};
    (@plan $t:ty, ([$($skip:ident,)*] [$($need:ident,)*])) => {{
        $crate::matching::check::Yes
            $(.and($crate::__encos_present!($t, $need)))*
            $(.and($crate::__encos_present!($t, $skip).invert()))*
    }};
    (@collect $reg:ident ($w:ident $req:tt $visit:tt) [$($skip:ident,)*] [$($need:ident,)*]; $(,)?) => {{
        const _: ::core::marker::PhantomData<($($need,)* $($skip,)*)> = ::core::marker::PhantomData;
        $reg!(($w (($w $req $visit) [$($skip,)*] [$($need,)*])))
    }};
    (@table $t:ty, $table:ident (($w:ident $req:tt (|$row:ident| $body:block))
        [$($skip:ident,)*] [$($need:ident,)*])) => {{
        let matched = $crate::__encos_match!(@plan $t, ([$($skip,)*] [$($need,)*]));
        for $row in matched.select($table).items::<$crate::request! $req>() $body
    }};
    (@table $t:ty, $table:ident (($w:ident $req:tt
        (optional $opt:ident, |$row:ident, $value:ident| $body:block))
        [$($skip:ident,)*] [$($need:ident,)*])) => {{
        let matched = $crate::__encos_match!(@plan $t, ([$($skip,)*] [$($need,)*]));
        let present = $crate::__encos_present!($t, $opt);
        const _: ::core::marker::PhantomData<$opt> = ::core::marker::PhantomData;
        let (yes, no) = present.divide(matched.select($table));
        for pair in yes.items::<
            $crate::prelude::HList![$crate::access::Read<$opt>, ...$crate::request! $req]>() {
            let $value = Some(pair.head);
            let $row = pair.tail;
            $body
        }
        for $row in no.items::<$crate::request! $req>() {
            let $value: Option<&$opt> = None;
            $body
        }
    }};
}

#[doc(hidden)]
pub mod check {
    use crate::{schema::Schema, sealed::Index, view::View};
    use frunk_core::{hlist::Selector, traits::ToMut};
    use std::marker::PhantomData;

    pub struct Check<S, T>(PhantomData<fn(S) -> T>);
    impl<S, T> Check<S, T> {
        pub fn marker() -> Self {
            Self(PhantomData)
        }
    }
    pub trait Present<I> {
        fn found(self) -> Yes;
    }
    impl<S: Schema, T, I: Index> Present<I> for &Check<S, T>
    where
        S::Cols: Selector<Vec<T>, I>,
    {
        fn found(self) -> Yes {
            Yes
        }
    }
    pub trait Absent {
        fn found(self) -> No;
    }
    impl<S, T> Absent for &&Check<S, T> {
        fn found(self) -> No {
            No
        }
    }

    #[derive(Copy, Clone)]
    pub struct Yes;
    #[derive(Copy, Clone)]
    pub struct No;
    impl Yes {
        pub fn and<O>(self, x: O) -> O {
            x
        }
        pub fn invert(self) -> No {
            No
        }
        pub fn select<W>(self, w: W) -> W {
            w
        }
        pub fn divide<W>(self, w: W) -> (W, Empty) {
            (w, Empty)
        }
    }
    impl No {
        pub fn and<O>(self, _: O) -> No {
            No
        }
        pub fn invert(self) -> Yes {
            Yes
        }
        pub fn select<W>(self, _: W) -> Empty {
            Empty
        }
        pub fn divide<W>(self, w: W) -> (Empty, W) {
            (Empty, w)
        }
    }
    pub trait Flag {
        const N: usize;
    }
    impl Flag for Yes {
        const N: usize = 1;
    }
    impl Flag for No {
        const N: usize = 0;
    }
    pub const fn count<P: Flag>(_: &impl Fn() -> P) -> usize {
        P::N
    }
    pub struct Empty;
    impl Empty {
        pub fn items<'a, V>(self) -> std::iter::Empty<<V::Output as View>::Items>
        where
            V: ToMut<'a, Output: View>,
        {
            std::iter::empty()
        }
    }
}

#[macro_export]
#[doc(hidden)]
macro_rules! __encos_present {
    ($s:ty, $c:ty) => {{
        use $crate::matching::check::{Absent as _, Present as _};
        (&$crate::matching::check::Check::<$s, $c>::marker()).found()
    }};
}

#[macro_export]
macro_rules! matching_count {
    ($registry:ident, [$($req:tt)*],
        with [$($extra:ident),* $(,)?], without [$($skip:ident),* $(,)?] $(,)?) => {{
        $crate::__encos_match!(@collect $registry (@count)
            [$($skip,)*] [$($extra,)*]; $($req)* ,)
    }};
}