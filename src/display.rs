use display_info::DisplayInfo;
use freya::prelude::{Platform, WinitPlatformExt};
use winit::{
  dpi::{PhysicalPosition, PhysicalSize},
  monitor::MonitorHandle,
};

use crate::{config::load_config, warn};

fn overlaps(a: (i32, i32, u32, u32), b: (i32, i32, u32, u32)) -> bool {
  let (x, y, w, h) = (
    i64::from(a.0),
    i64::from(a.1),
    i64::from(a.2),
    i64::from(a.3),
  );
  let (bx, by, bw, bh) = (
    i64::from(b.0),
    i64::from(b.1),
    i64::from(b.2),
    i64::from(b.3),
  );
  x < bx + bw && x + w > bx && y < by + bh && y + h > by
}

/// Windows reports minimized windows (and a stale position from a disconnected monitor can land)
/// far outside every display, e.g. `-32000, -32000`. Only positions that overlap a monitor are
/// worth restoring or saving.
pub fn is_visible_on_any_monitor(
  position: PhysicalPosition<i32>,
  size: PhysicalSize<u32>,
  monitors: impl Iterator<Item = MonitorHandle>,
) -> bool {
  let window = (position.x, position.y, size.width, size.height);
  monitors.into_iter().any(|monitor| {
    let mp = monitor.position();
    let ms = monitor.size();
    overlaps(window, (mp.x, mp.y, ms.width, ms.height))
  })
}

pub fn specific_monitor_or_primary() -> DisplayInfo {
  let config = load_config().unwrap_or_default();
  let displays = DisplayInfo::all().unwrap_or_default();

  if let Some(idx) = config.display_idx {
    if idx >= displays.len() {
      warn!(
        "Saved display index {} is out of bounds ({} displays detected)",
        idx,
        displays.len()
      );

      displays
        .iter()
        .find(|m| m.is_primary)
        .unwrap_or(displays.first().expect("No displays found"))
        .clone()
    } else {
      displays[idx].clone()
    }
  } else {
    displays
      .iter()
      .find(|m| m.is_primary)
      .unwrap_or(displays.first().expect("No displays found"))
      .clone()
  }
}

pub fn window_size_for_display(display: &DisplayInfo) -> PhysicalSize<f64> {
  let monitor_size = (display.width, display.height);

  // https://discourse.glfw.org/t/black-screen-when-setting-window-to-transparent-and-size-to-1920x1080/2585/5
  // We do -1 specifically on the height to fix the Windows hidden taskbar thing
  PhysicalSize::new(
    (monitor_size.0 + 1) as f64 * display.scale_factor as f64,
    (monitor_size.1 - 1) as f64 * display.scale_factor as f64,
  )
}

pub fn update_monitor() {
  let config = load_config().unwrap_or_default();
  let display = specific_monitor_or_primary();
  let monitor_position = (display.x, display.y);

  let new_size = window_size_for_display(&display);

  Platform::get().with_window(None, move |w| {
    if config.window_position.is_none() {
      w.set_outer_position(PhysicalPosition::new(
        monitor_position.0,
        monitor_position.1,
      ));
    }

    let _ = w.request_inner_size(new_size);
  });
}

pub fn save_window_position() {
  Platform::get().with_window(None, |w| {
    let Ok(pos) = w.outer_position() else { return };
    if !is_visible_on_any_monitor(pos, w.inner_size(), w.available_monitors()) {
      return;
    }

    let mut config = load_config().unwrap_or_default();
    let next = Some((pos.x, pos.y));
    if config.window_position == next {
      return;
    }
    config.window_position = next;
    crate::config::save_config(&config);
  });
}

#[cfg(test)]
mod tests {
  use super::overlaps;

  #[test]
  fn rejects_minimized_window_position() {
    assert!(!overlaps((-32000, -32000, 1920, 1080), (0, 0, 1920, 1080)));
  }

  #[test]
  fn accepts_partial_overlap_on_any_monitor() {
    assert!(overlaps((1900, 0, 1920, 1080), (0, 0, 1920, 1080)));
    assert!(overlaps((-1920, 0, 1920, 1080), (-1920, 0, 1920, 1080)));
    assert!(!overlaps((1920, 0, 1920, 1080), (0, 0, 1920, 1080)));
  }
}
