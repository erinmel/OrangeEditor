//! Loads native plugin libraries: dynamic libraries built on `orange-sdk` that export a
//! [`ServicePackage`] with `orange_sdk::export_plugin!`.
//!
//! An application calls [`load`] or [`load_directory`] when it starts and passes the
//! packages to its host with the ones it was built with. From there a loaded package
//! is an ordinary service package: its nodes, triggers and connection kinds work like
//! built-in ones.
//!
//! # What this does not protect against
//!
//! A native plugin is machine code running inside the application with all of its
//! rights: files, network, devices, memory. Nothing here limits or inspects it. It is
//! installed at the user's own risk, like any program they choose to run.
//!
//! The library and the application exchange Rust types directly, and Rust has no
//! stable binary interface. [`load`] therefore refuses a library unless it reports the
//! same SDK revision, compiler and target as the application ([`ABI`]).
//! That check cannot see dependency versions or features: a plugin must be built
//! against the application's lockfile, or behavior is undefined. A panic inside a
//! plugin ends the application. A loaded library stays loaded until the process ends.
//!
//! Both sides free memory the other allocated: the application frees the
//! [`ServicePackage`] box a plugin returns, and strings, vectors and values cross in
//! both directions. A plugin must therefore use the application's allocator, which is
//! the system allocator Rust uses by default. A plugin that declares its own
//! `#[global_allocator]` makes every such free undefined behavior, and the ABI check
//! cannot detect it.
// Product code reports failures as typed errors; each remaining panic is a documented
// internal invariant (10, "Panic policy").
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used))]

use libloading::Library;
use orange_sdk::{ABI, ABI_SYMBOL, PACKAGE_SYMBOL, ServicePackage};
use std::ffi::{CStr, c_char, c_void};
use std::path::{Path, PathBuf};

/// Why a library was not loaded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum LoadError {
    /// The operating system could not load the file as a library.
    #[error("the library could not be opened: {0}")]
    Open(String),
    /// The library does not export the plugin symbols.
    #[error("the library is not an OrangeEditor plugin")]
    NotAPlugin,
    /// The library was built with another SDK revision, compiler or target.
    #[error("the plugin was built for `{found}`, and this application needs `{expected}`")]
    Abi {
        /// What this application was built with.
        expected: String,
        /// What the library reports.
        found: String,
    },
    /// The library's package function returned nothing.
    #[error("the plugin returned no package")]
    NoPackage,
    /// The directory could not be read.
    #[error("the plugin directory could not be read: {0}")]
    Directory(String),
}

type AbiFn = unsafe extern "C" fn() -> *const c_char;
type PackageFn = unsafe extern "C" fn() -> *mut c_void;

/// Loads one plugin library and returns the package it exports.
///
/// Loading runs the library's initializers, and the returned package's code is the
/// library's: see the crate documentation for what that implies.
pub fn load(path: &Path) -> Result<ServicePackage, LoadError> {
    // SAFETY: loading a library runs its initializers, which this crate cannot make
    // safe; the caller chose to run this file as a plugin (crate documentation).
    #[allow(unsafe_code)]
    let library =
        unsafe { Library::new(path) }.map_err(|error| LoadError::Open(error.to_string()))?;

    // SAFETY: the symbol is only read as a function pointer here. Its signature is
    // fixed by `export_plugin!` and takes no arguments, so calling a function of that
    // name from a library that is not a plugin is the residual risk of loading it.
    #[allow(unsafe_code)]
    let found = unsafe {
        let abi = library
            .get::<AbiFn>(ABI_SYMBOL)
            .map_err(|_| LoadError::NotAPlugin)?;
        let text = abi();
        if text.is_null() {
            return Err(LoadError::NotAPlugin);
        }
        // `export_plugin!` returns a pointer to a NUL-terminated constant.
        CStr::from_ptr(text).to_owned()
    };
    if found.as_c_str() != ABI {
        return Err(LoadError::Abi {
            expected: ABI.to_string_lossy().into_owned(),
            found: found.to_string_lossy().into_owned(),
        });
    }

    // SAFETY: the ABI text matched, so the library was built with this SDK revision,
    // compiler and target, and `orange_plugin_package` returns `Box<ServicePackage>`
    // as a raw pointer whose ownership passes to the caller.
    #[allow(unsafe_code)]
    let package = unsafe {
        let package = library
            .get::<PackageFn>(PACKAGE_SYMBOL)
            .map_err(|_| LoadError::NotAPlugin)?;
        let raw = package().cast::<ServicePackage>();
        if raw.is_null() {
            return Err(LoadError::NoPackage);
        }
        *Box::from_raw(raw)
    };
    // The package holds code and data of the library for as long as it lives, and
    // flows may keep parts of it beyond that. The library is never unloaded.
    std::mem::forget(library);
    Ok(package)
}

/// Puts a newer build of a plugin library beside the one in use, to be loaded at the
/// next start: writes `library` as `<id>-<version>` with the platform's library
/// extension in the directory of `current`, and renames `current` by appending
/// `.replaced` so [`load_directory`] no longer picks it up. A library in use can be
/// renamed but not overwritten, which is why the new build gets its own name. The
/// caller has already checked that `library` is the announced file.
pub fn replace(
    current: &Path,
    id: &str,
    version: &str,
    library: &[u8],
) -> Result<PathBuf, LoadError> {
    let failed = |error: std::io::Error| LoadError::Directory(format!("{:?}", error.kind()));
    let plain = |text: &str| {
        !text.is_empty()
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
    };
    let directory = current
        .parent()
        .filter(|_| plain(id) && plain(version))
        .ok_or_else(|| LoadError::Directory("InvalidInput".into()))?;
    let name = format!("{id}-{version}.{}", std::env::consts::DLL_EXTENSION);
    let new = directory.join(&name);
    let temporary = directory.join(format!("{name}.tmp"));
    std::fs::write(&temporary, library).map_err(failed)?;
    if new != current {
        let mut retired = current.as_os_str().to_owned();
        retired.push(".replaced");
        std::fs::rename(current, PathBuf::from(retired)).map_err(failed)?;
    }
    std::fs::rename(&temporary, &new).map_err(failed)?;
    Ok(new)
}

/// The library files of a directory, in file-name order, without loading them: files
/// with the platform's library extension (`.dll`, `.so`, `.dylib`).
pub fn libraries(directory: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut libraries: Vec<PathBuf> = std::fs::read_dir(directory)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|extension| extension == std::env::consts::DLL_EXTENSION)
        })
        .collect();
    libraries.sort();
    Ok(libraries)
}

/// One library of a directory and what loading it gave.
pub type Loaded = (PathBuf, Result<ServicePackage, LoadError>);

/// Loads every library in a directory, in file-name order: files with the platform's
/// library extension (`.dll`, `.so`, `.dylib`). Other files are ignored. Each library
/// is reported with its own result, so one bad plugin does not hide the others.
pub fn load_directory(directory: &Path) -> Result<Vec<Loaded>, LoadError> {
    let libraries = libraries(directory)
        .map_err(|error| LoadError::Directory(format!("{:?}", error.kind())))?;
    Ok(libraries
        .into_iter()
        .map(|path| {
            let loaded = load(&path);
            (path, loaded)
        })
        .collect())
}
