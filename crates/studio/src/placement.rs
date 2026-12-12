use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
use winit::{
    dpi::{PhysicalPosition, PhysicalSize},
    event_loop::ActiveEventLoop,
    window::{Fullscreen, Window, WindowAttributes},
};

#[derive(Clone, Debug, Deserialize, Serialize)]
struct SavedPlacement {
    monitor: Option<String>,
    offset: [f64; 2],
    size: [f64; 2],
}

/// Remembers a window's windowed placement across launches and display changes.
pub struct Placement {
    saved: Option<SavedPlacement>,
    dirty: bool,
}

impl Placement {
    /// Reads the placement file before the event loop starts.
    pub fn load() -> Self {
        Self {
            saved: read_placement(&placement_path()),
            dirty: false,
        }
    }

    /// Applies saved windowed bounds, converting logical bounds at the active monitor DPI.
    pub fn attributes(&self, el: &ActiveEventLoop, attrs: WindowAttributes) -> WindowAttributes {
        let Some(saved) = self.saved.as_ref() else {
            return attrs;
        };
        let monitors: Vec<_> = el.available_monitors().collect();
        let monitor = saved
            .monitor
            .as_ref()
            .and_then(|name| monitors.iter().find(|m| m.name().as_ref() == Some(name)))
            .cloned()
            .or_else(|| el.primary_monitor())
            .or_else(|| monitors.first().cloned());
        let Some(monitor) = monitor else {
            return attrs;
        };
        let (x, y, width, height) =
            saved.restore(monitor.position(), monitor.size(), monitor.scale_factor());
        attrs
            .with_position(PhysicalPosition::new(x, y))
            .with_inner_size(PhysicalSize::new(width, height))
    }

    /// Recovers a window whose monitor disappeared by making it windowed on the primary display.
    pub fn check(&mut self, w: &Window) {
        if w.is_minimized() == Some(true) {
            return;
        }
        let monitors: Vec<_> = w.available_monitors().collect();
        if monitors.is_empty() {
            return;
        }
        let Some(position) = w.outer_position().ok() else {
            return;
        };
        let size = w.outer_size();
        let lost_fullscreen = w.fullscreen().is_some()
            && self
                .saved
                .as_ref()
                .and_then(|s| s.monitor.as_ref())
                .is_some_and(|name| !monitors.iter().any(|m| m.name().as_ref() == Some(name)));
        if !lost_fullscreen
            && monitors.iter().any(|m| {
                intersects(
                    (position.x, position.y, size.width, size.height),
                    (
                        m.position().x,
                        m.position().y,
                        m.size().width,
                        m.size().height,
                    ),
                )
            })
        {
            return;
        }
        if let Some(primary) = w.primary_monitor().or_else(|| monitors.first().cloned()) {
            let origin = primary.position();
            let area = primary.size();
            let (x, y) = visible_position(
                (position.x, position.y, size.width, size.height),
                (origin.x, origin.y, area.width, area.height),
            );
            w.set_fullscreen(None::<Fullscreen>);
            if size.width > area.width || size.height > area.height {
                let _ = w
                    .request_inner_size(PhysicalSize::new(area.width * 3 / 4, area.height * 3 / 4));
            }
            w.set_outer_position(PhysicalPosition::new(x, y));
        }
    }

    /// Captures current windowed bounds in logical units relative to its monitor.
    pub fn remember(&mut self, w: &Window) {
        if w.fullscreen().is_some() || w.is_maximized() || w.is_minimized() == Some(true) {
            return;
        }
        let Some(position) = w.outer_position().ok() else {
            return;
        };
        let size = w.outer_size();
        let Some(monitor) = best_monitor(
            position.x,
            position.y,
            size.width,
            size.height,
            w.available_monitors(),
        ) else {
            return;
        };
        let origin = monitor.position();
        let scale = monitor.scale_factor().max(0.1);
        let size = w.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.saved = Some(SavedPlacement {
            monitor: monitor.name(),
            offset: [
                (position.x - origin.x) as f64 / scale,
                (position.y - origin.y) as f64 / scale,
            ],
            size: [size.width as f64 / scale, size.height as f64 / scale],
        });
        self.dirty = true;
    }

    /// Writes the latest placement after the event loop has ended.
    pub fn save(&self) {
        if !self.dirty {
            return;
        }
        if let Some(saved) = &self.saved
            && let Err(error) = write_placement(&placement_path(), saved)
        {
            eprintln!("Could not save studio window position: {error}");
        }
    }
}
fn read_placement(path: &Path) -> Option<SavedPlacement> {
    let p: SavedPlacement = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    (p.size.iter().all(|n| *n > 0. && *n < 100000.) && p.offset.iter().all(|n| n.abs() < 100000.))
        .then_some(p)
}
fn write_placement(path: &Path, saved: &SavedPlacement) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, serde_json::to_vec_pretty(saved)?)?;
    fs::rename(tmp, path)
}

fn placement_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../local")
        .join("placement.json")
}

type Rect = (i32, i32, u32, u32);
impl SavedPlacement {
    fn restore(&self, origin: PhysicalPosition<i32>, area: PhysicalSize<u32>, scale: f64) -> Rect {
        let x = origin
            .x
            .saturating_add((self.offset[0] * scale).round() as i32);
        let y = origin
            .y
            .saturating_add((self.offset[1] * scale).round() as i32);
        let width = ((self.size[0] * scale).round() as u32)
            .max(320)
            .min(area.width.saturating_sub(24).max(1));
        let height = ((self.size[1] * scale).round() as u32)
            .max(220)
            .min(area.height.saturating_sub(96).max(1));
        let (x, y) = visible_position(
            (x, y, width + 24, height + 96),
            (origin.x, origin.y, area.width, area.height),
        );
        (x, y, width, height)
    }
}
fn intersects((x, y, width, height): Rect, (mx, my, mw, mh): Rect) -> bool {
    let right = i64::from(x) + i64::from(width);
    let bottom = i64::from(y) + i64::from(height);
    right > i64::from(mx)
        && bottom > i64::from(my)
        && i64::from(x) < i64::from(mx) + i64::from(mw)
        && i64::from(y) < i64::from(my) + i64::from(mh)
}

fn visible_position((x, y, width, height): Rect, (mx, my, mw, mh): Rect) -> (i32, i32) {
    (
        x.clamp(mx, mx.saturating_add(mw.saturating_sub(width) as i32)),
        y.clamp(my, my.saturating_add(mh.saturating_sub(height) as i32)),
    )
}

fn best_monitor<I>(
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    monitors: I,
) -> Option<winit::monitor::MonitorHandle>
where
    I: IntoIterator<Item = winit::monitor::MonitorHandle>,
{
    monitors
        .into_iter()
        .filter(|m| {
            let p = m.position();
            let s = m.size();
            intersects((x, y, width, height), (p.x, p.y, s.width, s.height))
        })
        .max_by_key(|m| {
            let p = m.position();
            let s = m.size();
            let left = i64::from(x).max(i64::from(p.x));
            let top = i64::from(y).max(i64::from(p.y));
            let right = (i64::from(x) + i64::from(width)).min(i64::from(p.x) + i64::from(s.width));
            let bottom =
                (i64::from(y) + i64::from(height)).min(i64::from(p.y) + i64::from(s.height));
            (right - left) * (bottom - top)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persistence_and_corrupt_file_fallback() {
        let file =
            std::env::temp_dir().join(format!("companion-placement-{}.json", std::process::id()));
        let mut saved = SavedPlacement {
            monitor: Some("Secondary".into()),
            offset: [25., 75.],
            size: [900., 600.],
        };
        write_placement(&file, &saved).unwrap();
        saved.offset[0] = 125.;
        write_placement(&file, &saved).unwrap();
        let restored = read_placement(&file).unwrap();
        assert_eq!(restored.monitor, saved.monitor);
        assert_eq!(restored.offset, saved.offset);
        saved.size[1] = -1.;
        write_placement(&file, &saved).unwrap();
        assert!(read_placement(&file).is_none());
        fs::write(&file, b"{").unwrap();
        assert!(read_placement(&file).is_none());
        fs::remove_file(file).unwrap();
    }
    #[test]
    fn negative_origins() {
        assert!(intersects((-1600, 100, 800, 600), (-1920, 0, 1920, 1080)));
        assert!(!intersects((-2200, 0, 200, 200), (-1920, 0, 1920, 1080)));
    }
    #[test]
    fn recovery_fits_entire_window() {
        assert_eq!(
            visible_position((-1800, -300, 1280, 720), (0, 0, 1920, 1080)),
            (0, 0)
        );
        assert_eq!(
            visible_position((3000, 900, 1280, 720), (-1920, 0, 1920, 1080)),
            (-1280, 360)
        );
    }
    #[test]
    fn restore_converts_logical_units_and_limits_oversize() {
        let saved = SavedPlacement {
            monitor: None,
            offset: [100., 50.],
            size: [800., 600.],
        };
        assert_eq!(
            saved.restore((-1920, 0).into(), (1920, 1080).into(), 1.5),
            (-1770, 75, 1200, 900)
        );
        assert_eq!(
            saved.restore((0, 0).into(), (1024, 768).into(), 2.),
            (0, 0, 1000, 672)
        );
    }
}
