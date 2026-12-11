use smithay_client_toolkit::reexports::protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1::{Event as ManagerEvent, ExtBackgroundEffectManagerV1},
    ext_background_effect_surface_v1::{Event as SurfaceEvent, ExtBackgroundEffectSurfaceV1},
};
use wayland_client::{
    Connection, Dispatch, QueueHandle,
    protocol::wl_region::{self, WlRegion},
};

use crate::scale::ScaleFactor;
use crate::{BackgroundBlur, InputArea};

use super::{WaylandState, update::scaled_region};

// the manager only reports what the compositor can do, the region does the work
impl Dispatch<ExtBackgroundEffectManagerV1, ()> for WaylandState {
    fn event(
        _: &mut Self,
        _: &ExtBackgroundEffectManagerV1,
        _: ManagerEvent,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

// the effect surface never sends events either
impl Dispatch<ExtBackgroundEffectSurfaceV1, ()> for WaylandState {
    fn event(
        _: &mut Self,
        _: &ExtBackgroundEffectSurfaceV1,
        _: SurfaceEvent,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

// a region never sends events, but wayland-client still needs somewhere to send them
impl Dispatch<WlRegion, ()> for WaylandState {
    fn event(
        _: &mut Self,
        _: &WlRegion,
        _: wl_region::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

// what the compositor is asked to blur, in surface pixels; none is nothing
pub fn resolve(
    blur: Option<&BackgroundBlur>,
    width: u32,
    height: u32,
    scale_factor: ScaleFactor,
) -> Option<Vec<InputArea>> {
    match blur {
        None => None,

        // the whole surface, which the compositor already clips to its size
        Some(BackgroundBlur::Full) => Some(vec![InputArea {
            x: 0,
            y: 0,
            width: width as i32,
            height: height as i32,
        }]),

        Some(BackgroundBlur::Region(areas)) => Some(
            areas
                .iter()
                .copied()
                .map(|area| scaled_region(area, scale_factor))
                .collect(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_the_blur_region_in_surface_pixels() {
        assert_eq!(resolve(None, 100, 40, ScaleFactor::default()), None);

        assert_eq!(
            resolve(Some(&BackgroundBlur::Full), 100, 40, ScaleFactor::default()),
            Some(vec![InputArea {
                x: 0,
                y: 0,
                width: 100,
                height: 40
            }]),
        );

        let area = InputArea {
            x: 1,
            y: 1,
            width: 3,
            height: 2,
        };

        assert_eq!(
            resolve(
                Some(&BackgroundBlur::Region(vec![area])),
                100,
                40,
                ScaleFactor::new(1.5)
            ),
            Some(vec![scaled_region(area, ScaleFactor::new(1.5))]),
        );
    }
}
