use super::*;
use serde_json::{Value, json};
use std::hash::{DefaultHasher, Hash, Hasher};

pub(super) fn record(path: &PathBuf) -> Option<PathBuf> {
    let meta = fs::metadata(path).ok()?;
    let mut key = DefaultHasher::new();
    (path, meta.len(), meta.modified().ok()?).hash(&mut key);
    Some(
        favorites_file()?
            .with_file_name("edits")
            .join(format!("{:016x}.json", key.finish())),
    )
}
impl Gallery {
    fn recipe(&self) -> Value {
        let Some(path) = self.photos.get(self.index) else {
            return Value::Null;
        };
        let get = |n: usize| self.profiles.get(n.wrapping_sub(1));
        let a = &self.edit;
        let c = self.crop;
        let mode = &self.modes[self.engine];
        let data = json!({
            "path":path,"crop":[c.ratio,c.zoom,c.x,c.y],"ordinary":self.ordinary,
            "engine":mode.0,"look":mode.2[self.look].0,"settings":self.settings.0,
            "source":get(self.source),"target":get(self.target),"profile":get(a.profile),
            "curves":a.grade.curves,"hsl":a.grade.hsl,"post":a.post,"linear_ev":a.linear_ev,"local":a.local,"region":a.region,"zones":a.zones,"values":a.values,"tone":a.look,"auto":a.auto,"wb":a.auto_wb,"skin":a.skin,"cube":a.cube
        });
        data
    }
    pub fn begin_history(&mut self) {
        let mut state = self.recipe();
        if let Some(copies) = self
            .photos
            .get(self.index)
            .and_then(record)
            .and_then(|p| fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .and_then(|mut v| v.get_mut("copies").map(Value::take))
        {
            state["copies"] = copies;
        }
        self.timeline.reset(state);
    }
    pub fn remember(&mut self) {
        if self.photos.get(self.index).is_none() {
            return;
        }
        self.timeline.push(self.recipe());
        self.persist_recipe();
    }
    pub fn recall(&mut self, n: usize, cx: &mut Context<Self>) {
        let Some(path) = self.photos.get(self.index).cloned() else {
            return;
        };
        if let Some(state) = self.timeline.select(n) {
            self.apply_recipe(&state);
            self.persist_recipe();
            self.result = None;
            self.proof = None;
            self.before = false;
            self.request(path, cx);
            self.schedule_preview(cx);
        } else {
            self.msg = "没有可用的编辑记录".into();
        }
    }
    pub fn persist_recipe(&mut self) {
        let Some(file) = self.photos.get(self.index).and_then(record) else {
            return;
        };
        let data = self.timeline.save();
        let result = (|| -> std::io::Result<()> {
            let dir = file.parent().unwrap();
            fs::create_dir_all(dir)?;
            let mut temp = tempfile::NamedTempFile::new_in(dir)?;
            serde_json::to_writer(&mut temp, &data)?;
            temp.persist(file)?;
            Ok(())
        })();
        if result.is_ok() {
            self.lib.edited.insert(self.index);
        }
        if let Err(err) = result {
            self.msg = format!("编辑记录保存失败 · {err}")
        }
    }
    pub fn restore(&mut self) {
        let path = &self.photos[self.index];
        self.crop = Default::default();
        self.settings = Default::default();
        self.tuning = false;
        self.engine = 0;
        self.look = 0;
        self.edit = editor::Edit {
            logs: std::mem::take(&mut self.edit.logs),
            p3: self.edit.p3,
            exif: self.edit.exif,
            size: self.edit.size,
            ..Default::default()
        };
        let Some(data) = record(path)
            .and_then(|p| fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        else {
            return;
        };
        if data["path"] != json!(path) {
            return;
        }
        self.apply_recipe(&data);
    }
    fn apply_recipe(&mut self, data: &Value) {
        if let Ok([ratio, zoom, x, y]) = serde_json::from_value::<[i32; 4]>(data["crop"].clone()) {
            if (ratio as usize) < crop::RATIOS.len()
                && (0..=200).contains(&zoom)
                && (-100..=100).contains(&x)
                && (-100..=100).contains(&y)
            {
                self.crop = crop::Crop {
                    ratio: ratio as usize,
                    zoom: zoom as u32,
                    x,
                    y,
                }
            }
        }
        self.ordinary = data["ordinary"].as_bool().unwrap_or(false);
        if let Some(i) = self.modes.iter().position(|m| data["engine"] == m.0) {
            self.engine = i;
            if let Some(j) = self.modes[i].2.iter().position(|m| data["look"] == m.0) {
                self.look = j;
                self.settings.0 =
                    serde_json::from_value(data["settings"].clone()).unwrap_or_default();
                self.settings.validate(&self.modes[i].0, j);
            }
        }
        let mut resolve = |key: &str| {
            let Some(p) = data[key].as_str().map(PathBuf::from) else {
                return 0;
            };
            if let Some(i) = self.profiles.iter().position(|f| *f == p) {
                return i + 1;
            }
            if profile(&p) {
                self.profiles.push(p);
                self.profiles.len()
            } else {
                0
            }
        };
        self.source = resolve("source");
        self.target = resolve("target");
        self.edit.profile = resolve("profile");
        let a = &mut self.edit;
        if let Ok(v) = serde_json::from_value::<[[i32; 5]; 4]>(data["curves"].clone()) {
            a.grade.curves = v.map(|row| row.map(|v| v.clamp(0, 100)));
        }
        if let Ok(v) = serde_json::from_value::<[[i32; 3]; 8]>(data["hsl"].clone()) {
            a.grade.hsl = v.map(|row| row.map(|v| v.clamp(-100, 100)));
        }
        a.post = data["post"].as_bool().unwrap_or(false);
        a.linear_ev = data["linear_ev"].as_bool().unwrap_or(false);
        a.region = data["region"]
            .as_u64()
            .filter(|v| *v < crate::local::MODES.len() as u64)
            .unwrap_or(0) as usize;
        if let Ok(vals) = serde_json::from_value::<[i32; 6]>(data["local"].clone()) {
            a.local = std::array::from_fn(|i| crate::local::bounds(i, vals[i]));
        }
        a.zones = serde_json::from_value::<[i32; 3]>(data["zones"].clone())
            .unwrap_or_default()
            .map(|x| x.clamp(-100, 100));
        if let Ok(vals) = serde_json::from_value::<[i32; 6]>(data["values"].clone()) {
            a.values = std::array::from_fn(|i| {
                vals[i].clamp(
                    if i == 0 { -400 } else { 0 },
                    [400, 200, 200, 100, 100, 100][i],
                )
            });
        }
        a.look = data["tone"]
            .as_u64()
            .filter(|v| *v < editor::LOOKS.len() as u64)
            .unwrap_or(0) as usize;
        a.auto = data["auto"].as_bool().unwrap_or(false);
        a.auto_wb = data["wb"].as_bool().unwrap_or(false);
        a.skin = data["skin"].as_bool().unwrap_or(true);
        a.cube = data["cube"]
            .as_str()
            .map(PathBuf::from)
            .filter(|p| self.cubes.contains(p));
    }
}
