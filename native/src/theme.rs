// UI colors only. Never apply the palette to image pixels or ICC transforms.
#[derive(Clone, Copy)]
pub struct Theme {
    pub light: bool,
    pub background: u32,
    pub panel: u32,
    pub stage: u32,
    pub text: u32,
    pub muted: u32,
    pub button: u32,
    pub selected: u32,
    pub hover: u32,
    pub accent: u32,
    pub on_accent: u32,
    pub line: u32,
}

pub const DARK: Theme = Theme {
    light: false,
    background: 0x101119,
    panel: 0x191b27,
    stage: 0x101010,
    text: 0xf1f1fc,
    muted: 0xb5b8d1,
    button: 0x2a2d40,
    selected: 0x424676,
    hover: 0x474b70,
    accent: 0xbac3ff,
    on_accent: 0x171c46,
    line: 0x424660,
};
pub const LIGHT: Theme = Theme {
    light: true,
    background: 0xeff0f9,
    panel: 0xffffff,
    stage: 0xe5e5e5,
    text: 0x191c32,
    muted: 0x505675,
    button: 0xe2e5f6,
    selected: 0xcbd1ff,
    hover: 0xd2d6fa,
    accent: 0x424da5,
    on_accent: 0xffffff,
    line: 0xc6cae1,
};

impl Theme {
    pub fn highlight(self) -> u32 {
        if self.light { 0x5661ba } else { 0xd9ddff }
    }

    fn file() -> Option<std::path::PathBuf> {
        crate::favorites_file().map(|p| p.with_file_name("theme.txt"))
    }
    pub fn load() -> Self {
        match Self::file()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .as_deref()
        {
            Some("light") => LIGHT,
            _ => DARK,
        }
    }
    pub fn toggle(&mut self) -> std::io::Result<()> {
        *self = if self.light { DARK } else { LIGHT };
        if let Some(p) = Self::file() {
            std::fs::create_dir_all(p.parent().unwrap())?;
            std::fs::write(p, if self.light { "light" } else { "dark" })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn luminance(rgb: u32) -> f64 {
        let linear = |v: u32| {
            let x = (v & 255) as f64 / 255.;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(rgb >> 16) + 0.7152 * linear(rgb >> 8) + 0.0722 * linear(rgb)
    }
    #[test]
    fn preview_surround_is_neutral() {
        for t in [DARK, LIGHT] {
            assert_eq!(t.stage, (t.stage & 255) * 0x010101);
        }
    }
    #[test]
    fn readable_controls() {
        for t in [DARK, LIGHT] {
            for (fg, bg) in [
                (t.text, t.background),
                (t.text, t.button),
                (t.text, t.stage),
                (t.text, t.hover),
                (t.text, t.selected),
                (t.muted, t.panel),
                (t.muted, t.stage),
                (t.on_accent, t.accent),
                (t.on_accent, t.highlight()),
                (t.text, if t.light { 0xe1e5fb } else { 0x373b53 }),
                (t.muted, if t.light { 0xe1e5fb } else { 0x1d2036 }),
            ] {
                let (x, y) = (luminance(fg), luminance(bg));
                assert!((x.max(y) + 0.05) / (x.min(y) + 0.05) >= 4.5);
                assert!((bg & 255) >= ((bg >> 8) & 255));
            }
        }
    }
}
