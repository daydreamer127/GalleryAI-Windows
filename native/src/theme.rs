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

pub const METAL: bool = cfg!(feature = "metal-ui");

pub const DARK: Theme = Theme {
    light: false,
    background: 0x121314,
    panel: 0x202123,
    stage: 0x202020,
    text: 0xf5f5f5,
    muted: 0xb9bbbe,
    button: 0x303235,
    selected: 0x53331f,
    hover: 0x44474a,
    accent: 0xf79649,
    on_accent: 0x1b120b,
    line: 0x46484b,
};
pub const LIGHT: Theme = Theme {
    light: true,
    background: 0xf3f4f5,
    panel: 0xffffff,
    stage: 0xeaeaea,
    text: 0x171819,
    muted: 0x515458,
    button: 0xe9eaec,
    selected: 0xffe3cd,
    hover: 0xdadcdf,
    accent: 0xed883c,
    on_accent: 0x1b120b,
    line: 0xd4d6d8,
};

impl Theme {
    pub fn emphasis(self) -> u32 {
        if self.light { 0x913b00 } else { self.accent }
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
                (t.emphasis(), t.panel),
                (t.text, t.background),
                (t.text, t.button),
                (t.text, t.stage),
                (t.text, t.hover),
                (t.text, t.selected),
                (t.muted, t.panel),
                (t.muted, t.stage),
                (t.on_accent, t.accent),
                (t.text, t.panel),
                (t.muted, if t.light { 0xf6f6fa } else { 0x222227 }),
            ] {
                let (x, y) = (luminance(fg), luminance(bg));
                assert!((x.max(y) + 0.05) / (x.min(y) + 0.05) >= 4.5);

            }
        }
    }
}
