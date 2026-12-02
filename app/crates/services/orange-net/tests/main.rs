//! The crate's integration tests as one binary: one link instead of one per file, which
//! matters most on Windows. Each file is a module.

mod amqp;
mod connection_smoke;
mod docker_network;
mod http;
mod mqtt;
mod ws;
