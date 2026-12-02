//! `orange new plugin`: a ready-to-build native plugin crate with one node, so a plugin
//! author starts from code that loads instead of from a blank file.
use crate::commands::{Done, Stop};
use std::path::Path;

/// The toolchain the application is built with. A native plugin must use the same one.
const TOOLCHAIN: &str = include_str!("../../../../../rust-toolchain.toml");
/// The application's lockfile. Cargo drops what the plugin does not use and keeps the
/// rest at the application's exact versions, which a native plugin needs.
const LOCKFILE: &str = include_str!("../../../../../Cargo.lock");

pub(crate) fn new(words: &[String]) -> Done {
    let [kind, id, directory] = words else {
        return Err(Stop::Usage(
            "new needs a kind (plugin), a package ID and a directory".into(),
        ));
    };
    if kind != "plugin" {
        return Err(Stop::Usage(format!(
            "unknown kind `{kind}`; `orange new plugin` makes a native plugin crate"
        )));
    }
    let files = plugin_files(id, env!("CARGO_PKG_VERSION"))?;
    let directory = Path::new(directory);
    if directory
        .read_dir()
        .is_ok_and(|mut entries| entries.next().is_some())
    {
        return Err(Stop::Failed(format!(
            "{}: the directory is not empty",
            directory.display()
        )));
    }
    for (path, text) in &files {
        let path = directory.join(path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        std::fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    println!(
        "made plugin {id} in {}; build it with `cargo build --release` there",
        directory.display()
    );
    Ok(())
}

/// The crate's files, by path inside it, for package `id` built against this version of
/// the SDK.
pub(crate) fn plugin_files(id: &str, version: &str) -> Result<Vec<(String, String)>, Stop> {
    let id: orange_host::PackageId = id.parse().map_err(|_| {
        Stop::Usage(format!(
            "`{id}` is not a package ID such as org.example.tools"
        ))
    })?;
    let id = id.as_str();
    let last = id.rsplit('.').next().unwrap_or(id);
    let crate_name = format!("{}-plugin", last.replace('_', "-"));
    // Fluent message IDs are message keys with `/`, `.` and `_` written as `-`.
    let key = id.replace(['.', '_'], "-");
    let fill = |template: &str| {
        template
            .replace("{ID}", id)
            .replace("{CRATE}", &crate_name)
            .replace("{VERSION}", version)
            .replace("{KEY}", &key)
    };
    Ok(vec![
        ("Cargo.toml".into(), fill(CARGO_TOML)),
        ("rust-toolchain.toml".into(), TOOLCHAIN.to_owned()),
        ("Cargo.lock".into(), LOCKFILE.to_owned()),
        ("src/lib.rs".into(), fill(LIB_RS)),
        ("locales/es/nodes.ftl".into(), fill(SPANISH)),
        ("README.md".into(), fill(README)),
        (".gitignore".into(), "/target\n".into()),
    ])
}

const CARGO_TOML: &str = r#"[package]
name = "{CRATE}"
description = "OrangeEditor plugin {ID}"
version = "0.1.0"
edition = "2024"
publish = false

[lib]
crate-type = ["cdylib"]

[dependencies]
# Build with the same OrangeEditor release, compiler and lockfile as the application
# that loads the plugin: a Rust plugin library has no stable ABI.
orange-sdk = { git = "https://github.com/erinmel/OrangeEditor", tag = "v{VERSION}" }

# `export_plugin!` exports unmangled symbols; the rest of the crate stays safe.
[lints.rust]
unsafe_code = "deny"
"#;

const LIB_RS: &str = r#"//! The OrangeEditor plugin `{ID}`.
//!
//! It adds one node, `{ID}/greet`, that turns a name into a greeting. To add a node:
//! write its definition (ports and types), implement `ServiceNode` for it, register both
//! with `.node(...)` in `package()`, and give it a Spanish name in
//! `locales/es/nodes.ftl`.
use orange_sdk::{Call, Definition, FaultText, KernelFault, ServiceNode, ServicePackage, Value};
use std::sync::Arc;

/// This plugin's package ID. Every node ID starts with it.
pub const PACKAGE: &str = "{ID}";

const NOT_TEXT: KernelFault = KernelFault {
    code: FaultText::Static("{ID}/Input"),
    message_key: FaultText::Static("{ID}/input-invalid"),
    message: "The name is not text.",
};

#[derive(Debug)]
struct Greet;

impl ServiceNode for Greet {
    fn run(&self, call: &Call<'_>) -> Result<Vec<Value>, KernelFault> {
        let [Value::Str(name)] = call.inputs else {
            return Err(NOT_TEXT);
        };
        Ok(vec![Value::Str(Arc::new(format!("Hello, {name}!")))])
    }
}

fn greet_definition() -> String {
    Definition::node(PACKAGE, "greet", "Greet")
        .category("text", "Text")
        .input("name", "core/string@1")
        .output("greeting", "core/string@1")
        .build()
}

fn package() -> ServicePackage {
    let package = ServicePackage::new(PACKAGE, env!("CARGO_PKG_VERSION"))
        .about("{CRATE}", "Greets by name.")
        .messages("es", include_str!("../locales/es/nodes.ftl"))
        .node(&greet_definition(), Greet);
    match package {
        Ok(package) => package,
        // The definitions are constants of this crate; a mistake shows on first load.
        Err(error) => panic!("invalid plugin definition: {error}"),
    }
}

orange_sdk::export_plugin!(package);
"#;

const SPANISH: &str = "\
# Spanish text for the plugin's nodes. A message ID is the key with `/`, `.` and `_`
# written as `-`: the node `{ID}/greet` is named by `{KEY}-greet-label`.
{KEY}-greet-label = Saludar
{KEY}-category-text = Texto
";

const README: &str = r#"# {ID}

An OrangeEditor native plugin made with `orange new plugin`.

```sh
cargo build --release
orange nodes --plugins target/release     # lists {ID}/greet
```

To use it in the desktop editor, copy the library from `target/release` (`.so`, `.dll`
or `.dylib`) into the `plugins` folder beside the editor's preferences and restart; the
editor asks you to allow it full access first.

It is built for OrangeEditor v{VERSION}: `rust-toolchain.toml` and `Cargo.lock` start
as that release's own, because a native plugin must use the application's compiler
and dependency versions. Add dependencies freely, but don't run `cargo update` on the
ones the SDK shares with the application, and change the `tag` in `Cargo.toml`, the
toolchain and the lockfile together when you move to a newer release.

A native plugin runs with all of the application's rights and is not sandboxed.
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plugin_crate_names_its_package_everywhere() {
        let Ok(files) = plugin_files("org.example.greeter", "1.2.3") else {
            panic!("a valid ID makes a crate");
        };
        let file = |name: &str| {
            files
                .iter()
                .find(|(path, _)| path == name)
                .map(|(_, text)| text.as_str())
                .unwrap_or_default()
        };
        assert!(file("Cargo.toml").contains("name = \"greeter-plugin\""));
        assert!(file("Cargo.toml").contains("tag = \"v1.2.3\""));
        assert!(file("src/lib.rs").contains("pub const PACKAGE: &str = \"org.example.greeter\";"));
        assert!(
            file("locales/es/nodes.ftl").contains("\norg-example-greeter-greet-label = Saludar\n")
        );
        assert!(file("rust-toolchain.toml").contains("channel"));
        assert!(file("Cargo.lock").contains("name = \"orange-sdk\""));
        for (path, text) in &files {
            assert!(!text.contains("{ID}") && !text.contains("{KEY}"), "{path}");
        }
    }

    #[test]
    fn an_invalid_or_reserved_id_is_refused() {
        for id in ["Org.Example", "core", "org..x", "", "org/example"] {
            assert!(plugin_files(id, "1.0.0").is_err(), "{id}");
        }
    }
}
