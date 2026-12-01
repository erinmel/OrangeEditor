//! Motion shared by controls, with a context-wide reduced-motion override.
use std::time::Duration;

use egui::{Context, Id, Ui};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Easing {
    None,
    Linear,
    #[default]
    EaseInOut,
    EaseOutCubic,
    SpringSnappy,
}

impl Easing {
    fn apply(self, t: f32) -> f32 {
        match self {
            Self::None => 1.0,
            Self::Linear => t,
            Self::EaseInOut => t * t * (3.0 - 2.0 * t),
            Self::EaseOutCubic => 1.0 - (1.0 - t).powi(3),
            Self::SpringSnappy => {
                let critical = |x: f32| 1.0 - (1.0 + 8.0 * x) * (-8.0 * x).exp();
                (critical(t) / critical(1.0)).clamp(0.0, 1.0)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Motion {
    Micro,
    Selection,
    Overlay,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AnimationConfig {
    pub easing: Easing,
    pub micro: Duration,
    pub selection: Duration,
    pub overlay: Duration,
}

impl Default for AnimationConfig {
    fn default() -> Self {
        Self {
            easing: Easing::EaseInOut,
            micro: Duration::from_millis(120),
            selection: Duration::from_millis(180),
            overlay: Duration::from_millis(220),
        }
    }
}

#[derive(Clone, Copy)]
struct Transition {
    from: f32,
    to: f32,
    start: f64,
}

impl AnimationConfig {
    fn id() -> Id {
        Id::unique("orange-ui-animation")
    }

    pub fn install(ctx: &Context, config: Self) {
        crate::set_visual_override(ctx, Self::id(), Some(config));
    }

    pub fn from_ui(ui: &Ui) -> Self {
        ui.data(|data| data.get_temp(Self::id()))
            .unwrap_or_default()
    }

    /// Enables or disables shared motion in the whole context.
    pub fn set_enabled(ctx: &Context, enabled: bool) {
        crate::set_visual_override(ctx, Self::id().with("disabled"), (!enabled).then_some(true));
    }

    /// Overrides the easing of shared transitions. The curve receives progress in 0..=1.
    pub fn set_curve(ctx: &Context, curve: Option<fn(f32) -> f32>) {
        let id = Self::id().with("curve");
        ctx.data_mut(|data| match curve {
            Some(curve) => {
                data.insert_temp(id, curve);
            }
            None => data.remove::<fn(f32) -> f32>(id),
        });
        ctx.request_repaint();
    }

    pub(crate) fn is_disabled(ui: &Ui) -> bool {
        Self::from_ui(ui).easing == Easing::None
            || ui.style().animation_time <= 0.0
            || ui.data(|data| data.get_temp(Self::id().with("disabled")).unwrap_or(false))
    }

    pub(crate) fn effective_duration(self, ui: &Ui, motion: Motion) -> Duration {
        if self.easing == Easing::None || Self::is_disabled(ui) {
            Duration::ZERO
        } else {
            self.duration(motion)
        }
    }

    /// Native collapsibles read the context style for their layout animation.
    pub(crate) fn with_native_selection<R>(ui: &mut Ui, show: impl FnOnce(&mut Ui) -> R) -> R {
        let ctx = ui.ctx().clone();
        let appearance = ctx.theme();
        let previous = ctx.global_style().animation_time;
        let duration = if previous <= 0.0 {
            Duration::ZERO
        } else {
            Self::from_ui(ui).effective_duration(ui, Motion::Selection)
        };
        let seconds = duration.as_secs_f32();
        if previous == seconds {
            return show(ui);
        }
        ctx.style_mut_of(appearance, |style| style.animation_time = seconds);
        let result = show(ui);
        ctx.style_mut_of(appearance, |style| style.animation_time = previous);
        result
    }

    fn duration(self, motion: Motion) -> Duration {
        match motion {
            Motion::Micro => self.micro,
            Motion::Selection => self.selection,
            Motion::Overlay => self.overlay,
        }
    }

    pub fn animate(self, ui: &Ui, id: Id, target: f32, motion: Motion) -> f32 {
        let duration = self.effective_duration(ui, motion);
        let id = id.with(Self::id());
        if duration.is_zero() {
            ui.data_mut(|data| data.remove::<Transition>(id));
            return target;
        }
        let curve = ui.data(|data| data.get_temp::<fn(f32) -> f32>(Self::id().with("curve")));
        let now = ui.input(|input| input.time);
        let (value, moving) = ui.data_mut(|data| {
            let transition = data.get_temp_mut_or_insert_with(id, || Transition {
                from: target,
                to: target,
                start: now,
            });
            #[expect(
                clippy::cast_possible_truncation,
                reason = "progress is bounded to 0..=1"
            )]
            let progress =
                ((now - transition.start) / duration.as_secs_f64()).clamp(0.0, 1.0) as f32;
            let eased = if progress > 0.0 && progress < 1.0 {
                let curved =
                    curve.map_or_else(|| self.easing.apply(progress), |curve| curve(progress));
                if curved.is_finite() {
                    curved.clamp(0.0, 1.0)
                } else {
                    self.easing.apply(progress)
                }
            } else {
                progress
            };
            let value = egui::lerp(transition.from..=transition.to, eased);
            if transition.to != target {
                *transition = Transition {
                    from: value,
                    to: target,
                    start: now,
                };
                (value, value != target)
            } else {
                (value, progress < 1.0 && transition.from != target)
            }
        });
        if moving {
            ui.ctx().request_repaint();
        }
        value
    }
}

#[cfg(test)]
#[test]
fn a_context_curve_applies_to_existing_callers_and_can_be_disabled() {
    let ctx = Context::default();
    AnimationConfig::set_curve(&ctx, Some(|progress| progress * progress));
    let config = AnimationConfig {
        easing: Easing::Linear,
        micro: Duration::from_secs(1),
        ..AnimationConfig::default()
    };
    let frame = |time, target| {
        let mut current = 0.0;
        ctx.run_ui(
            egui::RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ui| {
                current = config.animate(ui, Id::unique("curve-test"), target, Motion::Micro);
            },
        )
        .drop_without_applying_deltas();
        current
    };
    assert_eq!(frame(0.0, 0.0), 0.0);
    assert_eq!(frame(0.5, 1.0), 0.0);
    assert_eq!(frame(1.0, 1.0), 0.25);
    AnimationConfig::set_enabled(&ctx, false);
    assert_eq!(frame(1.25, 1.0), 1.0);
    AnimationConfig::set_enabled(&ctx, true);
    AnimationConfig::set_curve(&ctx, None);
    assert_eq!(frame(1.5, 1.0), 1.0);
}

#[cfg(test)]
#[test]
fn resubmitting_host_appearance_does_not_keep_the_viewport_awake() {
    let ctx = Context::default();
    let config = AnimationConfig::default();
    for _ in 0..4 {
        ctx.run_ui(Default::default(), |ui| {
            AnimationConfig::install(&ctx, config);
            AnimationConfig::set_enabled(&ctx, false);
            crate::UiTokens::set_scrollbar_thumb_radius(&ctx, Some(3));
            crate::overlay::close_id(&ctx, Id::unique("already-closed"));
            crate::patterns::progress(ui, crate::UiTokens::resolve(&ctx), None, "Loading");
        })
        .drop_without_applying_deltas();
    }
    assert!(!ctx.has_requested_repaint());
    AnimationConfig::set_enabled(&ctx, true);
    assert!(ctx.has_requested_repaint());
}
