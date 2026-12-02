//! The engine's stand-ins when the crate is built without Wasmtime. The engine starts
//! and reports its limits, but compiles nothing, so no component, plugin or
//! component or plugin can exist: those types have no values.

use crate::access::GuestAccess;
use crate::grants::{Grants, GuestNodeError};
use crate::{GuestError, GuestLimits};
use orange_model::Value;
use orange_model::id::TypeExpr;
use orange_model::types::TypeRegistry;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// An engine that refuses every component.
#[derive(Debug, Clone)]
pub struct GuestEngine {
    limits: GuestLimits,
}

impl GuestEngine {
    pub fn new(limits: GuestLimits) -> Result<Self, GuestError> {
        Ok(Self { limits })
    }

    pub fn limits(&self) -> GuestLimits {
        self.limits
    }

    /// Always refuses: this build has no Wasm engine.
    pub fn compile(&self, _bytes: &[u8]) -> Result<GuestComponent, GuestError> {
        Err(GuestError::Engine)
    }

    /// Nothing runs, so there is nothing to interrupt.
    pub fn interrupt(&self) {}

    /// Nothing runs, so there is no clock to advance.
    pub fn advance_epoch(&self) {}
}

/// A compiled component. This build never has one.
#[derive(Debug, Clone)]
pub enum GuestComponent {}

/// Stops one instance. With no instances in this build it only records the request.
#[derive(Debug, Clone, Default)]
pub struct GuestCancellation(Arc<AtomicBool>);

impl GuestCancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// An instantiated plugin. This build never has one.
#[derive(Debug)]
pub enum GuestPlugin {}

impl GuestPlugin {
    pub fn new(component: &GuestComponent, _grants: Grants) -> Result<Self, GuestError> {
        match *component {}
    }

    pub fn with_access(
        component: &GuestComponent,
        _grants: Grants,
        _access: GuestAccess,
    ) -> Result<Self, GuestError> {
        match *component {}
    }

    pub fn evaluate(
        &mut self,
        _types: &TypeRegistry,
        _definition: &str,
        _inputs: &[(TypeExpr, Value)],
        _outputs: &[TypeExpr],
    ) -> Result<Result<Vec<Value>, GuestNodeError>, GuestError> {
        match *self {}
    }

    pub fn set_settings(&mut self, _settings: String) {
        match *self {}
    }

    pub fn set_session(&mut self, _session: Option<Arc<dyn orange_sdk::Session>>) {
        match *self {}
    }

    pub fn execute(
        &mut self,
        _types: &TypeRegistry,
        _definition: &str,
        _inputs: &[(TypeExpr, Value)],
        _outputs: &[TypeExpr],
    ) -> Result<Result<Vec<Value>, GuestNodeError>, GuestError> {
        match *self {}
    }

    pub fn receives_events(&mut self) -> bool {
        match *self {}
    }

    pub fn receive(
        &mut self,
        _types: &TypeRegistry,
        _definition: &str,
        _message: &orange_sdk::Message,
        _outputs: &[TypeExpr],
    ) -> Result<Result<Option<Vec<Value>>, GuestNodeError>, GuestError> {
        match *self {}
    }

    pub fn is_poisoned(&self) -> bool {
        match *self {}
    }

    pub fn cancellation(&self) -> GuestCancellation {
        match *self {}
    }

    pub fn take_log(&mut self) -> Vec<String> {
        match *self {}
    }
}
