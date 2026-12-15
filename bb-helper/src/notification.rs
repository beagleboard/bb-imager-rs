//! Desktop notifications: the XDG portal on Linux, then notify-rust (feature `notify-rust`).

use std::io;

/// Show a desktop notification titled `app_name`.
///
/// On Linux the XDG notification portal is tried first. With the `notify-rust` feature,
/// notify-rust is the fallback. Errors only if every backend fails.
pub async fn show_notification(app_id: &str, app_name: &str, body: &str) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    if xdg_portal(app_id, app_name, body).await.is_ok() {
        return Ok(());
    }

    #[cfg(feature = "notify-rust")]
    {
        #[cfg(target_os = "macos")]
        {
            // mac_notification_sys takes the app from a global; notify-rust has no option for it.
            // Errors only if already set or the bundle is unknown; the notification still shows.
            static SET_APPLICATION: std::sync::Once = std::sync::Once::new();
            SET_APPLICATION.call_once(|| {
                let _ = notify_rust::set_application(app_id);
            });
        }

        let app_name = app_name.to_owned();
        let body = body.to_owned();
        if tokio::task::spawn_blocking(move || {
            notify_rust::Notification::new()
                .appname(&app_name)
                .body(&body)
                .finalize()
                .show()
        })
        .await
        .unwrap()
        .is_ok()
        {
            return Ok(());
        }
    }

    // Which args the backends use depends on the target and features; none may be left.
    let _ = (app_id, app_name, body);
    Err(io::Error::other("Failed to send notification"))
}

#[cfg(target_os = "linux")]
async fn xdg_portal(app_id: &str, app_name: &str, body: &str) -> ashpd::Result<()> {
    let proxy = ashpd::desktop::notification::NotificationProxy::new().await?;
    proxy
        .add_notification(
            app_id,
            ashpd::desktop::notification::Notification::new(app_name).body(body),
        )
        .await
}
