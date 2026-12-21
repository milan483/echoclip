//! Import a Matugen-generated Echo palette. Matugen is deliberately not a runtime dependency:
//! it writes a small, versioned JSON file which Echo validates and loads on request.
use serde_json::Value;
use std::io::Read;
use std::path::Path;
use std::sync::{OnceLock, RwLock};

const MAX_FILE_BYTES: usize = 32 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct PaletteFile {
    pub schema_version: u32,
    pub light: MatugenColors,
    pub dark: MatugenColors,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatugenColors {
    pub bg: String,
    pub rail: String,
    pub panel: String,
    pub panel2: String,
    pub line: String,
    pub hover: String,
    pub text: String,
    pub muted: String,
    pub dim: String,
    pub accent: String,
    pub accent2: String,
    pub hi: String,
    pub grad: [String; 3],
    pub on_accent: String,
    pub on_hi: String,
}

fn current_slot() -> &'static RwLock<Option<PaletteFile>> {
    static CURRENT: OnceLock<RwLock<Option<PaletteFile>>> = OnceLock::new();
    CURRENT.get_or_init(|| RwLock::new(None))
}

fn error(code: &str) -> String {
    let detail = match code {
        "file-too-large" => "file exceeds the 32 KiB limit",
        "invalid-json" => "file is not valid JSON",
        "missing-schema-version" => "schema_version is missing",
        "unsupported-schema-version" => "unsupported schema version",
        "missing-light-palette" => "light palette is missing",
        "missing-dark-palette" => "dark palette is missing",
        "invalid-palette" => "palette must be an object",
        "invalid-gradient" => "grad must contain three valid hex colors",
        "invalid-color" => "one or more required colors are missing or invalid",
        "file-unreadable" => "could not read the selected file",
        "no-file-selected" => "choose a palette file first",
        other => other,
    };
    format!("Matugen: {}", detail)
}

fn valid_hex(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn color(object: &serde_json::Map<String, Value>, key: &str) -> Result<String, String> {
    let value = object
        .get(key)
        .and_then(Value::as_str)
        .filter(|value| valid_hex(value))
        .ok_or_else(|| error("invalid-color"))?;
    Ok(value.to_ascii_lowercase())
}

fn colors(value: &Value) -> Result<MatugenColors, String> {
    let object = value.as_object().ok_or_else(|| error("invalid-palette"))?;
    let gradient = object
        .get("grad")
        .and_then(Value::as_array)
        .filter(|items| items.len() == 3)
        .ok_or_else(|| error("invalid-gradient"))?;
    let gradient = [
        gradient[0]
            .as_str()
            .filter(|v| valid_hex(v))
            .ok_or_else(|| error("invalid-gradient"))?
            .to_ascii_lowercase(),
        gradient[1]
            .as_str()
            .filter(|v| valid_hex(v))
            .ok_or_else(|| error("invalid-gradient"))?
            .to_ascii_lowercase(),
        gradient[2]
            .as_str()
            .filter(|v| valid_hex(v))
            .ok_or_else(|| error("invalid-gradient"))?
            .to_ascii_lowercase(),
    ];

    Ok(MatugenColors {
        bg: color(object, "bg")?,
        rail: color(object, "rail")?,
        panel: color(object, "panel")?,
        panel2: color(object, "panel2")?,
        line: color(object, "line")?,
        hover: color(object, "hover")?,
        text: color(object, "text")?,
        muted: color(object, "muted")?,
        dim: color(object, "dim")?,
        accent: color(object, "accent")?,
        accent2: color(object, "accent2")?,
        hi: color(object, "hi")?,
        grad: gradient,
        on_accent: color(object, "on_accent")?,
        on_hi: color(object, "on_hi")?,
    })
}

/// Parse the documented Echo palette contract. Unknown keys are ignored so compatible
/// additions can be made without changing the schema version.
pub fn parse(bytes: &[u8]) -> Result<PaletteFile, String> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(error("file-too-large"));
    }
    let root: Value = serde_json::from_slice(bytes).map_err(|_| error("invalid-json"))?;
    let version = root
        .get("schema_version")
        .and_then(Value::as_u64)
        .ok_or_else(|| error("missing-schema-version"))?;
    if version != 1 {
        return Err(error("unsupported-schema-version"));
    }

    let light = root
        .get("light")
        .ok_or_else(|| error("missing-light-palette"))?;
    let dark = root
        .get("dark")
        .ok_or_else(|| error("missing-dark-palette"))?;

    Ok(PaletteFile {
        schema_version: 1,
        light: colors(light)?,
        dark: colors(dark)?,
    })
}

/// Read at most 32 KiB + 1 byte; a large or malformed file never reaches the active palette.
pub fn load(path: &Path) -> Result<PaletteFile, String> {
    let file = std::fs::File::open(path).map_err(|_| error("file-unreadable"))?;
    let mut bytes = Vec::with_capacity(MAX_FILE_BYTES + 1);
    file.take((MAX_FILE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| error("file-unreadable"))?;
    parse(&bytes)
}

/// Replace the cached palette only after a complete successful parse.
pub fn reload(path: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err(error("no-file-selected"));
    }
    let palette = load(Path::new(path))?;
    set_current(palette);
    Ok(())
}

/// Store an already validated palette. Invalid data never reaches this function.
pub fn set_current(palette: PaletteFile) {
    *current_slot().write().unwrap_or_else(|e| e.into_inner()) = Some(palette);
}

/// Load the saved path on first use. A missing or invalid file leaves the cache empty;
/// callers then use Echo's normal system theme.
pub fn load_if_empty(path: &str) {
    if current().is_none() && !path.trim().is_empty() {
        let _ = reload(path);
    }
}

pub fn current() -> Option<PaletteFile> {
    current_slot()
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

pub fn clear() {
    *current_slot().write().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn color_set(bg: &str) -> Value {
        json!({
            "bg": bg,
            "rail": "#101010",
            "panel": "#202020",
            "panel2": "#303030",
            "line": "#404040",
            "hover": "#505050",
            "text": "#f0f0f0",
            "muted": "#d0d0d0",
            "dim": "#a0a0a0",
            "accent": "#6750a4",
            "accent2": "#625b71",
            "hi": "#7d5260",
            "grad": ["#6750a4", "#625b71", "#7d5260"],
            "on_accent": "#ffffff",
            "on_hi": "#ffffff"
        })
    }

    fn fixture() -> Vec<u8> {
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "light": color_set("#faf9ff"),
            "dark": color_set("#11111b")
        }))
        .unwrap()
    }

    #[test]
    fn parses_both_schemes_and_normalizes_hex() {
        let parsed = parse(&fixture()).unwrap();
        assert_eq!(parsed.schema_version, 1);
        assert_eq!(parsed.light.bg, "#faf9ff");
        assert_eq!(parsed.dark.bg, "#11111b");
        assert_eq!(parsed.dark.grad[1], "#625b71");
    }

    #[test]
    fn rejects_unknown_schema_versions() {
        let mut value: Value = serde_json::from_slice(&fixture()).unwrap();
        value["schema_version"] = json!(2);
        assert_eq!(
            parse(&serde_json::to_vec(&value).unwrap()).unwrap_err(),
            error("unsupported-schema-version")
        );
    }

    #[test]
    fn rejects_missing_schemes_and_invalid_colors() {
        let mut value: Value = serde_json::from_slice(&fixture()).unwrap();
        value.as_object_mut().unwrap().remove("dark");
        assert_eq!(
            parse(&serde_json::to_vec(&value).unwrap()).unwrap_err(),
            error("missing-dark-palette")
        );

        let mut value: Value = serde_json::from_slice(&fixture()).unwrap();
        value["light"]["accent"] = json!("not-a-color");
        assert_eq!(
            parse(&serde_json::to_vec(&value).unwrap()).unwrap_err(),
            error("invalid-color")
        );
    }

    #[test]
    fn rejects_invalid_gradient_and_oversized_input() {
        let mut value: Value = serde_json::from_slice(&fixture()).unwrap();
        value["dark"]["grad"] = json!(["#000000", "#ffffff"]);
        assert_eq!(
            parse(&serde_json::to_vec(&value).unwrap()).unwrap_err(),
            error("invalid-gradient")
        );
        assert_eq!(
            parse(&vec![b' '; MAX_FILE_BYTES + 1]).unwrap_err(),
            error("file-too-large")
        );
    }

    #[test]
    fn rejects_malformed_json() {
        assert_eq!(parse(b"{").unwrap_err(), error("invalid-json"));
    }
}
