//! Files found by meaning (ADR-094): a static model (`skwir_platform::
//! embed`, from a pack, `skwir_platform::packs`) makes a vector of each
//! file's name with its folders' names ([`chunk`]), kept per root and
//! model in the plugin's corner of the cache ([`store`], [`vectors`]), and
//! a search compares a query's vector with every one of them, exactly,
//! streamed from the disk by blocks: no map, no index held in memory. The
//! plugin ([`plugin`]) is the harvest's indexer of names and the hints of
//! `meaning`, which `about:` asks; the model is read while used
//! ([`model`]).

pub mod chunk;
pub mod fetch;
pub mod model;
pub mod pack;
pub mod plugin;
pub mod store;
pub mod vectors;

pub use model::{Embed, Model};
pub use plugin::{ID, InUse, SemanticPlugin};
pub use vectors::{Shape, Vectors};
