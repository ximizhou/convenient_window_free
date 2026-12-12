use crate::config::{ActionKind, HotzoneAction};
use crate::ipc::messages::HelperMessage;
use crate::platform;
use crate::platform::Point;
use anyhow::{bail, Result};
use serde_json::json;
use std::process::Command;
use tokio::sync::broadcast;

pub struct ActionDispatcher {
    event_tx: broadcast::Sender<HelperMessage>,
    #[cfg(target_os = "windows")]
    queued_floating: std::sync::Mutex<Vec<FloatingAction>>,
}

#[cfg(target_os = "windows")]
pub(crate) struct FloatingAction {
    pub source: String,
    pub target: platform::WindowHandle,
}

impl ActionDispatcher {
    pub fn new(event_tx: broadcast::Sender<HelperMessage>) -> Self {
        Self {
            event_tx,
            #[cfg(target_os = "windows")]
            queued_floating: std::sync::Mutex::default(),
        }
    }

    pub fn dispatch_at_with_modifiers(
        &self,
        action: &HotzoneAction,
        source: &str,
        target_point: Option<Point>,
        routing_modifiers: u8,
    ) -> Result<()> {
        self.dispatch_scaled_at_with_modifiers(action, source, 1.0, target_point, routing_modifiers)
    }

    pub fn dispatch_for_window_with_modifiers(
        &self,
        action: &HotzoneAction,
        source: &str,
        point: Option<Point>,
        target: Option<platform::WindowHandle>,
        modifiers: u8,
    ) -> Result<()> {
        if action.kind == ActionKind::Shortcut {
            if let Some(target) = target {
                if platform::window_shortcut_at(required_value(action, "shortcut")?, target)? {
                    self.report_trigger(action, source);
                    return Ok(());
                }
            }
        }
        #[cfg(target_os = "windows")]
        if action.kind == ActionKind::ToggleFloatingStash {
            return self.queue_floating(source, None, target);
        }
        self.dispatch_at_with_modifiers(action, source, point, modifiers)
    }

    #[cfg(target_os = "windows")]
    fn queue_floating(
        &self,
        source: &str,
        point: Option<Point>,
        target: Option<platform::WindowHandle>,
    ) -> Result<()> {
        let target = platform::windows::floating_stash::action_target(point, target)?;
        self.queued_floating
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(FloatingAction {
                source: source.to_owned(),
                target,
            });
        Ok(())
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn take_floating(&self) -> Vec<FloatingAction> {
        std::mem::take(
            &mut *self
                .queued_floating
                .lock()
                .unwrap_or_else(|e| e.into_inner()),
        )
    }

    #[cfg(target_os = "windows")]
    pub(crate) fn report_floating(&self, source: &str) {
        self.report_trigger(
            &HotzoneAction {
                kind: ActionKind::ToggleFloatingStash,
                value: None,
            },
            source,
        );
    }

    fn report_trigger(&self, action: &HotzoneAction, source: &str) {
        let _ = self.event_tx.send(HelperMessage::new(
            "action.triggered",
            json!({ "source": source, "kind": action.kind, "value": action.value }),
        ));
    }

    pub fn dispatch_scaled_at_with_modifiers(
        &self,
        action: &HotzoneAction,
        source: &str,
        scale: f32,
        target_point: Option<Point>,
        routing_modifiers: u8,
    ) -> Result<()> {
        if action.kind == ActionKind::None {
            return Ok(());
        }
        match action.kind {
            ActionKind::None => Ok(()),
            ActionKind::Shortcut => {
                platform::send_shortcut_with_modifiers(
                    required_value(action, "shortcut")?,
                    routing_modifiers,
                )?;
                Ok(())
            }
            ActionKind::ShowDesktop => platform::show_desktop_with_modifiers(routing_modifiers),
            ActionKind::ToggleWindowTopmost => {
                let (title, topmost) = platform::toggle_window_topmost_at(target_point)?;
                let _ = self.event_tx.send(HelperMessage::new(
                    "runtime.status",
                    json!({ "code": "window_topmost_changed", "params": { "title": title, "topmost": topmost } }),
                ));
                Ok(())
            }
            ActionKind::ToggleFloatingStash => {
                #[cfg(target_os = "windows")]
                return self.queue_floating(source, target_point, None);
                #[cfg(not(target_os = "windows"))]
                bail!("floating stash is unavailable on this platform");
            }
            ActionKind::LockScreen => platform::lock_screen(),
            ActionKind::VolumeAdjust => platform::adjust_at(
                platform::adjustment::Kind::Volume,
                scaled_adjustment_delta(required_value(action, "volume adjustment")?, scale)?,
                target_point,
            ),
            ActionKind::BrightnessAdjust => platform::adjust_at(
                platform::adjustment::Kind::Brightness,
                scaled_adjustment_delta(required_value(action, "brightness adjustment")?, scale)?,
                target_point,
            ),
            ActionKind::OpenCommand => {
                let command = required_value(action, "command")?;
                dispatch_command(
                    command,
                    &self.event_tx,
                    crate::desktop_owner::managed(),
                    crate::desktop_owner::elevated(),
                )?;
                Ok(())
            }
            ActionKind::HostAction => {
                let value = required_value(action, "host action")?;
                let _ = self.event_tx.send(HelperMessage::new(
                    "host.action",
                    json!({
                        "kind": "redirect",
                        "value": value,
                        "source": source
                    }),
                ));
                Ok(())
            }
        }?;

        self.report_trigger(action, source);

        Ok(())
    }
}

fn dispatch_command(
    command: &str,
    events: &broadcast::Sender<HelperMessage>,
    managed: bool,
    elevated: bool,
) -> Result<()> {
    if managed {
        events.send(HelperMessage::new(
            "desktop.command",
            json!({ "command": command }),
        ))?;
        return Ok(());
    }
    if elevated {
        bail!("Run commands through the ordinary-permission desktop host");
    }
    #[cfg(target_os = "windows")]
    Command::new("cmd").args(["/C", command]).spawn()?;
    #[cfg(not(target_os = "windows"))]
    Command::new("sh").args(["-c", command]).spawn()?;
    Ok(())
}

fn scaled_adjustment_delta(value: &str, scale: f32) -> Result<f32> {
    let base = value.trim().parse::<f32>()?;
    if !base.is_finite() || base == 0.0 || !scale.is_finite() || scale <= 0.0 {
        bail!("adjustment requires finite non-zero delta and positive scale");
    }
    Ok((base * scale).clamp(-0.12, 0.12))
}

fn required_value<'a>(action: &'a HotzoneAction, label: &str) -> Result<&'a str> {
    let Some(value) = action
        .value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        bail!("{label} action requires a non-empty value");
    };
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_commands_are_delegated_once_at_either_permission_level() {
        let (sender, mut receiver) = broadcast::channel(4);
        for elevated in [false, true] {
            dispatch_command("exit 99", &sender, true, elevated).unwrap();
            let event = receiver.try_recv().unwrap();
            assert_eq!(event.kind, "desktop.command");
            assert_eq!(event.data["command"], "exit 99");
            assert!(receiver.try_recv().is_err());
        }
        assert!(dispatch_command("exit 99", &sender, false, true).is_err());
        assert!(receiver.try_recv().is_err());
    }

    #[test]
    fn parameterized_actions_reject_blank_values() {
        let (event_tx, _) = broadcast::channel(4);
        let dispatcher = ActionDispatcher::new(event_tx);

        for kind in [
            ActionKind::Shortcut,
            ActionKind::VolumeAdjust,
            ActionKind::BrightnessAdjust,
            ActionKind::OpenCommand,
            ActionKind::HostAction,
        ] {
            let action = HotzoneAction { kind, value: None };
            assert!(dispatcher
                .dispatch_at_with_modifiers(&action, "test", None, 0)
                .is_err());

            let action = HotzoneAction {
                kind,
                value: Some("   ".to_string()),
            };
            assert!(dispatcher
                .dispatch_at_with_modifiers(&action, "test", None, 0)
                .is_err());
        }
    }

    #[test]
    fn host_action_accepts_legacy_config_and_emits_a_generic_event() {
        let action: HotzoneAction = serde_json::from_value(json!({
            "kind": "utools-redirect",
            "value": "feature-code"
        }))
        .unwrap();
        assert_eq!(action.kind, ActionKind::HostAction);
        assert_eq!(
            serde_json::to_value(action.kind).unwrap(),
            json!("host-action")
        );

        let (event_tx, mut event_rx) = broadcast::channel(4);
        let dispatcher = ActionDispatcher::new(event_tx);
        dispatcher
            .dispatch_at_with_modifiers(&action, "gesture:test", None, 0)
            .unwrap();

        let event = event_rx.try_recv().unwrap();
        assert_eq!(event.kind, "host.action");
        assert_eq!(
            event.data,
            json!({
                "kind": "redirect",
                "value": "feature-code",
                "source": "gesture:test"
            })
        );
    }

    #[test]
    fn none_action_does_not_emit_a_fake_trigger_event() {
        let (event_tx, mut event_rx) = broadcast::channel(4);
        let dispatcher = ActionDispatcher::new(event_tx);

        dispatcher
            .dispatch_at_with_modifiers(&HotzoneAction::default(), "test", None, 0)
            .unwrap();

        assert!(event_rx.try_recv().is_err());
    }

    #[test]
    fn adjustment_delta_scales_smoothly_and_stays_bounded() {
        assert_eq!(scaled_adjustment_delta("0.02", 2.0).unwrap(), 0.04);
        assert_eq!(scaled_adjustment_delta("-0.02", 0.5).unwrap(), -0.01);
        assert_eq!(scaled_adjustment_delta("0.05", 1.0).unwrap(), 0.05);
        assert_eq!(scaled_adjustment_delta("-0.05", 2.0).unwrap(), -0.1);
        assert_eq!(scaled_adjustment_delta("0.02", 100.0).unwrap(), 0.12);
        for value in ["nope", "0", "NaN", "inf"] {
            assert!(scaled_adjustment_delta(value, 1.0).is_err());
        }
    }
}
