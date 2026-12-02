//! Host-side execution of installed Wasm components (ADR-03, K02).
//!
//! A [`GuestEngine`] owns one Wasmtime engine with fuel and epoch interruption enabled.
//! Each [`GuestInstance`] has its own store, memory limit and an empty linker: a
//! component that imports anything the host has not granted fails to instantiate. A
//! trap poisons only its own instance; the engine and other instances keep running.
//!
//! Without the default `wasmtime` feature the crate keeps its types, grants and network
//! rules but has no engine: [`GuestEngine::compile`] refuses every component with
//! [`GuestError::Engine`], so no package node can load. That build reaches targets
//! Wasmtime does not support, such as a browser.
//!
//! This crate is a host boundary. Graph-core crates never depend on it, and no
//! Wasmtime type is part of the graph model.
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used))]
#![cfg_attr(
    not(feature = "wasmtime"),
    allow(
        unreachable_code,
        unused_variables,
        dead_code,
        reason = "without an engine, every path past compiling a component is unreachable"
    )
)]

pub mod access;
#[cfg(feature = "wasmtime")]
mod cancellation;
#[cfg(not(feature = "wasmtime"))]
mod disabled;
#[cfg(feature = "wasmtime")]
mod engine;
mod grants;
#[cfg(feature = "wasmtime")]
mod limits;
mod nodes;
#[cfg(feature = "wasmtime")]
mod plugin;

pub use access::{
    GuestAccess, HttpClient, HttpRequest, HttpResponse, Reach, is_local, is_local_address,
};
#[cfg(feature = "wasmtime")]
pub use cancellation::GuestCancellation;
#[cfg(not(feature = "wasmtime"))]
pub use disabled::{GuestCancellation, GuestComponent, GuestEngine, GuestPlugin};
#[cfg(feature = "wasmtime")]
pub use engine::{GuestComponent, GuestEngine, GuestInstance};
pub use grants::{
    API_VERSION, Grants, GuestNodeError, HEAVY_COMPUTE_FACTOR, MAX_LOG_BYTES, MAX_LOG_ENTRIES,
};
pub use nodes::{
    GuestEffect, GuestLoadError, GuestPackage, GuestSource, MAX_FAULT_TEXT_BYTES,
    PLUGIN_WORLD_PREFIX, WithGuests, guest_effect,
};
#[cfg(feature = "wasmtime")]
pub use plugin::GuestPlugin;

use thiserror::Error;

/// Per-instance resource limits (04 proposals: 64 MiB linear memory, finite fuel).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuestLimits {
    /// Concurrent Wasmtime stores across all components compiled by one engine.
    pub stores: usize,
    /// Linear-memory bytes held by those stores together.
    pub total_memory_bytes: usize,
    /// Table elements held by those stores together.
    pub total_table_elements: usize,
    /// Total linear-memory bytes one instance may grow to.
    pub memory_bytes: usize,
    /// Fuel granted to each call; it is reset, not accumulated, before every call.
    pub fuel_per_call: u64,
    /// Core instances one component instantiation may create.
    pub instances: usize,
    /// Most linear memories in one instance's store.
    pub memories: usize,
    /// Most tables in one instance's store.
    pub tables: usize,
    /// Total table elements across the store, including initial allocations.
    pub table_elements: usize,
    /// Aggregate host-to-guest argument budget before encoding and copying.
    pub input_bytes: usize,
    /// Canonical lifting budget for each guest-to-host import or returned result.
    /// Includes list descriptors and encoded strings, using Wasmtime's nominal
    /// hostcall fuel charge. Separate from execution fuel and retained log limits.
    /// Also bounds the aggregate nominal decoded output values of a plugin call.
    pub transfer_bytes: usize,
    /// Native stack bytes guest code may use before trapping.
    pub max_wasm_stack: usize,
}

impl Default for GuestLimits {
    fn default() -> Self {
        Self {
            stores: 256,
            total_memory_bytes: 512 * 1024 * 1024,
            total_table_elements: 262_144,
            memory_bytes: 64 * 1024 * 1024,
            fuel_per_call: 10_000_000,
            instances: 64,
            memories: 64,
            tables: 64,
            table_elements: 65_536,
            input_bytes: 1024 * 1024,
            transfer_bytes: 1024 * 1024,
            max_wasm_stack: 512 * 1024,
        }
    }
}

/// Why a guest stopped. Static, safe classifications; no guest text is retained.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestTrap {
    Unreachable,
    OutOfFuel,
    Interrupted,
    StackOverflow,
    MemoryOutOfBounds,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum GuestError {
    #[error("the guest engine has reached its store limit")]
    Capacity,
    #[error("the guest engine configuration is invalid")]
    Engine,
    #[error("the component is not a valid component for this engine")]
    Compile,
    #[error("the component imports something the host has not granted")]
    Link,
    #[error("the component has no export with that name and type")]
    Export,
    #[error("the guest trapped: {0:?}")]
    Trap(GuestTrap),
    #[error("the guest instance trapped earlier and can no longer be called")]
    Poisoned,
    #[error("a host value does not have its declared type")]
    InputContract,
    #[error("the guest returned values or an error outside the interface contract")]
    OutputContract,
}

impl GuestError {
    pub const fn message_key(self) -> &'static str {
        match self {
            Self::Capacity => "core/guest-capacity",
            Self::Engine => "core/guest-engine",
            Self::Compile => "core/guest-compile",
            Self::Link => "core/guest-link",
            Self::Export => "core/guest-export",
            Self::Trap(_) => "core/guest-trap",
            Self::Poisoned => "core/guest-poisoned",
            Self::InputContract => "core/guest-input-contract",
            Self::OutputContract => "core/guest-output-contract",
        }
    }
}
