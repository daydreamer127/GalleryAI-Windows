#![windows_subsystem = "windows"]
mod film;
mod jtl;
mod resources;
use gpui::*;
use tiny_http::{Header, Response, Server};
use wry::{
    Rect, WebContext, WebView, WebViewBuilder,
    dpi::{LogicalPosition, LogicalSize},
};
include!(concat!(env!("OUT_DIR"), "/assets.rs"));
const HOST: &str = "127.0.0.1:48263";
const URL: &str = "http://127.0.0.1:48263/";
const BAR: f32 = 46.;
fn serve(server: Server) {
    for req in server.incoming_requests() {
        if req.url() == "/develop" {
            film::handle(req, HOST);
            continue;
        }
        let path = req.url().split('?').next().unwrap_or("/");
        let path = if path == "/" { "/index.html" } else { path };
        if req
            .headers()
            .iter()
            .any(|h| h.field.equiv("Host") && h.value.as_str() != HOST)
            || req.method() != &tiny_http::Method::Get
        {
            let _ = req.respond(Response::empty(403));
            continue;
        }
        if path == "/resources" {
            let files = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(resources::installed))
                .unwrap_or_default();
            let _ = req.respond(
                Response::from_string(files)
                    .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap()),
            );
            continue;
        }
        let Some(bytes) = asset(path) else {
            let _ = req.respond(Response::empty(404));
            continue;
        };
        let mime = match path.rsplit('.').next().unwrap_or("") {
            "html" => "text/html; charset=utf-8",
            "js" | "mjs" => "text/javascript",
            "css" => "text/css",
            "wasm" => "application/wasm",
            "txt" => "text/plain; charset=utf-8",
            _ => "application/octet-stream",
        };
        let csp = if matches!(path, "/runtime/worker.js" | "/runtime/hdr.js") {
            "default-src 'self'; script-src 'self' 'unsafe-eval'"
        } else {
            include_str!("../../policy.txt").trim()
        };
        let headers = vec![
            Header::from_bytes("Content-Type", mime).unwrap(),
            Header::from_bytes("Cache-Control", "no-store").unwrap(),
            Header::from_bytes("Content-Security-Policy", csp).unwrap(),
        ];
        let _ = req.respond(Response::new(
            200.into(),
            headers,
            bytes,
            Some(bytes.len()),
            None,
        ));
    }
}
struct Gallery {
    web: Option<WebView>,
    error: String,
}
fn rect(window: &Window) -> Rect {
    let s = window.viewport_size();
    Rect {
        position: LogicalPosition::new(0., BAR).into(),
        size: LogicalSize::new(
            f32::from(s.width).max(1.),
            (f32::from(s.height) - BAR).max(1.),
        )
        .into(),
    }
}
impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut bar = div()
            .flex()
            .items_center()
            .h(px(BAR))
            .gap_3()
            .px_5()
            .text_color(rgb(0xefeaff))
            .text_sm()
            .child(
                div()
                    .text_color(rgb(0xc5b6ff))
                    .child("GalleryAI   /   Studio"),
            );
        for (i, (name, action)) in [
            ("图库", "library"),
            ("智能索引", "ai"),
            ("设置", "settings"),
            ("切换外观", "theme"),
        ]
        .into_iter()
        .enumerate()
        {
            bar=bar.child(div().id(i).cursor_pointer().px_3().py_1().rounded_full().bg(rgb(0x363442)).hover(|s|s.bg(rgb(0x564b7e)))
 .on_click(cx.listener(move|this,_,_,_|{
 if let Some(web)=&this.web{
 let _=web.evaluate_script(&format!("window.dispatchEvent(new CustomEvent('gallery-command',{{detail:'{action}'}}))"));
 let _=web.focus();
 }
 })).child(name));
        }
        div()
            .size_full()
            .bg(rgb(0x201e2a))
            .text_color(rgb(0xeeeaff))
            .child(bar)
            .child(self.error.clone())
    }
}
fn main() {
    // GPUI 0.2.2 uses a topmost DirectComposition target above child HWNDs.
    // Use its HWND swap chain so WebView2 can occupy the area below the toolbar.
    // SAFETY: Windows only, before starting the HTTP server or GPUI threads.
    #[cfg(target_os = "windows")]
    unsafe {
        std::env::set_var("GPUI_DISABLE_DIRECT_COMPOSITION", "1");
    }

    let error = match Server::http(HOST) {
        Ok(server) => {
            std::thread::spawn(move || serve(server));
            String::new()
        }
        Err(_) => "请关闭已运行的 GalleryAI 或释放本机端口 48263。".to_string(),
    };
    Application::new().run(move |cx: &mut App| {
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1220.), px(800.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(860.), px(620.))),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("GalleryAI · 智能相册");
                cx.new(move |cx: &mut Context<Gallery>| {
                    if !error.is_empty() {
                        return Gallery { web: None, error };
                    }
                    let data = std::env::var_os("LOCALAPPDATA").map(|d| {
                        std::path::PathBuf::from(d)
                            .join("GalleryAI")
                            .join("WebView")
                    });
                    let mut context = WebContext::new(data);
                    let view = WebViewBuilder::new_with_web_context(&mut context)
                        .with_bounds(rect(window))
                        .with_url(URL)
                        .with_navigation_handler(|url| {
                            url.starts_with(URL) || url.starts_with("blob:http://127.0.0.1:48263/")
                        })
                        .build_as_child(window);
                    cx.observe_window_bounds(window, |this, window, _| {
                        if let Some(web) = &this.web {
                            let _ = web.set_bounds(rect(window));
                        }
                    })
                    .detach();
                    match view {
                        Ok(web) => Gallery {
                            web: Some(web),
                            error: String::new(),
                        },
                        Err(e) => Gallery {
                            web: None,
                            error: format!("请检查 Microsoft Edge WebView2 运行时。{e}"),
                        },
                    }
                })
            },
        )
        .expect("window creation failed");
        cx.activate(true);
    });
}
