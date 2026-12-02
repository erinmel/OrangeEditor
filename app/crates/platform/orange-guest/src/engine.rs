//! The Wasmtime engine, compiled components and plain instances.

use crate::limits::{Aggregate, InstanceLimits};
use crate::{GuestCancellation, GuestError, GuestLimits, GuestTrap};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use wasmtime::component::{Component, ComponentNamedList, Instance, Lift, Linker, Lower};
use wasmtime::{Config, Engine, Store, Trap};

pub(crate) fn classify(error: &wasmtime::Error) -> GuestError {
    GuestError::Trap(match error.downcast_ref::<Trap>() {
        Some(Trap::UnreachableCodeReached) => GuestTrap::Unreachable,
        Some(Trap::OutOfFuel) => GuestTrap::OutOfFuel,
        Some(Trap::Interrupt) => GuestTrap::Interrupted,
        Some(Trap::StackOverflow) => GuestTrap::StackOverflow,
        Some(Trap::MemoryOutOfBounds) => GuestTrap::MemoryOutOfBounds,
        _ => GuestTrap::Other,
    })
}

/// One compilation engine shared by every instance it creates.
#[derive(Clone)]
pub struct GuestEngine {
    pub(crate) engine: Engine,
    pub(crate) limits: GuestLimits,
    pub(crate) broadcast: Arc<AtomicU64>,
    pub(crate) aggregate: Arc<std::sync::Mutex<Aggregate>>,
}

impl std::fmt::Debug for GuestEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuestEngine")
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

impl GuestEngine {
    pub fn new(limits: GuestLimits) -> Result<Self, GuestError> {
        let mut config = Config::new();
        config
            .consume_fuel(true)
            .epoch_interruption(true)
            .max_wasm_stack(limits.max_wasm_stack)
            .wasm_component_model(true);
        let engine = Engine::new(&config).map_err(|_| GuestError::Engine)?;
        Ok(Self {
            engine,
            limits,
            broadcast: Arc::new(AtomicU64::new(0)),
            aggregate: Arc::default(),
        })
    }

    pub fn limits(&self) -> GuestLimits {
        self.limits
    }

    /// Validates and compiles a component binary (or, when the host enables Wasmtime's
    /// `wat` feature, component text). Never loads precompiled native code.
    pub fn compile(&self, bytes: &[u8]) -> Result<GuestComponent, GuestError> {
        let component = Component::new(&self.engine, bytes).map_err(|_| GuestError::Compile)?;
        Ok(GuestComponent {
            engine: self.clone(),
            component: Arc::new(component),
        })
    }

    /// Requests engine-wide interruption and wakes epoch checks. The host must
    /// continue [`Self::advance_epoch`] while calls run, including deadline-renewal
    /// races. Use an instance's [`GuestCancellation`] to select only that instance.
    pub fn interrupt(&self) {
        self.broadcast.fetch_add(1, Ordering::SeqCst);
        self.engine.increment_epoch();
    }

    /// Advance Wasmtime's coarse interruption clock without cancelling a guest.
    /// Drive periodically from the host while guest calls are executing on workers;
    /// the cadence is host policy, not a wall-time cancellation guarantee. This
    /// crate starts no background ticker. Epochs cannot preempt blocked host imports.
    pub fn advance_epoch(&self) {
        self.engine.increment_epoch();
    }
}

/// A compiled component, shareable across instances.
#[derive(Clone)]
pub struct GuestComponent {
    pub(crate) engine: GuestEngine,
    pub(crate) component: Arc<Component>,
}

impl std::fmt::Debug for GuestComponent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuestComponent").finish_non_exhaustive()
    }
}

struct HostState {
    limits: InstanceLimits,
}

/// One isolated instance with its own store and limits.
pub struct GuestInstance {
    store: Store<HostState>,
    instance: Instance,
    fuel: u64,
    poisoned: bool,
    cancellation: GuestCancellation,
}

impl std::fmt::Debug for GuestInstance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuestInstance")
            .field("poisoned", &self.poisoned)
            .finish_non_exhaustive()
    }
}

impl GuestInstance {
    /// Instantiates with no granted imports. Instantiation itself runs under the same
    /// fuel and epoch limits as a call.
    pub fn new(component: &GuestComponent) -> Result<Self, GuestError> {
        let limits = component.engine.limits;
        let mut store = Store::new(
            &component.engine.engine,
            HostState {
                limits: InstanceLimits::new(limits, &component.engine.aggregate)?,
            },
        );
        store.limiter(|state| &mut state.limits);
        store.set_hostcall_fuel(limits.transfer_bytes);
        let cancellation = GuestCancellation::install(&component.engine, &mut store)?;
        store
            .set_fuel(limits.fuel_per_call)
            .map_err(|_| GuestError::Engine)?;
        let linker = Linker::<HostState>::new(&component.engine.engine);
        let instance = linker
            .instantiate(&mut store, &component.component)
            .map_err(|error| match error.downcast_ref::<Trap>() {
                Some(_) => classify(&error),
                None => GuestError::Link,
            })?;
        Ok(Self {
            store,
            instance,
            fuel: limits.fuel_per_call,
            poisoned: false,
            cancellation,
        })
    }

    /// Calls an exported function with Wasmtime-typed parameters and results. Fuel is
    /// reset first and the epoch deadline renewed, so each call has the same budget.
    pub fn call<Params, Results>(
        &mut self,
        export: &str,
        params: Params,
    ) -> Result<Results, GuestError>
    where
        Params: ComponentNamedList + Lower,
        Results: ComponentNamedList + Lift,
    {
        if self.poisoned {
            return Err(GuestError::Poisoned);
        }
        if self.cancellation.is_cancelled() {
            self.poisoned = true;
            return Err(GuestError::Trap(GuestTrap::Interrupted));
        }
        let func = self
            .instance
            .get_typed_func::<Params, Results>(&mut self.store, export)
            .map_err(|_| GuestError::Export)?;
        self.store
            .set_fuel(self.fuel)
            .map_err(|_| GuestError::Engine)?;
        if let Err(error) = self.cancellation.arm(&mut self.store) {
            self.poisoned = true;
            return Err(error);
        }
        func.call(&mut self.store, params).map_err(|error| {
            self.poisoned = true;
            classify(&error)
        })
    }

    pub fn is_poisoned(&self) -> bool {
        self.poisoned
    }
    /// Clone a handle for this instance only; it remains terminal across calls.
    pub fn cancellation(&self) -> GuestCancellation {
        self.cancellation.clone()
    }

    /// Fuel left after the last call.
    pub fn remaining_fuel(&self) -> u64 {
        self.store.get_fuel().unwrap_or(0)
    }
}
