use std::fmt;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::OnceLock;

use iced::Font;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
}

impl ThemeMode {
    pub const OPTIONS: [Self; 3] = [Self::Dark, Self::Light, Self::System];

    pub fn is_light(self, system_light: bool) -> bool {
        match self {
            Self::Dark => false,
            Self::Light => true,
            Self::System => system_light,
        }
    }
}

impl fmt::Display for ThemeMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::System => "System",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorFont {
    Consolas,
    CascadiaMono,
    SegoeUi,
    Figtree,
    SystemMonospace,
}

impl EditorFont {
    const OPTIONS: [Self; 5] = [
        Self::Consolas,
        Self::CascadiaMono,
        Self::SegoeUi,
        Self::Figtree,
        Self::SystemMonospace,
    ];

    pub fn available() -> &'static [Self] {
        static AVAILABLE: OnceLock<Vec<EditorFont>> = OnceLock::new();
        AVAILABLE.get_or_init(|| {
            let mut fonts = iced::advanced::graphics::text::font_system()
                .write()
                .expect("Iced font system");
            let database = fonts.raw().db();
            Self::OPTIONS
                .into_iter()
                .filter(|font| {
                    matches!(font, Self::Figtree | Self::SystemMonospace)
                        || database
                            .faces()
                            .any(|face| face.families.iter().any(|(name, _)| name == font.name()))
                })
                .collect()
        })
    }

    pub fn effective(self) -> Self {
        if matches!(self, Self::SystemMonospace | Self::Figtree)
            || Self::available().contains(&self)
        {
            self
        } else {
            Self::SystemMonospace
        }
    }

    pub fn resolve(self) -> Font {
        match self.effective() {
            Self::SystemMonospace => Font::MONOSPACE,
            named => Font::with_name(named.name()),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Consolas => "Consolas",
            Self::CascadiaMono => "Cascadia Mono",
            Self::SegoeUi => "Segoe UI",
            Self::Figtree => "Figtree",
            Self::SystemMonospace => "System monospace",
        }
    }
}

impl fmt::Display for EditorFont {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FontSize(u8);

impl FontSize {
    pub const OPTIONS: [Self; 8] = [
        Self(12),
        Self(13),
        Self(14),
        Self(15),
        Self(16),
        Self(18),
        Self(20),
        Self(24),
    ];

    pub fn pixels(self) -> f32 {
        self.0.into()
    }
}

impl fmt::Display for FontSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} px", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preferences {
    pub theme: ThemeMode,
    pub animations: bool,
    pub editor_font: EditorFont,
    pub font_size: FontSize,
    pub restore_session: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            animations: true,
            editor_font: if cfg!(windows) {
                EditorFont::Consolas
            } else {
                EditorFont::SystemMonospace
            },
            font_size: FontSize(15),
            restore_session: false,
        }
    }
}

impl Preferences {
    pub fn load(path: &Path) -> Self {
        let mut text = String::new();
        // A preferences file is only a few lines. Bound the read in case a
        // different file is placed at this path.
        if path.is_file()
            && std::fs::File::open(path)
                .and_then(|file| file.take(4097).read_to_string(&mut text))
                .is_ok_and(|bytes| bytes <= 4096)
        {
            Self::decode(&text).unwrap_or_default()
        } else {
            Self::default()
        }
    }

    pub fn save(self, path: &Path) -> io::Result<()> {
        let directory = path
            .parent()
            .ok_or_else(|| io::Error::other("Preferences path has no parent."))?;
        std::fs::create_dir_all(directory)?;
        let mut temp = tempfile::NamedTempFile::new_in(directory)?;
        temp.write_all(self.encode().as_bytes())?;
        temp.as_file().sync_all()?;
        temp.persist(path).map_err(|error| error.error)?;
        Ok(())
    }

    fn encode(self) -> String {
        format!(
            "version=2\ntheme={}\nanimations={}\neditor_font={}\nfont_size={}\nrestore_session={}\n",
            self.theme, self.animations, self.editor_font, self.font_size.0, self.restore_session,
        )
    }

    fn decode(text: &str) -> Option<Self> {
        let mut prefs = Self::default();
        let mut version = None;
        for line in text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
        {
            let (key, value) = line.split_once('=')?;
            match key.trim() {
                "version" => version = Some(value.trim().parse::<u8>().ok()?),
                "theme" => {
                    if let Some(mode) = ThemeMode::OPTIONS
                        .into_iter()
                        .find(|mode| mode.to_string() == value.trim())
                    {
                        prefs.theme = mode;
                    }
                }
                "animations" => prefs.animations = value.trim().parse().unwrap_or(prefs.animations),
                "restore_session" => prefs.restore_session = value.trim().parse().unwrap_or(false),
                "editor_font" => {
                    if let Some(font) = EditorFont::OPTIONS
                        .into_iter()
                        .find(|font| font.name() == value.trim())
                    {
                        prefs.editor_font = font;
                    }
                }
                "font_size" => {
                    if let Ok(size) = value.trim().parse::<u8>()
                        && FontSize::OPTIONS.contains(&FontSize(size))
                    {
                        prefs.font_size = FontSize(size);
                    }
                }
                _ => {}
            }
        }
        let version = version.unwrap_or(1);
        if version == 1 {
            prefs.restore_session = false;
        }
        matches!(version, 1 | 2).then_some(prefs)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum PreferenceChange {
    Theme(ThemeMode),
    Animations(bool),
    Font(EditorFont),
    FontSize(FontSize),
    RestoreSession(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsField {
    Theme,
    Animations,
    Font,
    FontSize,
    RestoreSession,
    Close,
}

impl SettingsField {
    pub const ORDER: [Self; 6] = [
        Self::Theme,
        Self::Animations,
        Self::Font,
        Self::FontSize,
        Self::RestoreSession,
        Self::Close,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_keep_dark_appearance_and_original_editor_font() {
        let prefs = Preferences::default();
        assert_eq!(prefs.theme, ThemeMode::Dark);
        assert!(prefs.animations);
        assert_eq!(prefs.font_size, FontSize(15));
        let expected = if cfg!(windows) {
            EditorFont::Consolas
        } else {
            EditorFont::SystemMonospace
        };
        assert_eq!(prefs.editor_font, expected);
    }

    #[test]
    fn v1_migration_keeps_preferences_and_does_not_enable_recovery() {
        let prefs = Preferences::decode("version=1\ntheme=Light\nanimations=false\neditor_font=Figtree\nfont_size=20\nrestore_session=true").unwrap();
        assert_eq!(prefs.theme, ThemeMode::Light);
        assert_eq!(prefs.editor_font, EditorFont::Figtree);
        assert_eq!(prefs.font_size, FontSize(20));
        assert!(!prefs.animations);
        assert!(!prefs.restore_session);
        assert!(!Preferences::default().restore_session);
        assert!(prefs.encode().starts_with("version=2\n"));
    }

    #[test]
    fn preferences_round_trip_and_persist_animation_off() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("mono").join("preferences.conf");
        let initial = Preferences::default();
        let changed = Preferences {
            theme: ThemeMode::System,
            animations: false,
            editor_font: EditorFont::Figtree,
            font_size: FontSize(20),
            restore_session: true,
        };
        initial.save(&path).unwrap();
        changed.save(&path).unwrap();
        assert_eq!(Preferences::decode(&changed.encode()), Some(changed));
        assert_eq!(Preferences::load(&path), changed);
        assert_eq!(
            std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
            1
        );
    }

    #[test]
    fn missing_malformed_and_unknown_versions_recover_safely() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("preferences.conf");
        assert_eq!(Preferences::load(&path), Preferences::default());
        for bytes in [
            b"invalid line".as_slice(),
            b"version=9\ntheme=Light\n",
            b"\xff",
        ] {
            std::fs::write(&path, bytes).unwrap();
            assert_eq!(Preferences::load(&path), Preferences::default());
        }
        let old = Preferences::decode("theme=Light\nanimations=false").unwrap();
        assert_eq!(old.theme, ThemeMode::Light);
        assert!(!old.animations);
        assert_eq!(old.font_size, Preferences::default().font_size);
    }

    #[test]
    fn rejects_invalid_font_sizes_without_losing_other_preferences() {
        for value in ["0", "17", "255", "500", "large"] {
            let text = format!("version=1\ntheme=Light\nfont_size={value}");
            let prefs = Preferences::decode(&text).unwrap();
            assert_eq!(prefs.font_size, FontSize(15));
            assert_eq!(prefs.theme, ThemeMode::Light);
        }
        for size in FontSize::OPTIONS {
            let prefs = Preferences::decode(&format!("version=1\nfont_size={}", size.0)).unwrap();
            assert_eq!(prefs.font_size, size);
        }
    }

    #[test]
    fn only_system_mode_inherits_the_system_theme() {
        assert!(!ThemeMode::Dark.is_light(true));
        assert!(ThemeMode::Light.is_light(false));
        assert!(!ThemeMode::System.is_light(false));
        assert!(ThemeMode::System.is_light(true));
    }

    #[test]
    fn known_font_choices_resolve_even_when_the_system_face_is_missing() {
        for font in EditorFont::OPTIONS {
            let effective = font.effective();
            assert!(EditorFont::available().contains(&effective));
            if !EditorFont::available().contains(&font) {
                assert_eq!(effective, EditorFont::SystemMonospace);
            }
        }
    }
}
