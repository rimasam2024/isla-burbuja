//! Notificaciones de Windows recibidas mediante UserNotificationListener.
use crate::ingest;
use isla_core::IslandEvent;
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    thread,
};
use tauri::AppHandle;
use windows::{
    Foundation::TypedEventHandler,
    UI::Notifications::{
        Management::{UserNotificationListener, UserNotificationListenerAccessStatus},
        NotificationKinds, UserNotification, UserNotificationChangedEventArgs,
        UserNotificationChangedKind,
    },
    Win32::{
        Foundation::ERROR_INSUFFICIENT_BUFFER,
        Storage::Packaging::Appx::GetCurrentPackageFamilyName,
        System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize},
    },
};

fn notification_event(id: u32, app: String, title: String, body: String) -> IslandEvent {
    IslandEvent::Notification {
        id: id.to_string(),
        app,
        title,
        body,
        can_reply: false,
    }
}

fn notification_parts(notification: &UserNotification) -> Option<(u32, String, String, String)> {
    let id = notification.Id().ok()?;
    let app = notification
        .AppInfo()
        .ok()?
        .DisplayInfo()
        .ok()?
        .DisplayName()
        .ok()?
        .to_string_lossy();
    let binding = notification
        .Notification()
        .ok()?
        .Visual()
        .ok()?
        .GetBinding(&windows::core::HSTRING::from("ToastGeneric"))
        .ok()?;
    let mut values = Vec::new();
    if let Ok(texts) = binding.GetTextElements() {
        for index in 0..texts.Size().ok()? {
            if let Ok(element) = texts.GetAt(index)
                && let Ok(value) = element.Text()
            {
                values.push(value.to_string_lossy());
            }
        }
    }
    let title = values.first().cloned().unwrap_or_default();
    let body = values
        .iter()
        .skip(1)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    Some((id, app, title, body))
}

fn emit_notification(app: &AppHandle, notification: &UserNotification) -> Option<String> {
    let (id, name, title, body) = notification_parts(notification)?;
    let key = id.to_string();
    ingest(app, notification_event(id, name, title, body));
    Some(key)
}

pub fn start(app: AppHandle) {
    thread::spawn(move || {
        let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        let mut package_family_name_length = 0;
        if unsafe { GetCurrentPackageFamilyName(&mut package_family_name_length, None) }
            != ERROR_INSUFFICIENT_BUFFER
        {
            return;
        }
        let Ok(listener) = UserNotificationListener::Current() else {
            return;
        };
        let Ok(access) = listener
            .RequestAccessAsync()
            .and_then(|operation| operation.join())
        else {
            return;
        };
        if access != UserNotificationListenerAccessStatus::Allowed {
            return;
        }

        let active = Arc::new(Mutex::new(HashSet::<String>::new()));
        if let Ok(operation) = listener.GetNotificationsAsync(NotificationKinds::Toast)
            && let Ok(notifications) = operation.join()
        {
            for notification in notifications {
                if let Some(id) = emit_notification(&app, &notification)
                    && let Ok(mut active) = active.lock()
                {
                    active.insert(id);
                }
            }
        }

        let callback_listener = listener.clone();
        let callback_app = app.clone();
        let callback_active = Arc::clone(&active);
        let handler =
            TypedEventHandler::<UserNotificationListener, UserNotificationChangedEventArgs>::new(
                move |_, args| {
                    let Ok(args) = args.ok() else {
                        return Ok(());
                    };
                    let Ok(id) = args.UserNotificationId() else {
                        return Ok(());
                    };
                    let key = id.to_string();
                    match args.ChangeKind() {
                        Ok(UserNotificationChangedKind::Removed) => {
                            if let Ok(mut active) = callback_active.lock()
                                && active.remove(&key)
                            {
                                ingest(&callback_app, IslandEvent::Dismiss { id: key });
                            }
                        }
                        Ok(UserNotificationChangedKind::Added) => {
                            if let Ok(operation) =
                                callback_listener.GetNotificationsAsync(NotificationKinds::Toast)
                                && let Ok(notifications) = operation.join()
                            {
                                for notification in notifications {
                                    if notification.Id().ok() == Some(id) {
                                        if let Some(key) =
                                            emit_notification(&callback_app, &notification)
                                            && let Ok(mut active) = callback_active.lock()
                                        {
                                            active.insert(key);
                                        }
                                        break;
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                    Ok(())
                },
            );
        if listener.NotificationChanged(&handler).is_ok() {
            loop {
                thread::park();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convierte_datos_en_evento_de_notificacion() {
        assert_eq!(
            notification_event(42, "Correo".into(), "Hola".into(), "Mensaje".into()),
            IslandEvent::Notification {
                id: "42".into(),
                app: "Correo".into(),
                title: "Hola".into(),
                body: "Mensaje".into(),
                can_reply: false,
            }
        );
    }
}
