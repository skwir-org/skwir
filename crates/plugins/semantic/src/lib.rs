//! Files found by meaning (ADR-094): a static model (`skwir_platform::
//! embed`, from a pack, `skwir_platform::packs`) makes a vector of each
//! file's name with its folders' names ([`chunk`]), kept per root and
//! model in the plugin's corner of the cache ([`store`]), and a search
//! compares a query's vector with every one of them, exactly, streamed
//! from the disk by blocks: no map, no index held in memory.
//!
//! Being built: the chunks and the store. The indexer the harvest feeds,
//! the plugin, its settings, the pack it offers and the `about:` term
//! come next (`docs/PLAN.md`, Phase 7, D).

pub mod chunk;
pub mod pack;
pub mod store;
