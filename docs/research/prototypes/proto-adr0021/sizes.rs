// Layout check for ADR 0021's M1 record types (std only). Mirrors the ADR's §2 declarations.
#![allow(dead_code)]
use std::mem::size_of;
#[derive(Clone, Copy)] struct BrickKey { lod: u8, x: i32, y: i32, z: i32 }
type ChunkKey = BrickKey;
#[derive(Clone, Copy)] struct BrickId(u32);
#[derive(Clone, Copy)] struct MaterialId(u16);
#[derive(Clone, Copy)] enum BrickContent { Uniform(MaterialId), Payload { offset: u32, len: u32 } }
struct Changed { key: BrickKey, id: BrickId, gen: u16, mask: u8, born: bool, content: BrickContent }
struct Kept { key: BrickKey, id: BrickId, gen: u16, flags: u8, uniform: Option<MaterialId> }
enum LogicalEntry { Empty { aadf: [u8; 6] }, Uniform { material: MaterialId, base: BrickId }, Node }
fn main() {
    println!("BrickKey {}", size_of::<BrickKey>());
    println!("retired (BrickKey, BrickId) {}", size_of::<(BrickKey, BrickId)>());
    println!("Changed {}", size_of::<Changed>());
    println!("Kept {}", size_of::<Kept>());
    println!("LogicalEntry {}", size_of::<LogicalEntry>());
    println!("entry (ChunkKey, LogicalEntry) {}", size_of::<(ChunkKey, LogicalEntry)>());
}
