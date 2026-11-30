use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use orange_ui_controls::color_picker::PaletteHistory;

pub(super) fn path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("ORANGE_GALLERY_COLOR_HISTORY") {
        return (!path.is_empty()).then(|| PathBuf::from(path));
    }
    state_path("gallery-colors.txt")
}

pub(super) fn state_path(name: &str) -> Option<PathBuf> {
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state"))
            })
    };
    base.map(|base| base.join("OrangeEditor").join(name))
}

pub(super) fn read(path: &Path) -> PaletteHistory {
    let mut text = String::new();
    if let Ok(file) = fs::File::open(path) {
        let _ = file.take(1024).read_to_string(&mut text);
    }
    let parse = |group| {
        text.lines()
            .find_map(|line| line.strip_prefix(group))
            .into_iter()
            .flat_map(str::split_ascii_whitespace)
            .filter(|token| token.len() == 8)
            .filter_map(|token| u32::from_str_radix(token, 16).ok().map(u32::to_be_bytes))
            .take(16)
            .collect()
    };
    PaletteHistory {
        recent: parse("recent "),
        favorites: parse("favorites "),
    }
}

pub(super) fn save(path: &Path, history: &PaletteHistory) -> std::io::Result<()> {
    write_state(path, |file| {
        for (group, colors) in [
            ("recent", &history.recent),
            ("favorites", &history.favorites),
        ] {
            write!(file, "{group}")?;
            for &color in colors {
                write!(file, " {:08X}", u32::from_be_bytes(color))?;
            }
            writeln!(file)?;
        }
        Ok(())
    })
}

pub(super) fn write_state(
    path: &Path,
    write: impl FnOnce(&mut fs::File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    if let Some(parent) = path.parent().filter(|path| !path.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create(&temp)?;
    write(&mut file)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp, path)
}

#[cfg(test)]
#[test]
fn round_trips_both_swatch_lists() {
    let path = std::env::temp_dir().join(format!(
        "orange-gallery-swatches-{}.txt",
        std::process::id()
    ));
    let first = PaletteHistory {
        recent: vec![[34, 56, 78, 255]],
        favorites: vec![[12, 20, 31, 112]],
    };
    save(&path, &first).unwrap();
    assert_eq!(read(&path), first);
    let second = PaletteHistory {
        recent: Vec::new(),
        favorites: first.favorites,
    };
    save(&path, &second).unwrap();
    assert_eq!(read(&path), second);
    fs::remove_file(path).unwrap();
}
