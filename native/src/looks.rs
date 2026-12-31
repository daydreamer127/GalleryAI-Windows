// Style cards use default look parameters, not the user's post-edit recipe.
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
type Card = Result<Arc<RenderImage>, String>;
#[derive(PartialEq)]
struct Key {
    generation: u64,
    path: PathBuf,
    engine: usize,
    source: Option<PathBuf>,
    target: Option<PathBuf>,
    monitor: u64,
    edge: u32,
    crop: crop::Crop,
    wide: bool,
    settings: std::collections::BTreeMap<String, String>,
    logs: std::collections::HashMap<String, PathBuf>,
}
#[derive(Default)]
pub struct Cards {
    key: Option<Arc<Key>>,
    frames: Vec<Option<Card>>,
    draft: Option<film::Draft>,
    cancel: Option<Arc<AtomicBool>>,
    active: bool,
    visible: Option<std::ops::Range<usize>>,
}
impl Cards {
    pub fn interrupt(&mut self) {
        self.active = false;
        self.visible = None;
        if let Some(c) = &self.cancel {
            c.store(true, Ordering::Release);
        }
    }
    pub fn retry(&mut self, i: usize) {
        if let Some(slot @ Some(Err(_))) = self.frames.get_mut(i) {
            *slot = None;
        }
    }
}
impl Drop for Cards {
    fn drop(&mut self) {
        if let Some(c) = &self.cancel {
            c.store(true, Ordering::Release)
        }
    }
}
use crate::look_queue::next;
impl Gallery {
    pub fn sync_cards(&mut self, scale: f32, cx: &mut Context<Self>) {
        let (engine, _, looks) = &self.modes[self.engine];
        let profile = |n: usize| self.profiles.get(n.wrapping_sub(1)).cloned();
        let jtl = engine == "jtl";
        let key = self
            .photos
            .get(self.index)
            .filter(|p| !metadata::video(p) && looks.len() > 1 && (jtl || self.source != 0))
            .map(|p| {
                let mut settings = std::collections::BTreeMap::new();
                if jtl {
                    settings.insert(
                        "preview_edge".into(),
                        crate::look_queue::jtl_edge(scale).to_string(),
                    );
                } else {
                    for k in ["arri_display", "backend", "wb", "adaptive"] {
                        if let Some(v) = self.settings.0.get(k) {
                            settings.insert(k.to_owned(), v.clone());
                        }
                    }
                }
                Key {
                    generation: self.generation,
                    path: p.clone(),
                    engine: self.engine,
                    source: if jtl { None } else { profile(self.source) },
                    target: if jtl { None } else { profile(self.target) },
                    monitor: self.monitor_epoch,
                    edge: (208. * scale).round().clamp(260., 384.) as u32,
                    crop: self.crop,
                    wide: self.edit.p3,
                    settings,
                    logs: self.edit.logs.clone(),
                }
            });
        if self.cards.key.as_deref() != key.as_ref() {
            if let Some(c) = &self.cards.cancel {
                c.store(true, Ordering::Release)
            }
            for im in self.cards.frames.drain(..).flatten().flatten() {
                cx.drop_image(im, None);
            }
            self.cards.key = key.map(Arc::new);
            self.cards.draft = None;
            self.cards.frames.resize(looks.len(), None);
        }
        self.cards.active = !self.studio.right
            && !self.ordinary
            && !self.tuning
            && !self.output
            && !self.cropping
            && !self.lib.grid
            && !self.busy
            && !self.studio.running
            && !self.studio.pending
            && !self.decoding
            && self.preview.is_some();
    }
    fn request_card(&mut self, visible: std::ops::Range<usize>, cx: &mut Context<Self>) {
        let cards = &mut self.cards;
        if !cards.active
            || cards.cancel.is_some()
            || self.busy
            || self.studio.running
            || self.studio.pending
        {
            return;
        }
        let Some(key) = cards.key.clone() else { return };
        if key.engine != self.engine
            || key.generation != self.generation
            || key.monitor != self.monitor_epoch
        {
            return;
        }
        let Some(i) = next(self.look, visible, cards.frames.len(), |i| {
            cards.frames[i].is_none()
        }) else {
            return;
        };
        let (engine, _, looks) = &self.modes[self.engine];
        let engine = engine.clone();
        let look = looks[i].0.clone();
        static IDS: AtomicU64 = AtomicU64::new(1);
        let mut draft = cards.draft.take().unwrap_or_else(|| film::Draft {
            edge: key.edge,
            id: IDS.fetch_add(1, Ordering::Relaxed),
            image: None,
            prepared: None,
        });
        let cancel = Arc::new(AtomicBool::new(false));
        cards.cancel = Some(cancel.clone());
        cx.spawn(async move |this, cx| {
            let k = key.clone();
            let (draft, result) = cx
                .background_executor()
                .spawn(async move {
                    let _scope = job::Scope::new(cancel);
                    let result = render(&k, &engine, &look, &mut draft);
                    (draft, result)
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                let interrupted = s
                    .cards
                    .cancel
                    .take()
                    .is_some_and(|c| c.load(Ordering::Acquire));
                if s.cards
                    .key
                    .as_ref()
                    .is_some_and(|current| Arc::ptr_eq(current, &key))
                {
                    if !interrupted {
                        s.cards.frames[i] = Some(result);
                    }
                    s.cards.draft = Some(draft);
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub fn card_rows(
        &mut self,
        range: std::ops::Range<usize>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        // GPUI measures row zero before asking for the actual viewport.
        if self.cards.active
            && self.cards.cancel.is_none()
            && self
                .cards
                .visible
                .replace(range.start * 2..range.end * 2)
                .is_none()
        {
            cx.defer_in(window, |s, _, cx| {
                if let Some(range) = s.cards.visible.take() {
                    s.request_card(range, cx)
                }
            });
        }
        let t = self.theme;
        let looks = &self.modes[self.engine].2;
        range
            .map(|row| {
                let mut line = div().flex().gap_2().h(px(116.)).pb_2();
                for i in row * 2..row * 2 + 2 {
                    let Some((_, label)) = looks.get(i) else {
                        line = line.child(div().flex_1());
                        continue;
                    };
                    let tile = div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .items_center()
                        .justify_center()
                        .text_xs();
                    let tile = match self.cards.frames.get(i).and_then(Option::as_ref) {
                        Some(Ok(im)) => tile.child(
                            img(im.clone())
                                .size_full()
                                .object_fit(ObjectFit::Contain)
                                .rounded(px(8.)),
                        ),
                        Some(Err(_)) => tile.child("预览不可用"),
                        None => tile.child("…"),
                    };
                    line = line.child(
                        self.btn(100 + i, String::new(), i == self.look, cx)
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .p_1()
                            .gap_1()
                            .text_center()
                            .text_xs()
                            .border_1()
                            .border_color(if i == self.look {
                                rgb(t.accent)
                            } else {
                                rgba(0)
                            })
                            .child(tile)
                            .child(div().truncate().child(label.clone())),
                    );
                }
                line
            })
            .collect()
    }
}
fn render(k: &Key, engine: &str, look: &str, draft: &mut film::Draft) -> Card {
    job::check().map_err(|e| e.to_string())?;
    let mut edit = editor::Edit::default();
    edit.logs = k.logs.clone();
    let settings = controls::Settings(k.settings.clone());
    let wide = engine != "jtl" && (k.wide || settings.arri_p3(engine));
    film::render(
        &k.path,
        engine,
        look,
        k.source.clone(),
        k.target.clone(),
        k.crop,
        &settings,
        false,
        true,
        &edit,
        wide,
        false,
        Some(draft),
    )
    .map_err(|e| e.to_string())?;
    let photo = draft.image.take().ok_or("无缩略图输出")?;
    let photo = if photo.width().max(photo.height()) > k.edge {
        photo.thumbnail(k.edge, k.edge)
    } else {
        photo
    };
    if let Some(im) = film::monitor(&photo.to_rgba8(), color::icc(wide)) {
        return Ok(im);
    }
    let mut rgba = if wide { crop::to_srgb(photo) } else { photo }.into_rgba8();
    for px in rgba.chunks_exact_mut(4) {
        px.swap(0, 2)
    }
    Ok(inspect::frame(rgba))
}
