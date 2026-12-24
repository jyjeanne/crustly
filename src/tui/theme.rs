//! Colours of the interface (docs/tui-redesign.md §9).
//!
//! Everything is drawn with the tokens below, never with a literal colour.
//! What cannot follow them, Ferris and highlighted code, is brought to what
//! the terminal can show by [`Theme::finish`].

use crate::config::{UiConfig, UiTheme};
use ratatui::{
    buffer::Buffer,
    style::{Color, Modifier, Style},
    text::Span,
};

/// Marks text that is not the interface's: a message, a file, a command,
/// what the user types. [`Theme::finish`] takes the mark off, so it never
/// reaches the terminal; blinking has no other use here.
const VERBATIM: Modifier = Modifier::RAPID_BLINK;

/// What the terminal can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Depth {
    /// 24-bit colours.
    True,
    /// The terminal's own 16 colours, on its own background.
    Ansi,
    /// None: `NO_COLOR`.
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Theme {
    pub depth: Depth,
    /// Draw symbols and borders in ASCII.
    pub ascii: bool,
    /// The syntect theme for code.
    pub syntax: &'static str,
    pub bg: Color,
    /// Header, dock, code.
    pub surface: Color,
    /// The chosen row.
    pub selection: Color,
    /// Separators, never text.
    pub border: Color,
    pub text: Color,
    /// Times, hints, labels.
    pub text_muted: Color,
    /// Crustly, the active input.
    pub accent: Color,
    /// Tools, git branch.
    pub accent_soft: Color,
    pub user_bar: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
}

impl Theme {
    pub const DARK: Self = Self {
        depth: Depth::True,
        ascii: false,
        syntax: "base16-ocean.dark",
        bg: Color::Rgb(15, 17, 23),
        surface: Color::Rgb(22, 25, 34),
        selection: Color::Rgb(34, 39, 53),
        border: Color::Rgb(45, 51, 68),
        text: Color::Rgb(226, 232, 240),
        text_muted: Color::Rgb(148, 158, 178),
        accent: Color::Rgb(217, 119, 87),
        accent_soft: Color::Rgb(129, 140, 248),
        user_bar: Color::Rgb(56, 189, 248),
        success: Color::Rgb(52, 211, 153),
        warning: Color::Rgb(251, 191, 36),
        danger: Color::Rgb(248, 113, 113),
    };

    pub const LIGHT: Self = Self {
        depth: Depth::True,
        ascii: false,
        syntax: "base16-ocean.light",
        bg: Color::Rgb(250, 250, 252),
        surface: Color::Rgb(240, 242, 246),
        selection: Color::Rgb(224, 229, 238),
        border: Color::Rgb(200, 205, 215),
        text: Color::Rgb(28, 32, 42),
        text_muted: Color::Rgb(84, 92, 110),
        accent: Color::Rgb(160, 66, 34),
        accent_soft: Color::Rgb(79, 70, 190),
        user_bar: Color::Rgb(3, 92, 140),
        success: Color::Rgb(4, 100, 68),
        warning: Color::Rgb(112, 86, 0),
        danger: Color::Rgb(176, 28, 28),
    };

    pub const ANSI: Self = Self {
        depth: Depth::Ansi,
        ascii: false,
        syntax: "base16-ocean.dark",
        bg: Color::Reset,
        surface: Color::Reset,
        selection: Color::Reset,
        border: Color::DarkGray,
        text: Color::Reset,
        text_muted: Color::DarkGray,
        accent: Color::Red,
        accent_soft: Color::Blue,
        user_bar: Color::Cyan,
        success: Color::Green,
        warning: Color::Yellow,
        danger: Color::LightRed,
    };

    pub const NO_COLOR: Self = Self {
        depth: Depth::None,
        ascii: false,
        syntax: "base16-ocean.dark",
        bg: Color::Reset,
        surface: Color::Reset,
        selection: Color::Reset,
        border: Color::Reset,
        text: Color::Reset,
        text_muted: Color::Reset,
        accent: Color::Reset,
        accent_soft: Color::Reset,
        user_bar: Color::Reset,
        success: Color::Reset,
        warning: Color::Reset,
        danger: Color::Reset,
    };

    /// The theme `[ui]` asks for, as far as this terminal can show it.
    pub fn detect(ui: &UiConfig) -> Self {
        Self::from_env(ui, |name| std::env::var(name).ok())
    }

    fn from_env(ui: &UiConfig, var: impl Fn(&str) -> Option<String>) -> Self {
        let set = |name| var(name).is_some_and(|value| !value.is_empty());
        // Windows Terminal shows 24-bit colours and does not set COLORTERM.
        let all_colours = set("COLORTERM") || set("WT_SESSION");
        let theme = match ui.theme {
            _ if set("NO_COLOR") => Self::NO_COLOR,
            UiTheme::Dark if all_colours => Self::DARK,
            UiTheme::Light if all_colours => Self::LIGHT,
            UiTheme::Light => Self {
                syntax: Self::LIGHT.syntax,
                ..Self::ANSI
            },
            UiTheme::Dark | UiTheme::Terminal => Self::ANSI,
        };
        Self {
            ascii: ui.ascii,
            ..theme
        }
    }

    /// `style`, for text that is not the interface's.
    pub fn verbatim(style: Style) -> Style {
        style.add_modifier(VERBATIM)
    }

    /// The opposite of [`Theme::verbatim`].
    pub fn interface(mut style: Style) -> Style {
        style.add_modifier.remove(VERBATIM);
        style
    }

    /// Whether only the one-row Ferris can be drawn: half blocks are nothing
    /// without colour, nor in ASCII.
    pub fn plain_ferris(&self) -> bool {
        self.ascii || self.depth == Depth::None
    }

    /// Where the next letter goes, in a field on one row.
    pub fn cursor(&self) -> Span<'static> {
        let cursor = if self.ascii { "_" } else { "█" };
        Span::styled(cursor, self.fg(self.accent))
    }

    pub fn fg(&self, color: Color) -> Style {
        Style::new().fg(color)
    }

    pub fn bold(&self, color: Color) -> Style {
        Style::new().fg(color).add_modifier(Modifier::BOLD)
    }

    pub fn text(&self) -> Style {
        self.fg(self.text)
    }

    pub fn muted(&self) -> Style {
        self.fg(self.text_muted)
    }

    /// Patched over the chosen row.
    pub fn chosen(&self) -> Style {
        match self.depth {
            Depth::True => Style::new().bg(self.selection).add_modifier(Modifier::BOLD),
            _ => Style::new().add_modifier(Modifier::BOLD | Modifier::REVERSED),
        }
    }

    /// For a word that must stand out without colour too.
    pub fn badge(&self, color: Color) -> Style {
        match self.depth {
            Depth::None => self.bold(color).add_modifier(Modifier::REVERSED),
            _ => self.bold(color),
        }
    }

    /// Bring a drawn frame to what the terminal can show and the user asked
    /// for.
    pub fn finish(&self, buffer: &mut Buffer) {
        for cell in &mut buffer.content {
            if cell.modifier.contains(VERBATIM) {
                cell.modifier.remove(VERBATIM);
            } else if self.ascii {
                if let Some(ascii) = ascii(cell.symbol()) {
                    cell.set_symbol(ascii);
                }
            }
            // Whatever the terminal's own background is, the text can be read.
            if cell.bg == Color::Reset {
                cell.bg = self.bg;
            }
            if cell.fg == Color::Reset {
                cell.fg = self.text;
            }
            if self.depth == Depth::True {
                continue;
            }
            for color in [&mut cell.fg, &mut cell.bg] {
                if let Color::Rgb(r, g, b) = *color {
                    *color = match self.depth {
                        Depth::None => Color::Reset,
                        _ => nearest(r, g, b),
                    };
                }
            }
        }
    }
}

/// The interface's symbols in ASCII, one column each like them. `None` for
/// what the interface does not draw.
fn ascii(symbol: &str) -> Option<&'static str> {
    Some(match symbol {
        "─" | "—" | "−" | "·" => "-",
        "│" | "▎" | "▌" => "|",
        "╭" | "╮" | "╰" | "╯" | "┌" | "┐" | "└" | "┘" | "├" | "┤" | "┬" | "┴" | "┼" | "✓" => {
            "+"
        }
        "✗" | "×" => "x",
        "●" | "•" => "*",
        "○" => "o",
        "◆" | "█" => "#",
        "▓" => "=",
        "░" => ".",
        "▸" | "▶" | "›" | "→" => ">",
        "←" => "<",
        "↑" => "^",
        "↓" | "▾" => "v",
        "…" => "~",
        "⋯" => ":",
        "’" => "'",
        "⠋" | "⠼" | "⠇" => "|",
        "⠙" | "⠴" | "⠏" => "/",
        "⠹" | "⠦" => "-",
        "⠸" | "⠧" => "\\",
        _ => return None,
    })
}

/// The closest of the 256 indexed colours that every terminal shares.
fn nearest(r: u8, g: u8, b: u8) -> Color {
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let level = |v: u8| {
        let distance = |i: &u8| LEVELS[*i as usize].abs_diff(v);
        (0..6u8).min_by_key(distance).unwrap_or(0)
    };
    Color::Indexed(16 + 36 * level(r) + 6 * level(g) + level(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Color) -> f64 {
        let Color::Rgb(r, g, b) = color else {
            panic!("{color:?} is not a 24-bit colour");
        };
        let linear = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
    }

    fn contrast(a: Color, b: Color) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn at_25_every_text_can_be_read() {
        for t in [Theme::DARK, Theme::LIGHT] {
            for on in [t.bg, t.surface, t.selection] {
                for text in [
                    t.text,
                    t.text_muted,
                    t.accent,
                    t.accent_soft,
                    t.user_bar,
                    t.success,
                    t.warning,
                    t.danger,
                ] {
                    let ratio = contrast(text, on);
                    assert!(ratio >= 4.5, "{text:?} on {on:?}: {ratio:.2}");
                }
            }
        }
    }

    #[test]
    fn the_terminal_decides_the_colours() {
        let mut ui = UiConfig::default();
        let detect = |ui: &UiConfig, vars: &[(&str, &str)]| {
            Theme::from_env(ui, |name| {
                let var = vars.iter().find(|(known, _)| *known == name);
                var.map(|(_, value)| value.to_string())
            })
        };
        let all = [("COLORTERM", "truecolor")];
        let none = [("COLORTERM", "truecolor"), ("NO_COLOR", "1")];
        assert_eq!(detect(&ui, &[]), Theme::ANSI);
        assert_eq!(detect(&ui, &all), Theme::DARK);
        assert_eq!(detect(&ui, &[("WT_SESSION", "x")]), Theme::DARK);
        assert_eq!(detect(&ui, &none), Theme::NO_COLOR);
        assert_eq!(detect(&ui, &[("NO_COLOR", "")]), Theme::ANSI);

        ui.theme = UiTheme::Light;
        assert_eq!(detect(&ui, &all), Theme::LIGHT);
        assert_eq!(detect(&ui, &none), Theme::NO_COLOR);
        // On the terminal's own background, which is said to be light.
        let few = detect(&ui, &[]);
        assert_eq!((few.depth, few.bg), (Depth::Ansi, Color::Reset));
        assert_eq!(few.syntax, Theme::LIGHT.syntax);

        ui.theme = UiTheme::Terminal;
        assert_eq!(detect(&ui, &all), Theme::ANSI);
        ui.ascii = true;
        assert!(detect(&ui, &all).ascii);
    }

    #[test]
    fn a_frame_is_painted_whatever_the_terminal_background() {
        let area = ratatui::layout::Rect::new(0, 0, 1, 1);
        for theme in [Theme::DARK, Theme::LIGHT] {
            let mut buffer = Buffer::empty(area);
            theme.finish(&mut buffer);
            let cell = &buffer[(0, 0)];
            assert_eq!((cell.fg, cell.bg), (theme.text, theme.bg));
        }
    }

    #[test]
    fn ascii_leaves_what_is_not_the_interfaces() {
        let area = ratatui::layout::Rect::new(0, 0, 2, 1);
        let mut buffer = Buffer::empty(area);
        buffer.set_string(0, 0, "→", Style::new());
        buffer.set_string(1, 0, "→", Theme::verbatim(Style::new()));
        let theme = Theme {
            ascii: true,
            ..Theme::DARK
        };
        theme.finish(&mut buffer);
        assert_eq!(buffer[(0, 0)].symbol(), ">");
        assert_eq!(buffer[(1, 0)].symbol(), "→");
        assert!(buffer[(1, 0)].modifier.is_empty());
    }

    #[test]
    fn a_frame_keeps_only_the_colours_the_terminal_has() {
        let area = ratatui::layout::Rect::new(0, 0, 1, 1);
        let drawn = |theme: Theme| {
            let mut buffer = Buffer::empty(area);
            buffer[(0, 0)].fg = Color::Rgb(255, 0, 0);
            theme.finish(&mut buffer);
            buffer[(0, 0)].fg
        };
        assert_eq!(drawn(Theme::DARK), Color::Rgb(255, 0, 0));
        assert_eq!(drawn(Theme::ANSI), Color::Indexed(196));
        assert_eq!(drawn(Theme::NO_COLOR), Color::Reset);
    }
}
