use crate::scale::ScaleFactor;
use crate::{InputArea, LayerWindow};

use super::{
    blur,
    layer::{self, Settings},
    surface::{Content, OpenWindow, Role},
};

impl OpenWindow {
    // settings changed by input or services reach the compositor before anything is drawn
    pub fn update_surface(&mut self, content: &Content) {
        // a normal window's title and size are only read when it opens
        let Content::Layer(window) = content else {
            return;
        };

        // the compositor sizes lock screens itself, and never lets them hide.
        // input regions and blur are layer settings, and a lock surface must
        // not be committed without a buffer, so only layer windows get them.
        if !matches!(self.role, Role::Layer { .. }) {
            return;
        }

        self.update_input_region(window);
        self.update_background_blur(window);

        let Role::Layer {
            surface: layer_surface,
            settings: current,
        } = &mut self.role
        else {
            return;
        };

        let settings = Settings::from(window);

        if settings == *current {
            return;
        }

        let was_visible = current.visible;

        *current = settings;

        // the rest waits until the window shows again, which sends every setting
        if !settings.visible {
            if was_visible {
                self.hide();
            }

            return;
        }

        /*
         * a commit without a buffer also shows a hidden window again,
         * the compositor answers with a configure and drawing starts there
         */
        layer::apply(layer_surface, &settings, self.scale_factor);

        /*
         * after being hidden the surface was unmapped, which can leave the
         * swapchain unable to show anything ever again: the first frame after
         * showing starts it over, and retries a present the gpu skips
         */
        if !was_visible {
            self.mapping = self.mapping.shown();

            self.gpu.refresh();
            self.retries = 3;
        }

        self.role.commit();
    }

    // only a changed region is sent, it takes effect with the next commit like the rest
    pub fn update_input_region(&mut self, window: &LayerWindow) {
        if window.input_region == self.input_region {
            return;
        }

        self.input_region = window.input_region.clone();

        let surface = self.role.wl_surface();

        // no region set means the whole window takes the pointer again
        let Some(areas) = &self.input_region else {
            surface.set_input_region(None);

            self.role.commit();

            return;
        };

        let region = self.compositor.create_region(&self.qh, ());

        for area in areas {
            let area = scaled_region(*area, self.scale_factor);
            region.add(area.x, area.y, area.width, area.height);
        }

        surface.set_input_region(Some(&region));

        // the surface keeps its own copy, so the region can go right away
        region.destroy();

        /*
         * the region is a request, like every other setting, and it only
         * reaches the compositor with the next commit. when nothing else
         * changed there is no other commit coming, and the surface would
         * keep the old region for good: a window that should let the
         * pointer through would swallow every click.
         */
        self.role.commit();
    }

    /*
     * the blur region the compositor has is the last one that was sent; it is
     * resolved again every frame so a resize or a scale change sends it anew
     */
    pub fn update_background_blur(&mut self, window: &LayerWindow) {
        let resolved = blur::resolve(
            window.blur.as_ref(),
            self.width,
            self.height,
            self.scale_factor,
        );

        if resolved == self.blur {
            return;
        }

        self.blur = resolved.clone();

        let Some(effect) = &self.background_effect else {
            return;
        };

        // no region takes the effect away
        let Some(areas) = resolved else {
            effect.set_blur_region(None);

            self.role.commit();

            return;
        };

        let region = self.compositor.create_region(&self.qh, ());

        for area in areas {
            region.add(area.x, area.y, area.width, area.height);
        }

        effect.set_blur_region(Some(&region));

        // the effect keeps its own copy, so the region can go right away
        region.destroy();

        // the region only reaches the compositor with a commit
        self.role.commit();
    }

    fn hide(&mut self) {
        // already gone, the buffer was taken away once and the compositor knows
        if self.mapping.is_hidden() {
            return;
        }

        self.mapping = self.mapping.hidden();

        // taking the buffer away unmaps the window and gives back its reserved space
        self.role.wl_surface().attach(None, 0, 0);

        self.role.commit();

        // nothing is drawn until showing the window brings a new configure
        self.width = 0;
        self.height = 0;

        // a frame callback asked for before hiding may never come
        self.frame_requested = false;
    }
}

// round outward so a fractional scale does not leave the edge of a clickable area out
pub(super) fn scaled_region(area: InputArea, scale_factor: ScaleFactor) -> InputArea {
    let factor = f64::from(scale_factor.get());
    let x = (f64::from(area.x) * factor).floor() as i32;
    let y = (f64::from(area.y) * factor).floor() as i32;
    let right = ((f64::from(area.x) + f64::from(area.width)) * factor).ceil() as i32;
    let bottom = ((f64::from(area.y) + f64::from(area.height)) * factor).ceil() as i32;

    InputArea {
        x,
        y,
        width: if area.width > 0 {
            right.saturating_sub(x)
        } else {
            0
        },
        height: if area.height > 0 {
            bottom.saturating_sub(y)
        } else {
            0
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_input_regions_cover_their_edges_and_preserve_empty_areas() {
        let area = InputArea {
            x: 1,
            y: -1,
            width: 3,
            height: 2,
        };

        assert_eq!(scaled_region(area, ScaleFactor::default()), area);
        assert_eq!(
            scaled_region(area, ScaleFactor::new(1.5)),
            InputArea {
                x: 1,
                y: -2,
                width: 5,
                height: 4
            },
        );

        let empty = InputArea {
            width: 0,
            height: 0,
            ..area
        };
        let scaled = scaled_region(empty, ScaleFactor::new(1.5));
        assert_eq!((scaled.width, scaled.height), (0, 0));
    }
}
