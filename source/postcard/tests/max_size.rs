#![cfg(all(feature = "max-size", feature = "max-size-derive"))]

use postcard::max_size::MaxSize;
use postcard::max_size::typenum::Unsigned;

#[test]
fn primitives() {
    assert_eq!(<u8 as MaxSize>::MaxSize::USIZE, 1);
    assert_eq!(<bool as MaxSize>::MaxSize::USIZE, 1);
    assert_eq!(<u16 as MaxSize>::MaxSize::USIZE, 3);
    assert_eq!(<u32 as MaxSize>::MaxSize::USIZE, 5);
    assert_eq!(<u64 as MaxSize>::MaxSize::USIZE, 10);
    assert_eq!(<u128 as MaxSize>::MaxSize::USIZE, 19);
    assert_eq!(<f32 as MaxSize>::MaxSize::USIZE, 4);
    assert_eq!(<f64 as MaxSize>::MaxSize::USIZE, 8);
    assert_eq!(<char as MaxSize>::MaxSize::USIZE, 5);
}

#[test]
fn containers() {
    assert_eq!(<Option<u32> as MaxSize>::MaxSize::USIZE, 6);
    assert_eq!(<Result<u16, u64> as MaxSize>::MaxSize::USIZE, 11);
    assert_eq!(<[u16; 4] as MaxSize>::MaxSize::USIZE, 12);
    assert_eq!(<[Option<u16>; 3] as MaxSize>::MaxSize::USIZE, 12);
    assert_eq!(<(u8, u16, u32) as MaxSize>::MaxSize::USIZE, 9);
    assert_eq!(<core::time::Duration as MaxSize>::MaxSize::USIZE, 15);
}

#[allow(dead_code)]
#[derive(MaxSize)]
struct Basic {
    a: u16,
    b: u8,
    c: u128,
    d: u64,
    e: u32,
}

#[allow(dead_code)]
#[derive(MaxSize)]
enum TestEnum {
    A,
    B(u16),
    C { a: u64, b: u8 },
}

#[allow(dead_code)]
#[derive(MaxSize)]
enum SingleVariant {
    A,
}

#[allow(dead_code)]
#[derive(MaxSize)]
struct Generic<T> {
    value: T,
    tag: u8,
}

#[test]
fn derive_struct() {
    assert_eq!(<Basic as MaxSize>::MaxSize::USIZE, 38);
}

#[test]
fn derive_enum() {
    // One byte of discriminant, plus the largest variant.
    assert_eq!(<TestEnum as MaxSize>::MaxSize::USIZE, 12);
}

#[test]
fn derive_single_variant_enum() {
    // A single discriminant still occupies one byte.
    assert_eq!(<SingleVariant as MaxSize>::MaxSize::USIZE, 1);
}

#[test]
fn derive_generic() {
    assert_eq!(<Generic<u16> as MaxSize>::MaxSize::USIZE, 4);
}

#[derive(serde::Serialize, serde::Deserialize, MaxSize)]
struct Message {
    id: u32,
    kind: u8,
}

fn buffer<T: MaxSize>() -> hybrid_array::Array<u8, <T as MaxSize>::MaxSize>
where
    <T as MaxSize>::MaxSize: hybrid_array::ArraySize,
{
    Default::default()
}

#[test]
fn hybrid_array_buffer() {
    assert_eq!(<Message as MaxSize>::MaxSize::USIZE, 6);

    let message = Message {
        id: 0xDEAD_BEEF,
        kind: 7,
    };
    let mut buffer = buffer::<Message>();
    assert_eq!(buffer.len(), 6);

    let used = postcard::to_slice(&message, &mut buffer).unwrap();
    assert_eq!(used.len(), 6);

    let decoded: Message = postcard::from_bytes(used).unwrap();
    assert_eq!(decoded.id, message.id);
    assert_eq!(decoded.kind, message.kind);
}
