// CPU sessions shared between the gallery, composition and LUT preview jobs.
use base64::{Engine, engine::general_purpose::STANDARD};
use ort::{session::Session, value::Tensor};
use std::{
    fmt::Write,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    time::SystemTime,
};
type R<T> = Result<T, String>;
type Shared = Arc<Mutex<Session>>;
struct Cached {
    path: PathBuf,
    stamp: (u64, SystemTime),
    session: Shared,
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn session(path: &Path) -> R<Shared> {
    static INIT: OnceLock<R<()>> = OnceLock::new();
    INIT.get_or_init(|| {
        #[cfg(windows)]
        let dll = std::env::current_exe()
            .map_err(err)?
            .with_file_name("media")
            .join("onnxruntime/capi/onnxruntime.dll");
        #[cfg(not(windows))]
        let dll =
            PathBuf::from(std::env::var_os("ORT_DYLIB_PATH").ok_or("Missing ORT_DYLIB_PATH")?);
        if !dll.is_file() {
            return Err("缺少 ONNX Runtime 动态库".into());
        }
        std::panic::catch_unwind(|| ort::init_from(dll.display()).commit())
            .map_err(|_| "ONNX Runtime 加载失败")?
            .map_err(err)?;
        Ok(())
    })
    .clone()?;
    let meta = path.metadata().map_err(err)?;
    let stamp = (meta.len(), meta.modified().map_err(err)?);
    static CACHE: Mutex<Vec<Cached>> = Mutex::new(Vec::new());
    let mut cache = CACHE.lock().map_err(err)?;
    if let Some(i) = cache
        .iter()
        .position(|c| c.path == path && c.stamp == stamp)
    {
        let c = cache.remove(i);
        let result = c.session.clone();
        cache.push(c);
        return Ok(result);
    }
    let s = Session::builder()
        .map_err(err)?
        .with_intra_threads(2)
        .map_err(err)?
        .commit_from_file(path)
        .map_err(err)?;
    if s.inputs.is_empty() || s.outputs.is_empty() {
        return Err("无效模型".into());
    }
    let session = Arc::new(Mutex::new(s));
    cache.retain(|c| c.path != path);
    if cache.len() >= 5 {
        cache.remove(0);
    }
    cache.push(Cached {
        path: path.into(),
        stamp,
        session: session.clone(),
    });
    Ok(session)
}
pub fn predict(path: &Path, mode: &str, im: &image::RgbImage, boxes: &[[f32; 4]]) -> R<String> {
    let (w, h) = (im.width() as usize, im.height() as usize);
    if !(1..=512).contains(&w) || !(1..=512).contains(&h) {
        return Err("AI 尺寸错误".into());
    }
    let n = w * h;
    let mut data = vec![0f32; n * 3];
    for (i, p) in im.pixels().enumerate() {
        for c in 0..3 {
            // GAIC TransformFunctionTest uses RGB / 256, unlike NIMA and U2-Net.
            let u = p[c] as f32 / if mode == "gaic" { 256. } else { 255. };
            if mode == "nima" {
                data[i * 3 + c] = u * 2. - 1.;
            } else {
                data[c * n + i] = if mode == "pose" {
                    u
                } else {
                    (u - [0.485, 0.456, 0.406][c]) / [0.229, 0.224, 0.225][c]
                };
            }
        }
    }
    let shape = if mode == "nima" {
        [1, h, w, 3]
    } else {
        [1, 3, h, w]
    };
    // Tensor allocation also initializes ORT. Select the bundled DLL first.
    let handle = session(path)?;
    let tensor = Tensor::from_array((shape, data)).map_err(err)?;
    let mut s = handle.lock().map_err(err)?;
    let results = if mode == "gaic" {
        if !(1..=512).contains(&boxes.len()) || boxes.iter().flatten().any(|x| !x.is_finite()) {
            return Err("无效裁剪坐标".into());
        }
        let coords =
            Tensor::from_array(([boxes.len(), 4], boxes.as_flattened().to_vec())).map_err(err)?;
        s.run(ort::inputs!["image"=>tensor,"boxes"=>coords])
    } else {
        s.run(ort::inputs![tensor])
    }
    .map_err(err)?;
    let (dims, v) = results[0].try_extract_tensor::<f32>().map_err(err)?;
    if v.iter().any(|x| !x.is_finite()) {
        return Err("模型输出非有限值".into());
    }
    match mode {
        "labels" if v.len() == 1000 => {
            let mut ids: Vec<_> = (0..1000).collect();
            ids.sort_by(|&a, &b| v[b].total_cmp(&v[a]));
            Ok(ids[..5]
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(" "))
        }
        "nima"
            if v.len() == 10
                && v.iter().all(|x| (0.0..=1.).contains(x))
                && (0.95..=1.05).contains(&v.iter().sum::<f32>()) =>
        {
            Ok(v.iter()
                .enumerate()
                .map(|(i, &x)| (i + 1) as f64 * x as f64)
                .sum::<f64>()
                .to_string())
        }
        "subject" if v.len() == 320 * 320 => {
            let mut cells = vec![0u8; 6400];
            let (mut count, mut x, mut y) = (0usize, 0, 0);
            for (i, &a) in v.iter().enumerate() {
                if a > 0.5 {
                    count += 1;
                    x += i % 320;
                    y += i / 320;
                    cells[i / 1280 * 80 + i % 320 / 4] += 1;
                }
            }
            if count <= 512 || count >= 97280 {
                return Ok("none".into());
            }
            let d = (count * 320) as f64;
            Ok(format!(
                "{} {} {}",
                x as f64 / d,
                y as f64 / d,
                STANDARD.encode(cells)
            ))
        }
        "gaic" if v.len() == boxes.len() => {
            Ok(v.iter().map(f32::to_string).collect::<Vec<_>>().join("\n"))
        }
        "pose"
            if dims.len() == 3
                && dims[0] == 1
                && dims[1] == 56
                && (1..=50000).contains(&dims[2]) =>
        {
            let stride = dims[2] as usize;
            let at = |row: usize, i: usize| v[row * stride + i];
            let mut ids: Vec<_> = (0..stride)
                .filter(|&i| (0.35..=1.).contains(&at(4, i)))
                .collect();
            ids.sort_by(|&a, &b| at(4, b).total_cmp(&at(4, a)));
            let mut out = String::new();
            for _ in 0..8 {
                if ids.is_empty() {
                    break;
                }
                let i = ids.remove(0);
                for k in 0..17 {
                    let r = 5 + k * 3;
                    if at(r + 2, i) >= 0.55 {
                        writeln!(out, "{k} {} {}", at(r, i), at(r + 1, i)).unwrap();
                    }
                }
                ids.retain(|&j| (0..2).any(|c| (at(c, j) - at(c, i)).abs() >= at(c + 2, j) * 0.4));
            }
            out.push_str("done");
            Ok(out)
        }
        _ => Err(format!("{mode} 模型输出不兼容")),
    }
}
