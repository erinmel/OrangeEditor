//! The finished program of the "Drive graphs from a game loop" guide: a scene owned by
//! the program, two nodes that let graphs reach it, and a frame loop that runs the
//! graph without any threads of its own.
//!
//! Run with `cargo run -p orange-host --example game_loop --locked`.
use orange_host::{
    Call, Emitter, FlowEvent, Host, HostOptions, KernelFault, ServiceNode, ServicePackage,
    ServiceSource, Session, Value, VarScope, Variable, VariableId, new_document,
};
use orange_sdk::{Definition, FaultText, Listeners};
use std::collections::BTreeMap;
use std::error::Error;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

// docs:start scene
/// What the program owns: objects with a position, and the graphs listening for keys.
#[derive(Default)]
struct Scene {
    positions: Mutex<BTreeMap<String, [f64; 3]>>,
    keys: Listeners,
}

impl Scene {
    fn position(&self, object: &str) -> [f64; 3] {
        let positions = self
            .positions
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        positions.get(object).copied().unwrap_or_default()
    }

    /// Called by the program when a key goes down: every listening graph fires.
    fn key_pressed(&self, key: &str) {
        self.keys
            .emit(|()| Some(Value::Str(Arc::new(key.to_owned()))));
    }
}
// docs:end scene

// docs:start nodes
const PACKAGE: &str = "org.example.scene";

const NOT_A_MOVE: KernelFault = KernelFault {
    code: FaultText::Static("org.example.scene/Input"),
    message_key: FaultText::Static("org.example.scene/move-invalid"),
    message: "Move object needs an object name and three numbers.",
};

/// The action node: moves one object of the scene by an offset.
struct MoveObject(Arc<Scene>);

impl ServiceNode for MoveObject {
    fn run(&self, call: &Call<'_>) -> Result<Vec<Value>, KernelFault> {
        let [
            Value::Str(object),
            Value::F64(x),
            Value::F64(y),
            Value::F64(z),
        ] = call.inputs
        else {
            return Err(NOT_A_MOVE);
        };
        let mut positions = self
            .0
            .positions
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let position = positions.entry(object.to_string()).or_default();
        for (axis, by) in position.iter_mut().zip([x, y, z]) {
            *axis += by;
        }
        // The node's outputs, in declared order: the new height.
        Ok(vec![Value::F64(position[1])])
    }
}

/// The trigger node: fires each time the program reports a key, with the key's name.
struct OnKey(Arc<Scene>);

impl ServiceSource for OnKey {
    fn start(
        &self,
        _session: Option<Arc<dyn Session>>,
        emitter: Emitter,
    ) -> Result<Box<dyn Send>, String> {
        // Dropping the returned guard, when the flow closes, stops the listening.
        Ok(Listeners::listen(
            Arc::clone(&self.0),
            |scene| &scene.keys,
            (),
            emitter,
        ))
    }
}

fn scene_package(scene: &Arc<Scene>) -> Result<ServicePackage, Box<dyn Error>> {
    let move_object = Definition::node(PACKAGE, "move-object", "Move object")
        .category("scene", "Scene")
        .description("Moves an object of the scene by an offset.")
        .input("object", "core/string@1")
        .input("x", "core/f64@1")
        .input("y", "core/f64@1")
        .input("z", "core/f64@1")
        .output("height", "core/f64@1")
        .build();
    let on_key = Definition::entry(PACKAGE, "on-key", "On key")
        .category("scene", "Scene")
        .description("Fires when a key goes down, with its name.")
        .payload("core/string@1")
        .build();
    Ok(ServicePackage::new(PACKAGE, "1.0.0")
        .about(
            "Scene",
            "Lets graphs move the objects of this program's scene.",
        )
        .node(&move_object, MoveObject(Arc::clone(scene)))?
        .source(&on_key, OnKey(Arc::clone(scene)))?)
}
// docs:end nodes

// docs:start graph
/// Builds the graph a designer would draw: each key press lifts the cube by half a unit
/// and counts the jump.
fn jump_graph(host: &Host) -> Result<(String, VariableId), Box<dyn Error>> {
    let mut draft = host.draft(&new_document()?)?;
    let jumps = host.declare_variable(
        &mut draft,
        &Variable {
            id: None,
            name: "Jumps".to_owned(),
            ty: "core/i64@1".to_owned(),
            scope: VarScope::Run,
            persistent: false,
            initial: Some("0".to_owned()),
        },
    )?;
    let key = host.add_node(&mut draft, "org.example.scene/on-key", [0.0, 0.0])?;
    let lift = host.add_node(&mut draft, "org.example.scene/move-object", [300.0, 0.0])?;
    let count = host.add_node(&mut draft, "core/increment-counter", [600.0, 0.0])?;
    host.set_input(&mut draft, (lift, "object"), Some("cube"))?;
    host.set_input(&mut draft, (lift, "x"), Some("0"))?;
    host.set_input(&mut draft, (lift, "y"), Some("0.5"))?;
    host.set_input(&mut draft, (lift, "z"), Some("0"))?;
    host.set_config(&mut draft, count, &serde_json::json!({"variable": jumps}))?;
    host.connect(&mut draft, (key, "then"), (lift, "in"))?;
    host.connect(&mut draft, (lift, "then"), (count, "in"))?;
    if let Some(problem) = host.problems(&mut draft)?.into_iter().next() {
        return Err(problem.message.into());
    }
    Ok((draft.text()?, jumps.parse()?))
}
// docs:end graph

fn main() -> Result<(), Box<dyn Error>> {
    // docs:start host
    let scene = Arc::new(Scene::default());
    // No effect workers: the graph runs only when the loop pumps it, on this thread.
    let options = HostOptions::default().with_effect_workers(0);
    let (mut host, events) = Host::with_services(options, vec![scene_package(&scene)?])?;
    let (graph, jumps) = jump_graph(&host)?;
    let flow = host.open(&graph)?;
    host.observe(flow, true)?;
    // docs:end host

    // docs:start loop
    let frame = Duration::from_millis(16);
    for tick in 0..30_u32 {
        // 1. Input: the player presses space every tenth frame.
        if tick % 10 == 0 {
            scene.key_pressed("space");
        }
        // 2. Let the graphs work, for a few milliseconds at most.
        let _next = host.pump();
        // 3. Read what changed, without waiting.
        while let Ok(event) = events.try_recv() {
            match event.kind {
                FlowEvent::Variables(changed) => {
                    for (variable, value) in changed {
                        if variable == jumps {
                            println!("frame {tick}: Jumps = {value:?}");
                        }
                    }
                }
                FlowEvent::Fault(error) => return Err(format!("{error:?}").into()),
                _ => {}
            }
        }
        // 4. Draw the scene.
        let [x, y, z] = scene.position("cube");
        if tick % 10 == 0 {
            println!("frame {tick}: cube at ({x:.1}, {y:.1}, {z:.1})");
        }
        std::thread::sleep(frame);
    }
    // docs:end loop

    host.close(flow)?;
    let [_, height, _] = scene.position("cube");
    assert!(
        (height - 1.5).abs() < f64::EPSILON,
        "three jumps lift the cube to 1.5"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    // `cargo test --examples` runs the whole program, so the guide's code keeps working.
    #[test]
    fn the_cube_rises_once_per_key_press() {
        if let Err(error) = super::main() {
            panic!("{error}");
        }
    }
}
