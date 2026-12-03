//! The Licenses page of Settings: the host application's own license and the licenses
//! of the software built into it, which those licenses ask a binary to carry.
//!
//! The host supplies the texts through [`Editor::licenses`]; the editor shows them as
//! given. License texts are legal text and stay in their original language; only the
//! page's own words are translated.
use super::*;
use orange_ui_controls::{SPACE_LARGE, SPACE_SMALL};

/// The licenses a host application shows in Settings → Licenses.
///
/// Set [`Editor::licenses`] to show the page; `None` hides it. A host normally
/// generates the third-party part from its dependency graph at build time (the
/// desktop application uses `tools/licenses.mjs`), so it always matches what is
/// compiled in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Licenses {
    /// The application's name, such as `OrangeEditor`.
    pub product: String,
    /// The application's license expression, such as `MIT OR Apache-2.0`.
    pub expression: String,
    /// The texts of the application's own license.
    pub own: Vec<LicenseText>,
    /// The licenses of the software built into the application, each with the
    /// packages it covers.
    pub third_party: Vec<LicenseText>,
}

/// One license text and the packages released under it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LicenseText {
    /// The SPDX identifier, such as `MIT`.
    pub id: String,
    /// The license's name, such as `MIT License`.
    pub name: String,
    /// The full text, shown word for word.
    pub text: String,
    /// The packages this exact text covers; empty for the application's own license.
    pub packages: Vec<LicensedPackage>,
}

/// A third-party package covered by a [`LicenseText`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LicensedPackage {
    pub name: String,
    pub version: String,
    /// Its authors as the package declares them; empty when it declares none.
    pub authors: String,
    /// Where its source code is, such as its repository.
    pub source: String,
}

impl Licenses {
    /// How many third-party packages the page lists. A package under two licenses
    /// (`MIT AND ISC`, say) counts once.
    pub fn package_count(&self) -> usize {
        self.third_party
            .iter()
            .flat_map(|license| &license.packages)
            .map(|package| (&package.name, &package.version))
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    }
}

/// How many package names the collapsed row of a license names before "and N more".
const NAMED_PACKAGES: usize = 3;

impl Editor {
    pub(crate) fn licenses_page(&self, ui: &mut egui::Ui) {
        let Some(licenses) = &self.licenses else {
            return;
        };
        ui.label(tf(
            "licenses-intro",
            &[
                ("product", licenses.product.as_str().into()),
                ("expression", licenses.expression.as_str().into()),
            ],
        ));
        ui.add_space(SPACE_SMALL);
        for (index, license) in licenses.own.iter().enumerate() {
            license_entry(ui, license, ("own", index));
        }
        if licenses.third_party.is_empty() {
            return;
        }
        ui.add_space(SPACE_LARGE);
        ui.label(egui::RichText::new(t("licenses-third-party")).strong());
        ui.weak(tf(
            "licenses-third-party-help",
            &[
                ("product", licenses.product.as_str().into()),
                ("count", i18n::Arg::Number(licenses.package_count() as f64)),
            ],
        ));
        ui.add_space(SPACE_SMALL);
        // One row per license (MIT, Apache-2.0, ...) with its package count. Packages
        // often carry their own copy with their own copyright line, so a license holds
        // one entry per distinct text inside it.
        let mut kinds: Vec<(&str, Vec<(usize, &LicenseText)>)> = Vec::new();
        for (index, license) in licenses.third_party.iter().enumerate() {
            match kinds.iter_mut().find(|(id, _)| *id == license.id) {
                Some((_, texts)) => texts.push((index, license)),
                None => kinds.push((&license.id, vec![(index, license)])),
            }
        }
        for (id, texts) in kinds {
            let count = texts
                .iter()
                .flat_map(|(_, license)| &license.packages)
                .map(|package| (&package.name, &package.version))
                .collect::<std::collections::BTreeSet<_>>()
                .len();
            let header = format!(
                "{} · {}",
                texts[0].1.name,
                tf(
                    "licenses-package-count",
                    &[("count", i18n::Arg::Number(count as f64))]
                )
            );
            egui::CollapsingHeader::new(header)
                .id_salt(("license-kind", id))
                .show(ui, |ui| {
                    for (index, license) in texts {
                        license_entry(ui, license, ("third-party", index));
                    }
                });
        }
    }
}

/// The collapsed row names the license, or for a third-party text its first packages;
/// opened, it lists every package with its authors and source, then the full text.
fn license_entry(ui: &mut egui::Ui, license: &LicenseText, id: (&str, usize)) {
    let header = if license.packages.is_empty() {
        license.name.clone()
    } else {
        let mut names: Vec<&str> = license
            .packages
            .iter()
            .map(|package| package.name.as_str())
            .collect();
        names.dedup();
        let shown = names
            .iter()
            .take(NAMED_PACKAGES)
            .copied()
            .collect::<Vec<_>>()
            .join(", ");
        let more = names.len().saturating_sub(NAMED_PACKAGES);
        if more == 0 {
            shown
        } else {
            tf(
                "licenses-packages-more",
                &[
                    ("names", shown.as_str().into()),
                    ("count", i18n::Arg::Number(more as f64)),
                ],
            )
        }
    };
    egui::CollapsingHeader::new(header)
        .id_salt(id)
        .show(ui, |ui| {
            for package in &license.packages {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{} {}", package.name, package.version))
                            .strong(),
                    );
                    if !package.authors.is_empty() {
                        ui.weak(&package.authors);
                    }
                    ui.hyperlink_to(t("licenses-source"), &package.source);
                });
            }
            if !license.packages.is_empty() {
                ui.add_space(SPACE_SMALL);
            }
            ui.add(
                egui::Label::new(egui::RichText::new(&license.text).monospace())
                    .wrap()
                    .selectable(true),
            );
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(name: &str, version: &str) -> LicensedPackage {
        LicensedPackage {
            name: name.into(),
            version: version.into(),
            authors: String::new(),
            source: format!("https://crates.io/crates/{name}"),
        }
    }

    #[test]
    fn a_package_under_two_licenses_counts_once() {
        let licenses = Licenses {
            third_party: vec![
                LicenseText {
                    id: "MIT".into(),
                    packages: vec![package("icons", "0.2.0"), package("bytes", "1.0.0")],
                    ..LicenseText::default()
                },
                LicenseText {
                    id: "ISC".into(),
                    packages: vec![package("icons", "0.2.0")],
                    ..LicenseText::default()
                },
            ],
            ..Licenses::default()
        };
        assert_eq!(licenses.package_count(), 2);
    }
}
