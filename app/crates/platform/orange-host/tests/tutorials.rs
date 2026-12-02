//! The example graphs the tutorials build, run the way the tutorials tell readers to.
use orange_host::{Host, HostOptions, NodeId, Value, VariableId};
use orange_testkit::until;

const THERMOSTAT: &str =
    include_str!("../../../apps/orange-cli/graphs/thermostat-with-branch.json");
const WEATHER: &str = include_str!("../../../apps/orange-cli/graphs/weather-from-json.json");
const PLANT: &str = include_str!("../../../apps/orange-cli/graphs/plant-watering.json");

/// The ID a graph file gives the node or variable with this name.
fn named<T: std::str::FromStr>(text: &str, list: &str, name: &str) -> T {
    let graph: serde_json::Value = serde_json::from_str(text).unwrap();
    let id = graph[list]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["name"] == name)
        .unwrap_or_else(|| panic!("no {list} named {name}"))["id"]
        .as_str()
        .unwrap()
        .to_owned();
    id.parse().ok().unwrap()
}

struct Tutorial {
    host: Host,
    flow: orange_host::FlowId,
    text: &'static str,
}

impl Tutorial {
    fn open(text: &'static str) -> Self {
        let (mut host, _events) = Host::new(HostOptions::default()).unwrap();
        assert!(
            host.check(text).unwrap().is_empty(),
            "{:?}",
            host.check(text)
        );
        let flow = host.open(text).unwrap();
        Self { host, flow, text }
    }

    fn fire(&self, entry: &str) {
        let node: NodeId = named(self.text, "nodes", entry);
        self.host.trigger(self.flow, node, None).unwrap();
    }

    fn read(&self, variable: &str) -> Option<Value> {
        let id: VariableId = named(self.text, "variables", variable);
        self.host.variable_value(self.flow, id).unwrap()
    }

    fn until(&self, variable: &str, value: &Value) {
        until(variable, || self.read(variable).as_ref() == Some(value));
    }
}

impl Drop for Tutorial {
    fn drop(&mut self) {
        let _ = self.host.close(self.flow);
    }
}

#[test]
fn the_thermostat_turns_heating_on_below_19_and_off_again() {
    let tutorial = Tutorial::open(THERMOSTAT);
    assert_eq!(tutorial.read("Temperature"), Some(Value::I64(20)));
    tutorial.fire("Colder");
    tutorial.until("Temperature", &Value::I64(19));
    tutorial.until("Heating", &Value::Bool(false));
    tutorial.fire("Colder");
    tutorial.until("Temperature", &Value::I64(18));
    tutorial.until("Heating", &Value::Bool(true));
    tutorial.fire("Warmer");
    tutorial.until("Temperature", &Value::I64(19));
    tutorial.until("Heating", &Value::Bool(false));
}

#[test]
fn the_weather_report_reads_nested_json_and_advises() {
    let tutorial = Tutorial::open(WEATHER);
    tutorial.fire("Read the report");
    tutorial.until(
        "Advice",
        &Value::Str(std::sync::Arc::new("Hot: stay in the shade".into())),
    );
    assert_eq!(
        tutorial.read("City"),
        Some(Value::Str(std::sync::Arc::new("Lima".into())))
    );
    assert_eq!(tutorial.read("Temperature"), Some(Value::F64(31.5)));
}

#[test]
fn the_garden_waters_dry_soil_in_three_pulses_and_stops_when_wet() {
    let tutorial = Tutorial::open(PLANT);
    // Moist soil: the timer reads it and leaves the pump off.
    tutorial.until("Moisture", &Value::I64(45));
    assert_eq!(tutorial.read("Waterings"), Some(Value::I64(0)));
    tutorial.fire("Soil dries out");
    tutorial.until("Moisture", &Value::I64(18));
    tutorial.until("Pulses", &Value::I64(3));
    assert!(matches!(tutorial.read("Waterings"), Some(Value::I64(1..))));
    tutorial.fire("Rain falls");
    tutorial.until("Moisture", &Value::I64(70));
    tutorial.until("Pump on", &Value::Bool(false));
    let waterings = tutorial.read("Waterings");
    std::thread::sleep(std::time::Duration::from_millis(1_200));
    assert_eq!(
        tutorial.read("Waterings"),
        waterings,
        "wet soil is not watered"
    );
}
