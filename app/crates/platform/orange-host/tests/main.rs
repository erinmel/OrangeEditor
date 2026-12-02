//! The crate's integration tests as one binary: one link instead of one per file, which
//! matters most on Windows, and every module's tests share the harness's thread pool.
//! Each file is a module.

mod authoring_values;
mod bridges;
mod connections;
mod edit;
mod function_lifecycle;
mod host;
mod hostile_documents;
mod live;
mod local_types;
mod organise;
mod port_authority;
mod pumped;
mod replacements;
mod search;
mod streams;
mod tutorials;
mod types;
mod wireless;
mod workspace_events;
