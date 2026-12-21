//! Settings > Appearance: Matugen paths are validated and preserved by the shared settings file.
use super::*;
use serde_json::json;

fn store(name: &str) -> Store {
    let file = std::env::temp_dir().join(format!(
        "echo-matugen-settings-{}-{name}.json",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&file);
    let Value::Object(v) = defaults() else {
        panic!()
    };
    Store {
        file,
        v,
        found: false,
        listening: String::new(),
        sec: "appearance".into(),
        query: String::new(),
        games: vec![],
        usage: vec![],
        total: 0,
        monitors: vec![],
        mics: vec![],
        mic_test: String::new(),
        mic_default: String::new(),
        outs: Default::default(),
    }
}

#[test]
fn maps_matugen_palette_into_echo_theme_tokens() {
    let palette = crate::matugen::parse(&fixture()).unwrap();
    let mapped = super::matugen_vars(&palette.light);
    assert_eq!(mapped.bg_hex, palette.light.bg);
    assert_eq!(mapped.accent_hex, palette.light.accent);
    assert_eq!(mapped.grad.len(), 3);
}

fn fixture() -> Vec<u8> {
    let colors = json!({
        "bg": "#faf9ff", "rail": "#f0eff5", "panel": "#f5f3fa", "panel2": "#efedf4",
        "line": "#797780", "hover": "#e5e2eb", "text": "#191920", "muted": "#47464f",
        "dim": "#777680", "accent": "#6258a8", "accent2": "#655a87", "hi": "#80528d",
        "grad": ["#e5dfff", "#6258a8", "#80528d"], "on_accent": "#ffffff", "on_hi": "#ffffff"
    });
    serde_json::to_vec(&json!({"schema_version": 1, "light": colors, "dark": colors})).unwrap()
}

#[test]
fn selecting_and_clearing_matugen_path_updates_theme_and_cache() {
    crate::matugen::clear();
    let mut s = store("select");
    let palette =
        std::env::temp_dir().join(format!("echo-matugen-palette-{}.json", std::process::id()));
    std::fs::write(&palette, fixture()).unwrap();

    assert_eq!(s.set("theme_matugen_path", palette.to_str().unwrap()), None);
    assert_eq!(s.s("theme"), "matugen");
    assert_eq!(
        s.s("theme_matugen_path"),
        palette.to_string_lossy().to_string()
    );
    let loaded = crate::matugen::current();
    assert!(loaded.is_some());

    std::fs::write(&palette, b"{").unwrap();
    assert!(crate::matugen::reload(palette.to_str().unwrap()).is_err());
    assert_eq!(crate::matugen::current(), loaded);

    assert_eq!(s.set("theme_matugen_path", ""), None);
    assert_eq!(s.s("theme_matugen_path"), "");
    assert_eq!(
        s.s("theme"),
        if cfg!(target_os = "linux") {
            "system"
        } else {
            ""
        }
    );
    assert!(crate::matugen::current().is_none());

    let _ = std::fs::remove_file(&palette);
    let _ = std::fs::remove_file(&s.file);
}

#[test]
fn invalid_matugen_path_does_not_replace_saved_choice() {
    let mut s = store("invalid");
    let old_theme = s.s("theme");
    let missing = std::env::temp_dir().join(format!("echo-no-matugen-{}.json", std::process::id()));

    assert!(s
        .set("theme_matugen_path", missing.to_str().unwrap())
        .is_some());
    assert_eq!(s.s("theme_matugen_path"), "");
    assert_eq!(s.s("theme"), old_theme);

    let _ = std::fs::remove_file(&s.file);
}
