use std::{env, fs, path::Path};

const DESIGN: &str = "../../DESIGN.md";

fn main() {
    println!("cargo::rerun-if-changed={DESIGN}");
    let design = fs::read_to_string(DESIGN).expect("DESIGN.md is readable");
    let folder = env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR");
    fs::write(Path::new(&folder).join("theme.rs"), constants(&design))
        .expect("the theme is writable");
}

fn constants(design: &str) -> String {
    let values = design
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .expect("DESIGN.md starts with its values")
        .0;
    let mut path: Vec<&str> = Vec::new();
    let mut constants = String::new();
    for line in values.lines() {
        let entry = line.trim_start();
        let Some((key, value)) = entry.split_once(':') else {
            panic!("DESIGN.md has a line without a key: {line}");
        };
        path.truncate((line.len() - entry.len()) / 2);
        path.push(key);
        if let Some(constant) = constant(value.trim().trim_matches('"')) {
            constants.push_str(&format!("pub const {}: {constant};\n", name(&path)));
        }
    }
    constants
}

fn constant(value: &str) -> Option<String> {
    if let Some(colour) = value.strip_prefix('#') {
        assert_eq!(
            colour.len(),
            6,
            "DESIGN.md has a colour that isn't #rrggbb: {value}"
        );
        let hex = u32::from_str_radix(colour, 16).expect("colours are hexadecimal");
        let [_, red, green, blue] = hex.to_be_bytes().map(|part| f32::from(part) / 255.);
        Some(format!(
            "gpui_kit::Rgba = gpui_kit::Rgba {{ r: {red:?}, g: {green:?}, b: {blue:?}, a: 1. }}"
        ))
    } else {
        let length: f32 = value
            .strip_suffix("px")?
            .parse()
            .expect("lengths are numbers");
        Some(format!("gpui_kit::Pixels = gpui_kit::px({length:?})"))
    }
}

fn name(path: &[&str]) -> String {
    path.join("_")
        .chars()
        .flat_map(|character| match character {
            '-' => vec!['_'],
            upper if upper.is_uppercase() => vec!['_', upper],
            lower => vec![lower.to_ascii_uppercase()],
        })
        .collect()
}
