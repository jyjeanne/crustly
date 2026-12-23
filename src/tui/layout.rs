//! Where things go on screen (docs/tui-redesign.md §4). Pure: the same
//! terminal and the same wishes always give the same zones.

use ratatui::layout::Rect;

/// Smaller terminals show nothing useful, and cannot show what is to be
/// approved.
pub const MIN_WIDTH: u16 = 40;
pub const MIN_HEIGHT: u16 = 10;
/// From this width the drawer has a place of its own.
pub const DOCK_MIN_WIDTH: u16 = 110;
pub const DRAWER_WIDTH: u16 = 32;
pub const DRAWER_MIN_HEIGHT: u16 = 16;
/// The transcript never gets fewer rows than this.
const MIN_TRANSCRIPT: u16 = 3;

/// How much a terminal has room for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    /// The essential: model, context, mode, `F1`.
    Small,
    Medium,
    Wide,
}

impl Size {
    pub fn of(terminal: Rect) -> Self {
        if terminal.width < 60 || terminal.height < DRAWER_MIN_HEIGHT {
            Self::Small
        } else if terminal.width < DOCK_MIN_WIDTH {
            Self::Medium
        } else {
            Self::Wide
        }
    }
}

pub fn too_small(terminal: Rect) -> bool {
    terminal.width < MIN_WIDTH || terminal.height < MIN_HEIGHT
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zones {
    pub header: Rect,
    pub transcript: Rect,
    /// One row above the dock, there even when it is blank: the transcript
    /// does not move when a reply starts or ends. Empty on a small terminal.
    pub activity: Rect,
    pub drawer: Option<Drawer>,
    pub dock: Rect,
    pub status: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawer {
    /// Beside the transcript.
    Docked(Rect),
    /// Covering a part of it.
    Over(Rect),
}

/// Whether the drawer is on screen. `wanted`: what the user chose, if they
/// did.
pub fn drawer_shown(terminal: Rect, wanted: Option<bool>) -> bool {
    match Size::of(terminal) {
        Size::Small => false,
        Size::Medium => wanted == Some(true),
        Size::Wide => wanted != Some(false),
    }
}

/// The zones of the chat, and of a screen, which leaves `activity` out.
pub fn zones(terminal: Rect, dock: u16, activity: bool, drawer: bool) -> Zones {
    let row = |y: u16, height: u16| Rect {
        y: terminal.y + y,
        height,
        ..terminal
    };
    let header = 1.min(terminal.height);
    let status = 1.min(terminal.height - header);
    let activity = u16::from(activity && Size::of(terminal) != Size::Small);
    let left = terminal.height - header - status - activity.min(terminal.height - header - status);
    let dock = dock.min(left.saturating_sub(MIN_TRANSCRIPT));
    let mut transcript = row(header, left - dock);
    let drawer = (drawer && Size::of(terminal) != Size::Small).then(|| {
        let place = Rect {
            x: transcript.right() - DRAWER_WIDTH,
            width: DRAWER_WIDTH,
            ..transcript
        };
        if Size::of(terminal) == Size::Wide {
            transcript.width -= DRAWER_WIDTH;
            Drawer::Docked(place)
        } else {
            Drawer::Over(place)
        }
    });
    Zones {
        header: row(0, header),
        transcript,
        activity: row(header + left - dock, activity),
        drawer,
        dock: row(header + left - dock + activity, dock),
        status: row(terminal.height - status, status),
    }
}

/// Rows of the input box. `visual_rows`: after wrapping.
pub fn input_rows(visual_rows: u16, terminal_height: u16) -> u16 {
    let max = (terminal_height / 3).saturating_sub(2).clamp(1, 8);
    visual_rows.clamp(1, max) + 2
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terminal(width: u16, height: u16) -> Rect {
        Rect::new(0, 0, width, height)
    }

    #[test]
    fn at_21_the_drawer_docks_from_110_columns() {
        let place = |width, height, wanted| {
            let terminal = terminal(width, height);
            zones(terminal, 3, true, drawer_shown(terminal, wanted)).drawer
        };
        assert_eq!(place(109, 30, None), None);
        assert!(matches!(place(109, 30, Some(true)), Some(Drawer::Over(_))));
        assert!(matches!(place(110, 30, None), Some(Drawer::Docked(r)) if r.width == 32));
        assert_eq!(place(110, 30, Some(false)), None);
        for wanted in [None, Some(true)] {
            assert_eq!(place(110, 15, wanted), None);
            assert_eq!(place(59, 30, wanted), None);
        }
    }

    #[test]
    fn the_zones_fill_the_terminal_without_overlap() {
        for width in 0..150 {
            for height in 0..50 {
                for dock in [0, 3, 5, 25] {
                    for shown in [false, true] {
                        let all = terminal(width, height);
                        let z = zones(all, dock, true, shown);
                        let rows = [z.header, z.transcript, z.activity, z.dock, z.status];
                        let mut y = 0;
                        for zone in rows {
                            assert_eq!(zone.y, y, "{all:?} {z:?}");
                            y += zone.height;
                        }
                        assert_eq!(y, height);
                        if !too_small(all) {
                            assert!(z.transcript.height >= MIN_TRANSCRIPT, "{all:?} {z:?}");
                            assert_eq!(z.status.height, 1);
                            // An approval always has its five rows.
                            assert!(z.dock.height >= dock.min(5), "{all:?} {z:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_input_takes_a_third_at_most() {
        assert_eq!(input_rows(1, 10), 3);
        assert_eq!(input_rows(9, 10), 3);
        assert_eq!(input_rows(9, 24), 8);
        assert_eq!(input_rows(3, 24), 5);
        assert_eq!(input_rows(99, 80), 10);
        assert_eq!(input_rows(0, 0), 3);
    }
}
