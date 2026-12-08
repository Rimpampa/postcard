//! Type-level calculation of the maximum serialized size of a type.
//!
//! The [`MaxSize`] trait provides its result as a [`typenum`] type through the
//! associated [`MaxSize::MaxSize`] type:
//!
//! ```
//! use postcard::max_size::MaxSize;
//! use postcard::max_size::typenum::Unsigned;
//!
//! assert_eq!(<u32 as MaxSize>::MaxSize::USIZE, 5);
//! ```
//!
//! This makes it possible to use the result in const-generic contexts that require a
//! type-level integer, such as [`hybrid_array::Array`]:
//!
//! ```ignore
//! use hybrid_array::Array;
//! use postcard::max_size::MaxSize;
//!
//! fn buffer<T: MaxSize>() -> Array<u8, <T as MaxSize>::MaxSize>
//! where
//!     <T as MaxSize>::MaxSize: hybrid_array::ArraySize,
//! {
//!     Array::default()
//! }
//! ```

pub use typenum;

#[cfg(feature = "max-size-derive")]
#[cfg_attr(docsrs, doc(cfg(feature = "max-size-derive")))]
pub use postcard_derive::MaxSize;

use typenum::Unsigned;

/// The maximum serialized size of a type.
pub trait MaxSize {
    /// The maximum serialized size of this type, as a type-level integer.
    ///
    /// Use [`typenum::Unsigned::USIZE`] to get the size in bytes.
    type MaxSize: Unsigned;
}

/// Type-level addition of two [`MaxSize`] values.
pub trait MaxSizeAdd<Rhs: Unsigned>: Unsigned {
    /// The sum of `Self` and `Rhs`.
    type Output: Unsigned;
}

impl<Lhs, Rhs> MaxSizeAdd<Rhs> for Lhs
where
    Lhs: Unsigned + core::ops::Add<Rhs>,
    Rhs: Unsigned,
    <Lhs as core::ops::Add<Rhs>>::Output: Unsigned,
{
    type Output = <Lhs as core::ops::Add<Rhs>>::Output;
}

/// The larger of two [`MaxSize`] values.
pub trait MaxSizeMax<Rhs: Unsigned>: Unsigned {
    /// The larger of `Self` and `Rhs`.
    type Output: Unsigned;
}

impl<Lhs, Rhs> MaxSizeMax<Rhs> for Lhs
where
    Lhs: Unsigned + typenum::Max<Rhs>,
    Rhs: Unsigned,
    <Lhs as typenum::Max<Rhs>>::Output: Unsigned,
{
    type Output = <Lhs as typenum::Max<Rhs>>::Output;
}

/// Type-level multiplication of two [`MaxSize`] values.
pub trait MaxSizeMul<Rhs: Unsigned>: Unsigned {
    /// The product of `Self` and `Rhs`.
    type Output: Unsigned;
}

impl<Lhs, Rhs> MaxSizeMul<Rhs> for Lhs
where
    Lhs: Unsigned + core::ops::Mul<Rhs>,
    Rhs: Unsigned,
    <Lhs as core::ops::Mul<Rhs>>::Output: Unsigned,
{
    type Output = <Lhs as core::ops::Mul<Rhs>>::Output;
}

/// The sum of a type-level array of [`MaxSize`] values.
pub trait MaxSizeFoldAdd {
    /// The sum of all values in the array.
    type Output: Unsigned;
}

impl MaxSizeFoldAdd for typenum::ATerm {
    type Output = typenum::U0;
}

impl<Value, Rest> MaxSizeFoldAdd for typenum::TArr<Value, Rest>
where
    Value: Unsigned,
    Rest: MaxSizeFoldAdd,
    <Rest as MaxSizeFoldAdd>::Output: MaxSizeAdd<Value>,
{
    type Output = <<Rest as MaxSizeFoldAdd>::Output as MaxSizeAdd<Value>>::Output;
}

/// The maximum of a type-level array of [`MaxSize`] values.
pub trait MaxSizeFoldMax {
    /// The largest value in the array.
    type Output: Unsigned;
}

impl MaxSizeFoldMax for typenum::ATerm {
    type Output = typenum::U0;
}

impl<Value, Rest> MaxSizeFoldMax for typenum::TArr<Value, Rest>
where
    Value: Unsigned,
    Rest: MaxSizeFoldMax,
    <Rest as MaxSizeFoldMax>::Output: MaxSizeMax<Value>,
{
    type Output = <<Rest as MaxSizeFoldMax>::Output as MaxSizeMax<Value>>::Output;
}

macro_rules! impl_max_size_fixed {
    ($($ty:ty => $size:ty),* $(,)?) => {
        $(
            impl MaxSize for $ty {
                type MaxSize = $size;
            }
        )*
    };
}

impl_max_size_fixed! {
    bool => typenum::U1,
    i8 => typenum::U1,
    u8 => typenum::U1,
    f32 => typenum::U4,
    f64 => typenum::U8,
    char => typenum::U5,
    () => typenum::U0,
}

macro_rules! impl_max_size_varint {
    ($($ty:ty),* $(,)?) => {
        $(
            impl MaxSize for $ty {
                type MaxSize = typenum::U<{ crate::varint::varint_max::<$ty>() }>;
            }
        )*
    };
}

impl_max_size_varint!(i16, u16, i32, u32, i64, u64, i128, u128, isize, usize);

macro_rules! impl_max_size_nonzero {
    ($($nonzero:ty => $inner:ty),* $(,)?) => {
        $(
            impl MaxSize for $nonzero {
                type MaxSize = <$inner as MaxSize>::MaxSize;
            }
        )*
    };
}

impl_max_size_nonzero! {
    core::num::NonZeroI8 => i8,
    core::num::NonZeroI16 => i16,
    core::num::NonZeroI32 => i32,
    core::num::NonZeroI64 => i64,
    core::num::NonZeroI128 => i128,
    core::num::NonZeroIsize => isize,
    core::num::NonZeroU8 => u8,
    core::num::NonZeroU16 => u16,
    core::num::NonZeroU32 => u32,
    core::num::NonZeroU64 => u64,
    core::num::NonZeroU128 => u128,
    core::num::NonZeroUsize => usize,
}

impl<T: MaxSize + ?Sized> MaxSize for &T {
    type MaxSize = T::MaxSize;
}

impl<T: MaxSize + ?Sized> MaxSize for &mut T {
    type MaxSize = T::MaxSize;
}

impl<T> MaxSize for core::marker::PhantomData<T> {
    type MaxSize = typenum::U0;
}

impl<T: MaxSize> MaxSize for Option<T>
where
    T::MaxSize: MaxSizeAdd<typenum::U1>,
{
    type MaxSize = <T::MaxSize as MaxSizeAdd<typenum::U1>>::Output;
}

impl<T: MaxSize, E: MaxSize> MaxSize for Result<T, E>
where
    T::MaxSize: MaxSizeMax<E::MaxSize>,
    <T::MaxSize as MaxSizeMax<E::MaxSize>>::Output: MaxSizeAdd<typenum::U1>,
{
    type MaxSize =
        <<T::MaxSize as MaxSizeMax<E::MaxSize>>::Output as MaxSizeAdd<typenum::U1>>::Output;
}

impl<T: MaxSize, const N: usize> MaxSize for [T; N]
where
    typenum::Const<N>: typenum::ToUInt,
    <typenum::Const<N> as typenum::ToUInt>::Output: Unsigned,
    T::MaxSize: MaxSizeMul<<typenum::Const<N> as typenum::ToUInt>::Output>,
{
    type MaxSize =
        <T::MaxSize as MaxSizeMul<<typenum::Const<N> as typenum::ToUInt>::Output>>::Output;
}

impl MaxSize for core::time::Duration {
    type MaxSize = <typenum::U<{ crate::varint::varint_max::<u64>() }> as MaxSizeAdd<
        typenum::U<{ crate::varint::varint_max::<u32>() }>,
    >>::Output;
}

impl<T: MaxSize> MaxSize for core::num::Wrapping<T> {
    type MaxSize = T::MaxSize;
}

impl<T: MaxSize> MaxSize for core::num::Saturating<T> {
    type MaxSize = T::MaxSize;
}

impl<T: MaxSize> MaxSize for core::ops::Range<T>
where
    T::MaxSize: MaxSizeMul<typenum::U2>,
{
    type MaxSize = <T::MaxSize as MaxSizeMul<typenum::U2>>::Output;
}

impl<T: MaxSize> MaxSize for core::ops::RangeInclusive<T>
where
    T::MaxSize: MaxSizeMul<typenum::U2>,
{
    type MaxSize = <T::MaxSize as MaxSizeMul<typenum::U2>>::Output;
}

impl<T: MaxSize> MaxSize for core::ops::RangeFrom<T> {
    type MaxSize = T::MaxSize;
}

impl<T: MaxSize> MaxSize for core::ops::RangeTo<T> {
    type MaxSize = T::MaxSize;
}

#[cfg(any(feature = "alloc", feature = "std"))]
extern crate alloc;

#[cfg(any(feature = "alloc", feature = "std"))]
impl<T: MaxSize + ?Sized> MaxSize for alloc::boxed::Box<T> {
    type MaxSize = T::MaxSize;
}

#[cfg(any(feature = "alloc", feature = "std"))]
impl<T: MaxSize + ?Sized> MaxSize for alloc::rc::Rc<T> {
    type MaxSize = T::MaxSize;
}

#[cfg(all(any(feature = "alloc", feature = "std"), target_has_atomic = "ptr"))]
impl<T: MaxSize + ?Sized> MaxSize for alloc::sync::Arc<T> {
    type MaxSize = T::MaxSize;
}

macro_rules! impl_max_size_tuple {
    ($($ty:ident),+ $(,)?) => {
        impl<$($ty: MaxSize),+> MaxSize for ($($ty,)+)
        where
            typenum::tarr![$($ty::MaxSize),+]: MaxSizeFoldAdd,
        {
            type MaxSize = <typenum::tarr![$($ty::MaxSize),+] as MaxSizeFoldAdd>::Output;
        }
    };
}

impl_max_size_tuple!(A);
impl_max_size_tuple!(A, B);
impl_max_size_tuple!(A, B, C);
impl_max_size_tuple!(A, B, C, D);
impl_max_size_tuple!(A, B, C, D, E);
impl_max_size_tuple!(A, B, C, D, E, F);
impl_max_size_tuple!(A, B, C, D, E, F, G);
impl_max_size_tuple!(A, B, C, D, E, F, G, H);
impl_max_size_tuple!(A, B, C, D, E, F, G, H, I);
impl_max_size_tuple!(A, B, C, D, E, F, G, H, I, J);
impl_max_size_tuple!(A, B, C, D, E, F, G, H, I, J, K);
impl_max_size_tuple!(A, B, C, D, E, F, G, H, I, J, K, L);
