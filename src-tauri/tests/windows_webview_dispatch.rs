#![cfg(target_os = "windows")]

use std::{sync::mpsc, thread, time::Duration};

use tauri::{test, RunEvent, WebviewUrl, WebviewWindowBuilder};

#[test]
fn windows_webview_processes_repeated_updates_from_background_workers() {
    let profile =
        std::env::temp_dir().join(format!("opentypeless-dispatch-{}", uuid::Uuid::new_v4()));
    let app = tauri::Builder::default()
        .any_thread()
        .build(test::mock_context(test::noop_assets()))
        .expect("create a native Windows event loop without application plugins");
    let window = WebviewWindowBuilder::new(
        &app,
        "dispatch-test",
        WebviewUrl::External("about:blank".parse().expect("parse about:blank")),
    )
    .visible(false)
    .data_directory(profile.clone())
    .build()
    .expect("create an isolated WebView2 window");
    let (report_tx, report_rx) = mpsc::channel();
    let mut worker_input = Some((window, report_tx));

    let exit_code = app.run_return(move |app, event| {
        if let RunEvent::Ready = event {
            let Some((window, report_tx)) = worker_input.take() else {
                return;
            };
            let app = app.clone();
            let ui_thread = thread::current().id();
            thread::spawn(move || {
                let result = (1..=20).try_for_each(|round| {
                    let handle = window.clone();
                    let (ack_tx, ack_rx) = mpsc::channel();
                    handle
                        .clone()
                        .run_on_main_thread(move || {
                            let result = handle
                                .set_title(&format!("update {round}"))
                                .and_then(|()| handle.title())
                                .map(|title| (title, thread::current().id()));
                            ack_tx.send(result).expect("return native window state");
                        })
                        .map_err(|err| err.to_string())?;
                    let (title, dispatched_on) = ack_rx
                        .recv_timeout(Duration::from_secs(10))
                        .map_err(|err| err.to_string())?
                        .map_err(|err| err.to_string())?;
                    if title != format!("update {round}") || dispatched_on != ui_thread {
                        return Err(format!("incorrect dispatch for update {round}: {title}"));
                    }
                    Ok(())
                });
                report_tx.send(result).expect("return dispatch result");
                app.exit(0);
            });
        }
    });

    if let Err(err) = std::fs::remove_dir_all(&profile) {
        eprintln!("Could not remove temporary WebView2 profile {profile:?}: {err}");
    }
    assert_eq!(exit_code, 0);
    assert_eq!(
        report_rx.try_recv().expect("receive the dispatch result"),
        Ok(())
    );
}
