//! What a package may reach and how its node errors look. These are plain data and stay
//! available when the crate is built without its Wasm engine.

/// The host API version offered through `host.api-version` (04 SDK surface).
pub const API_VERSION: (u16, u16) = (1, 1);
/// Largest number of retained log entries per instance; later entries are dropped.
pub const MAX_LOG_ENTRIES: usize = 64;
/// Longest retained log entry in bytes; longer entries are cut at a character boundary.
pub const MAX_LOG_BYTES: usize = 1024;

/// Host capabilities granted to one instance. `host` is always linked; every other
/// import is linked only when granted, so an ungranted import fails instantiation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Grants {
    pub log: bool,
    /// Read and write files in the package's own data directory.
    pub files: bool,
    /// Send HTTPS requests through the application's network client.
    pub http: bool,
    /// Send HTTP or HTTPS requests to this computer and the local network
    /// ([`is_local`](crate::access::is_local)) through the application's network client.
    pub http_local: bool,
    /// Heavy compute: each call gets [`HEAVY_COMPUTE_FACTOR`] times the engine's fuel
    /// and transfer limits. Memory limits stay those of the engine.
    pub compute: bool,
    /// Send messages on the WebSocket connection the node's settings name, through the
    /// host's own session (1.1).
    pub websocket: bool,
}

/// How many times the per-call fuel and transfer limits a `compute` grant gives.
pub const HEAVY_COMPUTE_FACTOR: u32 = 16;

impl Grants {
    /// Whether the `http` import is linked: either network grant.
    pub const fn links_http(self) -> bool {
        self.http || self.http_local
    }

    /// Each grant with its manifest `permissions` name, in a fixed order.
    pub const fn named(self) -> [(&'static str, bool); 6] {
        [
            ("log", self.log),
            ("files", self.files),
            ("http", self.http),
            ("http-local", self.http_local),
            ("compute", self.compute),
            ("websocket", self.websocket),
        ]
    }

    /// Gives the grant with this manifest name; `false` when no grant has it.
    pub fn grant(&mut self, name: &str) -> bool {
        let field = match name {
            "log" => &mut self.log,
            "files" => &mut self.files,
            "http" => &mut self.http,
            "http-local" => &mut self.http_local,
            "compute" => &mut self.compute,
            "websocket" => &mut self.websocket,
            _ => return false,
        };
        *field = true;
        true
    }

    /// Every grant that is in both.
    #[must_use]
    pub const fn within(self, allowed: Self) -> Self {
        Self {
            log: self.log && allowed.log,
            files: self.files && allowed.files,
            http: self.http && allowed.http,
            http_local: self.http_local && allowed.http_local,
            compute: self.compute && allowed.compute,
            websocket: self.websocket && allowed.websocket,
        }
    }
}

/// The optional export of a package that contributes trigger nodes (1.1).
#[cfg_attr(not(feature = "wasmtime"), allow(dead_code))]
pub(crate) const EVENTS_INTERFACE: &str = "orange:expansion/events@1.1.0";

/// A node failure reported by the guest, with checked namespaced identifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuestNodeError {
    pub code: String,
    pub message_key: String,
}
