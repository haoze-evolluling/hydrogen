//! Pure helpers for assembling WGSL shader sources from theme constants.
//!
//! Kept independent from the Android-only module tree so the generated text
//! can be unit-tested on the host (`cargo test`) without a GPU.

use std::fmt::Write;

/// Generate WGSL `const` declarations for the same floats and packed RGB
/// colours the old GLSL `style_defines` accepted. Numeric values are the same
/// as the old `#define` text (`{value:?}` for floats; byte / 255 for colours).
pub fn wgsl_consts(floats: &[(&str, f32)], colors: &[(&str, u32)]) -> String {
    let mut consts = String::new();
    for &(name, value) in floats {
        writeln!(consts, "const {name}: f32 = {value:?};").expect("write shader source");
    }
    for &(name, rgb) in colors {
        let [r, g, b] = [16, 8, 0].map(|shift| ((rgb >> shift) & 255) as f32 / 255.0);
        writeln!(
            consts,
            "const {name}: vec3<f32> = vec3<f32>({r:?}, {g:?}, {b:?});"
        )
        .expect("write shader source");
    }
    consts
}

/// Join generated theme constants with the WGSL body that uses them.
pub fn with_consts(consts: &str, source: &str) -> String {
    let mut result = String::with_capacity(consts.len() + source.len() + 2);
    result.push_str(consts);
    result.push('\n');
    result.push_str(source);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_wgsl_scalar(text: &str) -> f32 {
        text.trim_end_matches(';').trim().parse::<f32>().unwrap()
    }

    #[test]
    fn float_consts_match_old_style_defines_values() {
        let floats = [
            ("ZERO", 0.0),
            ("HALF", 0.5),
            ("ONE", 1.0),
            ("NEGATIVE", -3.5),
            ("SMALL", 0.000_001),
            ("SHEEN_HEIGHT", 0.56),
        ];
        let text = wgsl_consts(&floats, &[]);
        for (name, value) in floats {
            let line = text
                .lines()
                .find(|line| line.starts_with(&format!("const {name}: f32 = ")))
                .unwrap();
            let number = line.split_once(" = ").unwrap().1;
            assert_eq!(parse_wgsl_scalar(number), value, "{name}");
            // The old style_defines wrote exactly the same f32 Debug text.
            assert!(line.contains(&format!("{value:?}")));
        }
    }

    #[test]
    fn color_consts_match_old_style_defines_values() {
        let colors = [
            ("WHITE", 0xffffff),
            ("ACCENT", 0x7c5cff),
            ("GLASS_TINT", 0x112233),
            ("BLACK", 0),
        ];
        let text = wgsl_consts(&[], &colors);
        for (name, rgb) in colors {
            let line = text
                .lines()
                .find(|line| line.starts_with(&format!("const {name}: vec3<f32>")))
                .unwrap();
            let numbers = line.split_once('(').unwrap().1.split(')').next().unwrap();
            let values: Vec<f32> = numbers.split(',').map(parse_wgsl_scalar).collect();
            let expected = [16, 8, 0].map(|shift| ((rgb >> shift) & 255) as f32 / 255.0);
            assert_eq!(values, expected, "{name}");
        }
    }

    #[test]
    fn generated_consts_are_valid_wgsl() {
        let consts = wgsl_consts(&[("BATCH_TEST", 0.25)], &[("BATCH_COLOR", 0x336699)]);
        let source = with_consts(
            &consts,
            "@fragment fn fs() -> @location(0) vec4<f32> { return vec4<f32>(BATCH_COLOR * BATCH_TEST, 1.0); }",
        );
        let parsed = wgpu::naga::front::wgsl::parse_str(&source);
        assert!(parsed.is_ok(), "{parsed:?}");
    }
}
