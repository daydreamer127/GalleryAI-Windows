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
    pub fn hdr(&self, engine: &str) -> bool {
        matches!(engine, "hasselblad_x2d" | "oppo_x9u_master")
            || engine == "leica_m9" && self.value("enh") == "range"
    }
    pub fn wire(&self) -> String {
        self.0
            .iter()
            .filter(|(k, _)| !matches!(k.as_str(), "kernel" | "noise" | "edge"))
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(";")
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
pub fn histogram(pic: &gpui::RenderImage) -> std::sync::Arc<gpui::RenderImage> {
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
    let peak = (*bins.iter().flatten().max().unwrap()).max(1) as f32;
    let graph = image::RgbaImage::from_fn(256, 92, |x, y| {
        let mut color = [26, 21, 14, 255];
        for c in 0..4 {
            let height = (bins[c][x as usize] as f32 / peak).sqrt() * 90.;
            if c == 3 && height > 0. && (91. - y as f32 - height).abs() < 0.6 {
                color = [235, 235, 235, 255]
            } else if c < 3 && height > 91. - y as f32 {
                color[c] = 210
            }
        }
        image::Rgba(color)
    });
    std::sync::Arc::new(gpui::RenderImage::new([image::Frame::new(graph)]))
}
