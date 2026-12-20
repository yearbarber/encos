#[macro_export]
macro_rules! request {
    () => { $crate::prelude::HNil };
    (&& $($tail:tt)*) => { $crate::request!(& & $($tail)*) };
    (&mut $ty:ty $(, $($tail:tt)*)?) => {
        $crate::prelude::HList![$crate::access::Write<$ty>, ...$crate::request!($($($tail)*)?)]
    };
    (&$ty:ty $(, $($tail:tt)*)?) => {
        $crate::prelude::HList![$crate::access::Read<$ty>, ...$crate::request!($($($tail)*)?)]
    };
    ($($bad:tt)+) => { compile_error!("expected &Component or &mut Component") };
}

#[macro_export]
macro_rules! for_tables_mut {
    ($world:expr, [$($table:ty),* $(,)?], $view:ty, |$row:ident| $body:block) => {{
        use $crate::world::Query as _;
        #[allow(dead_code)]
        trait Once {}
        $(impl Once for $table {})*
        let world = ($world).__encos_reborrow();
        $(
            for $row in world.query_mut::<$table, $view>() $body
        )*
    }};
}
