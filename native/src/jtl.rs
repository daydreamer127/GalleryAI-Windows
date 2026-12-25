// Jiangtherapee-to-Leica 1.3.4, app.py / render_pair.py public batch modes.
// Inputs are anonymous copies. No user paths, commands, or arbitrary flags.
use std::{
    fs,
    io::{self, Read},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use tiny_http::Request;

pub fn render(req: &mut Request, spec: &str) -> io::Result<Vec<u8>> {
    let invalid = || io::Error::other("不支持的 JTL 模式或文件类型");
    let mut fields = spec.split('/');
    let flag = match fields.next() {
        Some("vivid") => "--render-pair",
        Some("m9") => "--render-m9",
        Some("m10r") => "--render-m10r",
        _ => return Err(invalid()),
    };
    let ext = fields.next().ok_or_else(invalid)?;
    if !matches!(
        ext,
        "jpg"
            | "jpeg"
            | "png"
            | "bmp"
            | "webp"
            | "tif"
            | "tiff"
            | "heic"
            | "heif"
            | "dng"
            | "cr2"
            | "cr3"
            | "nef"
            | "arw"
            | "raf"
            | "rw2"
            | "orf"
            | "srw"
            | "pef"
            | "nrw"
            | "iiq"
            | "3fr"
            | "raw"
            | "rwl"
            | "sr2"
            | "dcr"
            | "kdc"
            | "mos"
            | "mrw"
            | "erf"
            | "x3f"
            | "hif"
    ) {
        return Err(invalid());
    }
    let want = match fields.next() {
        Some("jpg") => "jpg",
        Some("tif") => "tif",
        _ => return Err(invalid()),
    };
    if fields.next().is_some() {
        return Err(invalid());
    }
    let root = std::env::current_exe()?.parent().unwrap().join("JTL-1.3.4");
    let exe = root.join("Jiangtherapee-to-Leica-1.3.4-Windows-x64.exe");
    if !exe.is_file() {
        return Err(io::Error::other(
            "缺少 Jiangtherapee-to-Leica 1.3.4 便携包，请检查 JTL-1.3.4 目录",
        ));
    }
    let work = tempfile::Builder::new().prefix("gallery-jtl-").tempdir()?;
    let input = work.path().join(format!("photo.{ext}"));
    let out = work.path().join("result");
    fs::create_dir(&out)?;
    let len = req.body_length().unwrap_or(0);
    let copied = io::copy(
        &mut req.as_reader().take(550_000_000),
        &mut fs::File::create(&input)?,
    )?;
    if copied != len as u64 {
        return Err(invalid());
    }
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .current_dir(root)
        .arg(flag)
        .arg(&input)
        .arg(&out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() > Duration::from_secs(900) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other("JTL 显影超时"));
        }
        std::thread::sleep(Duration::from_millis(100))
    };
    if !status.success() {
        return Err(io::Error::other(format!(
            "JTL 显影失败（{status}），请检查文件格式、内存及运行库"
        )));
    }
    for file in fs::read_dir(out)? {
        let file = file?;
        if file.file_type()?.is_file() && file.path().extension().is_some_and(|x| x == want) {
            return fs::read(file.path());
        }
    }
    Err(io::Error::other("JTL 未生成成片"))
}
