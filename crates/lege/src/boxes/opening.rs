use std::time::Duration;

use gpui::{Animation, AnimationElement, AnimationExt, Div, Hsla, Pixels, Styled, px};

const TIME: Duration = Duration::from_millis(120);
const RISE: Pixels = px(8.0);
const TIME_SHARE_AT_FIRST_FRAME: f32 = 0.05;
const TIME_SHARE_AT_FADE_END: f32 = 0.5;

pub(super) fn dimming(page_cover: Div, dimming: Hsla) -> AnimationElement<Div> {
    page_cover.with_animation(
        "page dimming",
        animation(),
        move |page_cover, time_share| page_cover.bg(dimming.opacity(eased_out(time_share))),
    )
}

pub(super) fn rising(opened_box: Div, scale_factor: f32) -> AnimationElement<Div> {
    opened_box.relative().with_animation(
        "rising box",
        animation(),
        move |opened_box, time_share| {
            let fade_time_share = (time_share / TIME_SHARE_AT_FADE_END).min(1.0);
            let remaining_rise = RISE * (1.0 - eased_out(time_share));
            opened_box
                .opacity(eased_out(fade_time_share))
                .top(whole_screen_pixels(remaining_rise, scale_factor))
        },
    )
}

fn animation() -> Animation {
    Animation::new(TIME).with_easing(|time_share| {
        TIME_SHARE_AT_FIRST_FRAME + (1.0 - TIME_SHARE_AT_FIRST_FRAME) * time_share
    })
}

fn eased_out(time_share: f32) -> f32 {
    1.0 - (1.0 - time_share).powi(3)
}

fn whole_screen_pixels(length: Pixels, scale_factor: f32) -> Pixels {
    (length * scale_factor).round() / scale_factor
}
