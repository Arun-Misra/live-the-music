use std::{
    collections::HashMap,
    io,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use wasapi::{DeviceEnumerator, DeviceEventCallbacks, initialize_mta};

use crate::diagnostics::emit_event;

const EVENT_POLL_INTERVAL: Duration = Duration::from_millis(250);

static ENDPOINT_STATES: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

fn endpoint_states() -> &'static Mutex<HashMap<String, String>> {
    ENDPOINT_STATES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn remember_state(id: &str, state: &str) {
    if let Ok(mut states) = endpoint_states().lock() {
        states.insert(id.to_string(), state.to_string());
    }
}

fn forget_state(id: &str) {
    if let Ok(mut states) = endpoint_states().lock() {
        states.remove(id);
    }
}

pub(crate) fn unavailable_state(endpoint_id: &str) -> Option<String> {
    let states = endpoint_states().lock().ok()?;
    let state = states.get(endpoint_id)?;
    if state == "Active" || state == "Added" {
        None
    } else {
        Some(state.clone())
    }
}

#[derive(Debug)]
enum DeviceChangeEvent {
    Added(String),
    Removed(String),
    StateChanged {
        id: String,
        state: String,
    },
    DefaultChanged {
        direction: String,
        role: String,
        id: Option<String>,
    },
}

impl DeviceChangeEvent {
    fn report(self) {
        match self {
            Self::Added(id) => {
                forget_state(&id);
                emit_event(
                    "audio_endpoint_added",
                    &[
                        ("endpoint_id", id),
                        ("recovery_policy", "new sessions may select this endpoint; active sessions are not rebound".to_string()),
                    ],
                );
            }
            Self::Removed(id) => {
                remember_state(&id, "Removed");
                emit_event(
                    "audio_endpoint_removed",
                    &[
                        ("endpoint_id", id),
                        (
                            "recovery_policy",
                            "stop the invalid session and explicitly restart on an active endpoint"
                                .to_string(),
                        ),
                        ("automatic_rebind", "false".to_string()),
                    ],
                );
            }
            Self::StateChanged { id, state } => {
                remember_state(&id, &state);
                let unavailable = state != "Active";
                emit_event(
                    "audio_endpoint_state_changed",
                    &[
                        ("endpoint_id", id),
                        ("state", state),
                        ("endpoint_available", (!unavailable).to_string()),
                        (
                            "recovery_policy",
                            if unavailable {
                                "stop the invalid session and explicitly restart on an active endpoint".to_string()
                            } else {
                                "endpoint is active; no session change requested".to_string()
                            },
                        ),
                        ("automatic_rebind", "false".to_string()),
                    ],
                );
            }
            Self::DefaultChanged {
                direction,
                role,
                id,
            } => {
                emit_event(
                    "default_audio_endpoint_changed",
                    &[
                        ("direction", direction),
                        ("role", role),
                        (
                            "new_default_endpoint_id",
                            id.unwrap_or_else(|| "none".to_string()),
                        ),
                        (
                            "active_session_policy",
                            "keep the existing endpoint pinned; do not silently switch output"
                                .to_string(),
                        ),
                        ("automatic_rebind", "false".to_string()),
                    ],
                );
            }
        }
    }
}

pub(crate) struct DeviceNotificationMonitor {
    stop: std::sync::Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl DeviceNotificationMonitor {
    pub(crate) fn start() -> io::Result<Self> {
        let (event_tx, event_rx) = mpsc::channel::<DeviceChangeEvent>();
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(), String>>(1);
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();

        let worker = thread::Builder::new()
            .name("audio-device-notifications".to_string())
            .spawn(move || {
                if let Err(error) = initialize_mta().ok() {
                    let _ = ready_tx.send(Err(format!("COM MTA initialization failed: {error:?}")));
                    return;
                }
                let enumerator = match DeviceEnumerator::new() {
                    Ok(enumerator) => enumerator,
                    Err(error) => {
                        let _ = ready_tx.send(Err(format!(
                            "could not create device enumerator: {error:?}"
                        )));
                        return;
                    }
                };

                let mut callbacks = DeviceEventCallbacks::new();
                let added_tx = event_tx.clone();
                callbacks.set_device_added_callback(move |id| {
                    let _ = added_tx.send(DeviceChangeEvent::Added(id));
                });
                let removed_tx = event_tx.clone();
                callbacks.set_device_removed_callback(move |id| {
                    remember_state(&id, "Removed");
                    let _ = removed_tx.send(DeviceChangeEvent::Removed(id));
                });
                let state_tx = event_tx.clone();
                callbacks.set_device_state_callback(move |id, state| {
                    let state = format!("{state:?}");
                    remember_state(&id, &state);
                    let _ = state_tx.send(DeviceChangeEvent::StateChanged { id, state });
                });
                let default_tx = event_tx.clone();
                callbacks.set_default_device_callback(move |direction, role, id| {
                    let _ = default_tx.send(DeviceChangeEvent::DefaultChanged {
                        direction: format!("{direction:?}"),
                        role: format!("{role:?}"),
                        id,
                    });
                });

                let registration = match enumerator.register_notification_callback(callbacks) {
                    Ok(registration) => registration,
                    Err(error) => {
                        let _ = ready_tx.send(Err(format!(
                            "could not register endpoint notifications: {error:?}"
                        )));
                        return;
                    }
                };
                let _ = ready_tx.send(Ok(()));

                while !worker_stop.load(Ordering::Acquire) {
                    match event_rx.recv_timeout(EVENT_POLL_INTERVAL) {
                        Ok(event) => event.report(),
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }

                drop(registration);
            })
            .map_err(|error| {
                io::Error::other(format!(
                    "could not start device notification worker: {error}"
                ))
            })?;

        match ready_rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(())) => {
                emit_event(
                    "audio_device_notifications_started",
                    &[(
                        "source",
                        "WASAPI IMMNotificationClient via wasapi 0.26.0".to_string(),
                    )],
                );
                Ok(Self {
                    stop,
                    worker: Some(worker),
                })
            }
            Ok(Err(error)) => {
                stop.store(true, Ordering::Release);
                let _ = worker.join();
                Err(io::Error::other(error))
            }
            Err(_) => {
                stop.store(true, Ordering::Release);
                let _ = worker.join();
                Err(io::Error::other(
                    "timed out while registering WASAPI endpoint notifications",
                ))
            }
        }
    }
}

impl Drop for DeviceNotificationMonitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        emit_event("audio_device_notifications_stopped", &[]);
    }
}

#[cfg(test)]
mod tests {
    use super::{forget_state, remember_state, unavailable_state};

    #[test]
    fn endpoint_state_tracker_only_flags_known_unavailable_states() {
        let id = "test-endpoint-state-tracker";
        forget_state(id);
        assert_eq!(unavailable_state(id), None);

        remember_state(id, "Active");
        assert_eq!(unavailable_state(id), None);

        remember_state(id, "Added");
        assert_eq!(unavailable_state(id), None);

        remember_state(id, "Unplugged");
        assert_eq!(unavailable_state(id).as_deref(), Some("Unplugged"));

        remember_state(id, "Disabled");
        assert_eq!(unavailable_state(id).as_deref(), Some("Disabled"));
        forget_state(id);
    }
}
