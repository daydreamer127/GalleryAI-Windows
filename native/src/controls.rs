use serde_json::Value;
use std::{collections::BTreeMap, sync::OnceLock};
pub fn options(engine: &str, look: usize) -> &'static [Value] {
    static CATALOG: OnceLock<Value> = OnceLock::new();
    let model = &CATALOG
        .get_or_init(|| serde_json::from_str(include_str!("../controls.json")).unwrap())[engine];
    model["groups"][model["styles"][look].as_u64().unwrap() as usize]
        .as_array()
        .unwrap()
}
#[derive(Clone, Default)]
pub struct Settings(pub BTreeMap<String, String>);
impl Settings {
    pub fn value(&self, key: &str) -> &str {
        self.0.get(key).map(String::as_str).unwrap_or("0")
    }
    pub fn arri_p3(&self, engine: &str) -> bool {
        engine == "arri_logc3" && matches!(self.value("arri_display"), "natural" | "hdr")
    }
    pub fn hdr(&self, engine: &str) -> bool {
        engine == "arri_logc3" && self.value("arri_display") == "hdr"
            || matches!(engine, "hasselblad_x2d" | "oppo_x9u_master")
            || engine == "leica_m9" && self.value("enh") == "range"
    }
    pub fn validate(&mut self, engine: &str, look: usize) {
        let rows = options(engine, look);
        self.0.retain(|key, value| {
            let Some(row) = rows.iter().find(|r| r["k"] == key.as_str()) else {
                return false;
            };
            if let Some(items) = row["items"].as_array() {
                return items.iter().any(|pair| pair[0] == value.as_str());
            }
            if row["toggle"] == true {
                return matches!(value.as_str(), "true" | "false");
            }
            let Ok(n) = value.parse::<f64>() else {
                return false;
            };
            let lo = row["min"].as_f64().unwrap();
            let hi = row["max"].as_f64().unwrap();
            if !n.is_finite() || n < lo || n > hi {
                return false;
            }
            if row["step"].as_f64().unwrap().fract() == 0. && n.fract() != 0. {
                return false;
            }
            *value = n.to_string();
            true
        });
    }
    pub fn adjust(&mut self, o: &Value, by: i32) -> String {
        let key = o["k"].as_str().unwrap();
        let default = o["d"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| o["d"].to_string());
        let current = self.0.get(key).unwrap_or(&default);
        let (next, label) = if let Some(items) = o["items"].as_array() {
            let pos = items
                .iter()
                .position(|pair| pair[0] == current.as_str())
                .unwrap_or(0);
            let index = (pos as i32 + by).rem_euclid(items.len() as i32) as usize;
            (
                items[index][0].as_str().unwrap().to_owned(),
                items[index][1].as_str().unwrap().to_owned(),
            )
        } else if o["toggle"] == true {
            let enabled = (current == "true") ^ (by != 0);
            (
                enabled.to_string(),
                if enabled { "开" } else { "关" }.to_owned(),
            )
        } else {
            let value = (current.parse::<f64>().unwrap() + by as f64 * o["step"].as_f64().unwrap())
                .clamp(o["min"].as_f64().unwrap(), o["max"].as_f64().unwrap());
            let text = ((value * 1000.).round() / 1000.).to_string();
            (text.clone(), text)
        };
        if by != 0 {
            self.0.insert(key.into(), next);
        }
        label
    }
}
pub type Bins = [[u32; 256]; 4];
pub fn histogram(pic: &gpui::RenderImage) -> Box<Bins> {
    let mut bins = [[0u32; 256]; 4];
    for p in pic.as_bytes(0).unwrap_or_default().chunks_exact(4) {
        if p[3] == 0 {
            continue;
        }
        for c in 0..3 {
            bins[c][p[c] as usize] += 1;
        }
        bins[3][(54 * p[2] as usize + 183 * p[1] as usize + 19 * p[0] as usize) / 256] += 1;
    }
    Box::new(bins)
}
pub fn chart(bins: &Bins, mode: usize) -> std::sync::Arc<gpui::RenderImage> {
    let peak = (*bins.iter().flatten().max().unwrap()).max(1) as f32;
    let graph = image::RgbaImage::from_fn(256, 92, |x, y| {
        let mut color = if x % 32 == 0 || y % 23 == 0 {
            [56, 48, 47, 255]
        } else {
            [35, 25, 24, 255]
        };
        for c in 0..4 {
            if mode != 0 && [3, 2, 1, 4][c] != mode {
                continue;
            }
            let height = (bins[c][x as usize] as f32 / peak).sqrt() * 90.;
            if c == 3 && height > 0. && (91. - y as f32 - height).abs() < 0.6 {
                color = [235, 235, 235, 255]
            } else if c < 3 && height > 91. - y as f32 {
                color[c] = if height - (91. - y as f32) < 1.5 {
                    238
                } else {
                    158
                }
            }
        }
        image::Rgba(color)
    });
    std::sync::Arc::new(gpui::RenderImage::new([image::Frame::new(graph)]))
}

#[test]
fn reject_damaged_recipe_values() {
    let mut settings = Settings::default();
    for (k, v) in [
        ("hl", "NaN"),
        ("wbr", "1.5"),
        ("cce", "3"),
        ("backend", "bad"),
        ("sh", "0.5"),
        ("dr", "200"),
    ] {
        settings.0.insert(k.into(), v.into());
    }
    settings.validate("fuji_x100vi", 0);
    assert_eq!(settings.0.len(), 2);
    assert_eq!(settings.value("sh"), "0.5");
    assert_eq!(settings.value("dr"), "200");
}

#[test]
fn arri_display_recipe_modes() {
    let mut s = Settings::default();
    let engine = "arri_logc3";
    let mode = &options(engine, 0)[0];
    assert_eq!(mode["k"], "arri_display");
    assert!(!s.arri_p3(engine) && !s.hdr(engine));
    s.adjust(mode, 1);
    s.validate(engine, 1);
    assert!(s.arri_p3(engine) && !s.hdr(engine));
    s.adjust(mode, 1);
    assert!(s.arri_p3(engine) && s.hdr(engine));
    assert!(!s.arri_p3("jtl"));
    s.0.insert("arri_display".into(), "bad".into());
    s.validate(engine, 0);
    assert!(!s.arri_p3(engine) && !s.hdr(engine));
}
