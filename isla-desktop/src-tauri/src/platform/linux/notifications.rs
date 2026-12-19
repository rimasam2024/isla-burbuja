//! Notificaciones de otras aplicaciones: la conexión se convierte en monitor del bus de sesión y
//! solo recibe las llamadas `Notify` de `org.freedesktop.Notifications`.
//!
//! Limitaciones: el monitor depende de la política del bus (algunos entornos lo restringen) y
//! no ve las respuestas, así que no conoce el id del servidor ni cuándo se cierra cada una.
use futures_util::StreamExt;
use isla_core::IslandEvent;
use std::collections::HashMap;
use tauri::AppHandle;
use zbus::{
    Connection, MatchRule, MessageStream, OwnedVariant, fdo::MonitoringProxy, message::Type,
};

pub(super) async fn run(app: &AppHandle) {
    if let Err(error) = watch(app).await {
        eprintln!("Notificaciones (monitor de D-Bus) no disponibles: {error}");
    }
}

async fn watch(app: &AppHandle) -> zbus::Result<()> {
    let connection = Connection::session().await?;
    let rule = MatchRule::builder()
        .msg_type(Type::MethodCall)
        .interface("org.freedesktop.Notifications")
        .member("Notify")
        .path("/org/freedesktop/Notifications")
        .build()?;
    MonitoringProxy::new(&connection)
        .await?
        .become_monitor(&[rule], 0)
        .await?;
    let mut messages = MessageStream::from(&connection);
    while let Some(message) = messages.next().await {
        let Ok(message) = message else { continue };
        if message.header().message_type() != Type::MethodCall {
            continue;
        }
        let Ok((app_name, replaces_id, _icon, summary, body, _actions, _hints, _timeout)) =
            message.body().deserialize::<(
                String,
                u32,
                String,
                String,
                String,
                Vec<String>,
                HashMap<String, OwnedVariant>,
                i32,
            )>()
        else {
            continue;
        };
        // Con `replaces_id` la tarjeta sustituye a la anterior; si no, el id sale del número de
        // serie del mensaje (único en esa conexión de origen y suficiente para no repetirse).
        let id = if replaces_id > 0 {
            format!("dbus-{replaces_id}")
        } else {
            format!("dbus-{}", message.primary_header().serial_num())
        };
        let title = plain(&summary);
        let body = plain(&body);
        if title.is_empty() && body.is_empty() {
            continue;
        }
        crate::ingest(
            app,
            IslandEvent::Notification {
                id,
                app: app_name,
                title,
                body,
                can_reply: false,
            },
        );
    }
    Ok(())
}

/// El cuerpo puede llevar el marcado básico de la especificación (`<b>`, `<i>`, `<a>`...):
/// se quitan las etiquetas y se deshacen las entidades más comunes.
fn plain(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut in_tag = false;
    for character in text.chars() {
        match character {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => output.push(character),
            _ => {}
        }
    }
    output
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn quita_etiquetas_y_decodifica_entidades() {
        assert_eq!(plain("<b>Hola</b> &amp; adiós"), "Hola & adiós");
        assert_eq!(plain("  texto <a href=\"x\">enlace</a> "), "texto enlace");
        assert_eq!(plain("a &lt;b&gt;"), "a <b>");
    }
}
