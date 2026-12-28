use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    io::{BufRead, BufReader},
    path::Path,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
type R<T> = Result<T, String>;
fn hidden(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}
fn system(exe: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
        .join("System32")
        .join(exe)
}
pub fn photo(im: &RenderImage) -> image::DynamicImage {
    let size = im.size(0);
    let mut bytes = im.as_bytes(0).unwrap().to_vec();
    for p in bytes.chunks_exact_mut(4) {
        p.swap(0, 2)
    }
    image::DynamicImage::ImageRgba8(
        image::RgbaImage::from_raw(size.width.0 as u32, size.height.0 as u32, bytes).unwrap(),
    )
}
pub fn model(path: &Path, mode: &str, proxy: &image::RgbImage) -> R<String> {
    batch(path, mode, std::slice::from_ref(proxy))
}
pub fn batch(path: &Path, mode: &str, images: &[image::RgbImage]) -> R<String> {
    infer(path, mode, images, None)
}
fn infer(
    path: &Path,
    mode: &str,
    images: &[image::RgbImage],
    packet: Option<Vec<u8>>,
) -> R<String> {
    let root = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("film");
    let side = if mode == "subject" { 320 } else { 224 };

    let mut child = hidden(&mut Command::new(root.join("runtime/bin/java.exe")))
        .current_dir(root)
        .args([
            "-Xmx512m",
            "-cp",
            "classifier.jar;ort.jar;film.jar",
            "ClassifierKt",
        ])
        .arg(path)
        .arg(mode)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let sent = {
        let mut pipe = child.stdin.take().unwrap();
        if let Some(data) = packet {
            pipe.write_all(&data)
        } else {
            images.iter().try_for_each(|im| {
                pipe.write_all(&image::imageops::resize(
                    im,
                    side,
                    side,
                    image::imageops::FilterType::Triangle,
                ))
            })
        }
    };
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if sent.is_err() || !out.status.success() || s.is_empty() {
        return Err(format!("{mode} 模型不兼容或加载失败"));
    }
    Ok(s)
}
pub fn ocr(
    paths: Vec<PathBuf>,
    mut index: catalog::Index,
    cancel: Arc<AtomicBool>,
) -> R<(catalog::Index, String)> {
    let script = STANDARD.encode(
        include_str!("ocr.ps1")
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    let dir = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("media");
    let mut child = if dir.join("python.exe").is_file() {
        hidden(&mut Command::new(dir.join("python.exe")))
            .current_dir(dir)
            .args(["-I", "media.py", "ocr"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
    } else {
        hidden(&mut Command::new(system(
            "WindowsPowerShell/v1.0/powershell.exe",
        )))
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
    }
    .map_err(|e| e.to_string())?;
    let mut input = child.stdin.take().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let run = (|| -> R<String> {
        let langs = lines
            .next()
            .and_then(Result::ok)
            .filter(|s| s.starts_with("en") || s.starts_with("zh"))
            .ok_or("Windows OCR 不可用，请安装中文或英语 OCR 语言包")?;
        let mut failed = 0;
        let mut done = 0;
        for p in paths {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            if metadata::video(&p) {
                continue;
            }
            let Some((size, time)) = stamp(&p) else {
                continue;
            };
            if index.get(&p).is_some_and(|v| {
                v.0 == size && v.1 == time && v.2.starts_with(&format!("[{langs}]"))
            }) {
                continue;
            }
            let Ok(im) = film::preview_at(&p, 2200) else {
                failed += 1;
                continue;
            };
            let file = tempfile::Builder::new()
                .suffix(".png")
                .tempfile()
                .map_err(|e| e.to_string())?;
            if photo(&im).save(file.path()).is_err() {
                failed += 1;
                continue;
            }
            writeln!(
                input,
                "{}",
                STANDARD.encode(file.path().to_string_lossy().as_bytes())
            )
            .map_err(|e| e.to_string())?;
            let line = lines
                .next()
                .ok_or("OCR 进程退出")?
                .map_err(|e| e.to_string())?;
            if let Some(text) = line.strip_prefix("OK ") {
                let compact = text.split_whitespace().collect::<String>();
                index.insert(p, (size, time, format!("[{langs}] {text} {compact}")));
                done += 1
            } else {
                failed += 1
            }
        }
        crate::library::store("ocr.json", &serde_json::json!(index)).map_err(|e| e.to_string())?;
        Ok(format!("OCR · {langs} · 新增 {done} · 失败 {failed}"))
    })();
    drop(input);
    let _ = child.wait();
    run.map(|s| (index, s))
}
pub fn stamp(path: &Path) -> Option<(u64, u128)> {
    let m = path.metadata().ok()?;
    Some((
        m.len(),
        m.modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    ))
}
pub fn endpoint(s: &str) -> R<String> {
    let u = url::Url::parse(s.trim()).map_err(|_| "请输入完整的 API 地址")?;
    if !u.has_host()
        || !u.username().is_empty()
        || u.password().is_some()
        || u.fragment().is_some()
        || !(u.scheme() == "https"
            || u.scheme() == "http"
                && matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))
    {
        return Err("仅支持 HTTPS 或本机 HTTP 地址".into());
    }
    Ok(u.into())
}
pub fn review(im: Arc<RenderImage>, url: String, model: String, key: String) -> R<String> {
    use serde_json::json;
    let url = endpoint(&url)?;
    if model.trim().is_empty() {
        return Err("请填写视觉模型名称".into());
    }
    if !key
        .bytes()
        .all(|b| b.is_ascii_graphic() && !matches!(b, b'"' | b'\\'))
    {
        return Err("API 密钥格式错误".into());
    }
    let mut jpg = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 87)
        .encode_image(&photo(&im).thumbnail(1280, 1280).to_rgb8())
        .map_err(|e| e.to_string())?;
    let data = json!({"model":model,"max_tokens":500,"messages":[{"role":"user","content":[{"type":"text","text":"请用中文简短评议主体、构图、裁剪与影调。"},{"type":"image_url","image_url":{"url":format!("data:image/jpeg;base64,{}",STANDARD.encode(jpg))}}]}]});
    let mut file = tempfile::NamedTempFile::new().map_err(|e| e.to_string())?;
    serde_json::to_writer(&mut file, &data).map_err(|e| e.to_string())?;
    let mut child = hidden(&mut Command::new(system("curl.exe")))
        .args([
            "-q",
            "--silent",
            "--fail",
            "--max-time",
            "60",
            "--max-filesize",
            "2097152",
            "--globoff",
            "--config",
            "-",
            "-H",
            "Content-Type: application/json",
            "--data-binary",
        ])
        .arg(format!("@{}", file.path().display()))
        .arg("--url")
        .arg(url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut stdin = child.stdin.take().unwrap();
    if !key.is_empty() {
        writeln!(stdin, "header = \"Authorization: Bearer {key}\"").map_err(|e| e.to_string())?
    }
    drop(stdin);
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("评议请求失败，请检查地址、密钥及模型".into());
    }
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|_| "服务返回格式错误")?;
    v["choices"][0]["message"]["content"]
        .as_str()
        .map(str::to_owned)
        .ok_or("没有评议文本".into())
}

fn spatial(mode: &str, file: &str, im: image::RgbImage, boxes: &[[f32; 4]]) -> R<String> {
    let path = std::env::current_exe()
        .unwrap()
        .with_file_name("film")
        .join(file);
    if !path.is_file() {
        return Err(format!("{mode} 未安装"));
    }
    let mut p = im.width().to_be_bytes().to_vec();
    p.extend(im.height().to_be_bytes());
    p.extend(im.into_raw());
    if !boxes.is_empty() {
        p.extend((boxes.len() as u32).to_be_bytes());
        for b in boxes.iter().flatten() {
            p.extend(b.to_be_bytes())
        }
    }
    infer(&path, mode, &[], Some(p))
}
pub fn pose(im: &image::RgbImage, msg: &mut Vec<String>) -> Vec<(usize, f32, f32)> {
    use image::imageops::*;
    let (w, h) = im.dimensions();
    let scale = 384. / w.max(h) as f32;
    let (a, b) = (
        ((w as f32 * scale).round() as u32).max(1),
        ((h as f32 * scale).round() as u32).max(1),
    );
    let (x, y) = ((384 - a) / 2, (384 - b) / 2);
    let mut frame = image::RgbImage::from_pixel(384, 384, image::Rgb([114; 3]));
    replace(
        &mut frame,
        &resize(im, a, b, FilterType::Triangle),
        x.into(),
        y.into(),
    );
    match spatial("pose", "yolo11n_pose.onnx", frame, &[]) {
        Err(e) => {
            msg.push(e);
            vec![]
        }
        Ok(s) => {
            let points: Vec<_> = s
                .lines()
                .filter_map(|l| {
                    let mut t = l.split_whitespace();
                    let k = t.next()?.parse().ok()?;
                    let u = (t.next()?.parse::<f32>().ok()? - x as f32) / scale;
                    let v = (t.next()?.parse::<f32>().ok()? - y as f32) / scale;
                    (u >= 0. && v >= 0. && u < w as f32 && v < h as f32).then_some((k, u, v))
                })
                .collect();
            msg.push(format!("姿态 {} 点", points.len()));
            points
        }
    }
}
pub fn gaic(im: &image::RgbImage, a: &mut composition::Analysis) {
    let (w, h) = im.dimensions();
    let dim = |v: u32| ((v as f32 * 8. / w.min(h) as f32).round() as u32 * 32).clamp(256, 512);
    let (nw, nh) = (dim(w), dim(h));
    let mut boxes = vec![[0., 0., (nw - 1) as f32, (nh - 1) as f32]];
    for (c, _) in &a.choices {
        let (x, y, r, b) = c.bounds(w, h);
        let sx = (nw - 1) as f32 / w as f32;
        let sy = (nh - 1) as f32 / h as f32;
        let l = (x as f32 * sx).min((nw - 2) as f32);
        let t = (y as f32 * sy).min((nh - 2) as f32);
        boxes.push([
            l,
            t,
            ((x + r) as f32 * sx).max(l + 1.),
            ((y + b) as f32 * sy).max(t + 1.),
        ]);
    }
    a.model_info.push_str(" · ");
    match spatial(
        "gaic",
        "gaic_mobilenetv2.onnx",
        image::imageops::resize(im, nw, nh, image::imageops::FilterType::Triangle),
        &boxes,
    ) {
        Err(e) => a.model_info.push_str(&e),
        Ok(s) => {
            let v: Vec<f32> = s.lines().filter_map(|x| x.parse().ok()).collect();
            if v.len() == boxes.len() {
                for ((_, score), val) in a.choices.iter_mut().zip(&v[1..]) {
                    *score = (*score as f32 + ((val - v[0]) / 2.5).clamp(-0.14, 0.16) * 85.)
                        .round()
                        .clamp(0., 100.) as u32;
                }
                a.choices.sort_by_key(|v| std::cmp::Reverse(v.1));
                a.model_info.push_str("GAIC 重排");
            }
        }
    }
}
