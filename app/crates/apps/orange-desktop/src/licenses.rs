//! The licenses shown in Settings → Licenses: OrangeEditor's own and those of every
//! third-party crate compiled into this program, which their licenses ask a binary to
//! carry. `licenses/licenses.json` is generated from Cargo.lock by
//! `node tools/licenses.mjs`, and CI fails when it is stale, so the notices built in
//! here always match what is compiled in, on every platform.
use orange_editor_ui::{LicenseText, LicensedPackage, Licenses};
use serde_json::Value;

const LICENSES: &str = include_str!("../licenses/licenses.json");

/// The licenses built into the program.
pub(crate) fn built_in() -> Option<Licenses> {
    parse(LICENSES)
}

fn parse(json: &str) -> Option<Licenses> {
    let value: Value = serde_json::from_str(json).ok()?;
    Some(Licenses {
        product: text(&value, "product"),
        expression: text(&value, "expression"),
        own: texts(&value, "own")?,
        third_party: texts(&value, "third_party")?,
    })
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn texts(value: &Value, key: &str) -> Option<Vec<LicenseText>> {
    value
        .get(key)?
        .as_array()?
        .iter()
        .map(|license| {
            let packages = match license.get("packages") {
                Some(packages) => packages
                    .as_array()?
                    .iter()
                    .map(|package| LicensedPackage {
                        name: text(package, "name"),
                        version: text(package, "version"),
                        authors: text(package, "authors"),
                        source: text(package, "source"),
                    })
                    .collect(),
                None => Vec::new(),
            };
            Some(LicenseText {
                id: text(license, "id"),
                name: text(license, "name"),
                text: text(license, "text"),
                packages,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_licenses_cover_the_program_and_its_dependencies() {
        let licenses = built_in().expect("licenses.json parses");
        assert_eq!(licenses.product, "OrangeEditor");
        assert_eq!(licenses.expression, "MIT OR Apache-2.0");
        let own: Vec<_> = licenses.own.iter().map(|text| text.id.as_str()).collect();
        assert_eq!(own, ["MIT", "Apache-2.0"]);
        assert!(licenses.own.iter().all(|text| text.text.len() > 500));
        for license in &licenses.third_party {
            assert!(
                !license.text.trim().is_empty(),
                "{} has no text",
                license.id
            );
            assert!(
                !license.packages.is_empty(),
                "{} covers nothing",
                license.id
            );
            for package in &license.packages {
                assert!(
                    package.source.starts_with("https://") || package.source.starts_with("http://"),
                    "{} has no source",
                    package.name
                );
            }
        }
        let covers = |name: &str| {
            licenses
                .third_party
                .iter()
                .any(|license| license.packages.iter().any(|package| package.name == name))
        };
        // The window toolkit, the renderer and the MPL-2.0 audio decoder.
        for name in ["egui", "wgpu", "symphonia"] {
            assert!(covers(name), "{name} is not listed");
        }
    }

    #[test]
    fn the_lucide_artwork_keeps_its_real_copyright() {
        let licenses = built_in().expect("licenses.json parses");
        let lucide = licenses
            .third_party
            .iter()
            .find(|license| {
                license.id == "ISC"
                    && license
                        .packages
                        .iter()
                        .any(|package| package.name == "egui-lucide")
            })
            .expect("egui-lucide is listed under ISC");
        assert!(lucide.text.contains("Lucide Icons and Contributors"));
    }

    #[test]
    fn broken_json_shows_no_page_rather_than_an_empty_one() {
        assert_eq!(parse("not json"), None);
        assert_eq!(
            parse(r#"{"product": "X", "own": 3, "third_party": []}"#),
            None
        );
    }
}
