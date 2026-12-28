use super::{composition, library};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
const FILE: &str = "lut-feedback-v2.json";
type Event = (PathBuf, String, String, i32);
fn history() -> Vec<Event> {
    serde_json::from_value(library::read(FILE)).unwrap_or_default()
}
pub fn clear() -> io::Result<()> {
    library::store(FILE, &serde_json::json!([]))
}
#[derive(Default)]
pub struct Ranking {
    pub rows: Vec<(PathBuf, i32, String)>,
    pub scene: String,
    pub message: String,
}
fn update(events: &mut Vec<Event>, file: &Path, scene: &str, image: &str, value: i32) {
    if let Some(e) = events.iter_mut().find(|e| e.0 == file && e.2 == image) {
        if value >= 0 {
            e.3 = value
        }
        return;
    }
    events.push((file.to_owned(), scene.into(), image.into(), value));
    if events.len() > 2048 {
        events.remove(0);
    }
}
pub fn record(photo: &Path, rank: &Ranking, adoption: Option<(&Path, i32)>) -> io::Result<()> {
    if rank.scene.is_empty() {
        return Ok(());
    }
    let key = format!("{:x}", Sha256::digest(photo.to_string_lossy().as_bytes()));
    let mut events = history();
    if let Some((file, v)) = adoption {
        if !rank.rows.iter().any(|r| r.0 == file) {
            return Ok(());
        }
        update(&mut events, file, &rank.scene, &key, v);
    } else {
        for (file, _, _) in &rank.rows {
            update(&mut events, file, &rank.scene, &key, -1)
        }
    }
    library::store(FILE, &serde_json::to_value(events)?)
}
fn field(b: &mut Vec<u8>, s: &str) {
    b.extend((s.len() as u32).to_be_bytes());
    b.extend(s.as_bytes())
}
fn parse(s: &str, files: &[PathBuf]) -> Option<Ranking> {
    let mut lines = s.lines();
    let header: Vec<_> = lines.next()?.split('\t').collect();
    if header.len() != 4 {
        return None;
    }
    let mut rank = Ranking {
        scene: header[0].into(),
        message: format!(
            "{} · {} · 已分析 {}/{}",
            header[1],
            if header[2] == "true" {
                "NIMA + 色彩"
            } else {
                "本地色彩"
            },
            header[3],
            files.len()
        ),
        ..Default::default()
    };
    for l in lines.take(3) {
        let mut parts = l.splitn(3, '\t');
        let file = files.get(parts.next()?.parse::<usize>().ok()?)?;
        let v = parts.next()?.parse::<i32>().ok()?;
        if !(0..=100).contains(&v) {
            return None;
        }
        rank.rows.push((file.clone(), v, parts.next()?.to_owned()));
    }
    if rank.rows.is_empty() {
        rank.message.push_str(" · 无合适候选")
    }
    Some(rank)
}
pub fn rank(
    im: &image::RgbImage,
    files: &[PathBuf],
    model: Option<&Path>,
    subject: Option<&Path>,
) -> Option<Ranking> {
    let root = std::env::current_exe().ok()?.with_file_name("film");
    run(&root, im, files, model, subject)
}
fn run(
    root: &Path,
    im: &image::RgbImage,
    files: &[PathBuf],
    model: Option<&Path>,
    subject: Option<&Path>,
) -> Option<Ranking> {
    if !root.join("lut.jar").is_file() {
        return None;
    }
    let (w, h) = im.dimensions();
    let faces = composition::faces(im);
    let area = faces
        .iter()
        .map(|p| p.2 * p.2 / (w * h) as f32)
        .fold(0f32, f32::max);
    let mut packet = Vec::new();
    for n in [w, h, faces.len() as u32, area.to_bits()] {
        packet.extend(n.to_be_bytes())
    }
    packet.extend(im.as_raw());
    packet.extend((files.len() as u32).to_be_bytes());
    let mut ids = HashMap::new();
    for (i, f) in files.iter().enumerate() {
        field(&mut packet, &f.to_string_lossy());
        ids.insert(f, i as u32);
    }
    let events: Vec<_> = history()
        .into_iter()
        .filter(|e| ids.contains_key(&e.0))
        .collect();
    packet.extend((events.len() as u32).to_be_bytes());
    for (f, scene, img, v) in events {
        packet.extend(ids[&f].to_be_bytes());
        field(&mut packet, &scene);
        field(&mut packet, &img);
        packet.extend(v.to_be_bytes());
    }
    let mut cmd = Command::new(root.join("runtime/bin/java.exe"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.current_dir(root).args([
        "-Xmx512m",
        "-Dfile.encoding=UTF-8",
        "-Dstdout.encoding=UTF-8",
        "-cp",
        if cfg!(windows) {
            "lut.jar;film.jar;ort.jar"
        } else {
            "lut.jar:film.jar:ort.jar"
        },
        "com.galleryai.composition.engine.lut.DesktopKt",
    ]);
    cmd.arg(model.unwrap_or(Path::new("")));
    if let Some(path) = subject {
        cmd.arg(path);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let sent = child.stdin.take()?.write_all(&packet);
    let out = child.wait_with_output().ok()?;
    if sent.is_err() || !out.status.success() {
        return None;
    }
    parse(std::str::from_utf8(&out.stdout).ok()?, files)
}
#[test]
fn adoption_is_unique_and_keeps_adjustment() {
    let mut events = vec![];
    for v in [-1, 65, 71, -1] {
        update(&mut events, Path::new("a"), "GENERAL", "p", v)
    }
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].3, 71);
}
#[test]
fn reject_invalid_lut_response() {
    let files = [PathBuf::from("a")];
    for bad in ["1\t51", "0\t-1", "0\t101"] {
        assert!(parse(&format!("GENERAL\t通用\tfalse\t1\n{bad}\t理由"), &files).is_none())
    }
    assert_eq!(
        parse("GENERAL\t通用\ttrue\t1\n0\t63\t理由", &files)
            .unwrap()
            .rows[0]
            .1,
        63
    );
}

#[test]
#[ignore = "requires GALLERY_TEST_FILM pointing at a local film runtime"]
fn desktop_bridge() {
    let root = PathBuf::from(std::env::var_os("GALLERY_TEST_FILM").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("测试 natural.cube");
    std::fs::write(
        &path,
        "LUT_3D_SIZE 2 # test\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n",
    )
    .unwrap();
    let im = image::RgbImage::from_fn(128, 128, |x, y| {
        image::Rgb([(x + 60) as u8, (y + 40) as u8, ((x + y) / 2 + 55) as u8])
    });
    let rank = run(
        &root,
        &im,
        &[path.clone(), dir.path().join("missing.cube")],
        Some(&root.join("nima.onnx")),
        Some(&root.join("u2netp.onnx")),
    )
    .unwrap();
    assert!(rank.message.contains("NIMA"));
    assert_eq!(rank.rows.len(), 1);
    assert_eq!(rank.rows[0].0, path);
    assert!(!rank.rows[0].2.is_empty());
}
