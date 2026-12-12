use super::{Arc, Root, RuntimeState, Vault};
use gpui::{AppContext, Modifiers, TestAppContext, VisualTestContext};

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("missing {selector}"));
    cx.simulate_click(bounds.center(), Modifiers::default());
}

#[gpui::test]
fn create_from_empty_pane_and_sidebar(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let rt = Arc::new(RuntimeState::new(dir.path().join("vaultnote.db")).unwrap());
    let auth = rt.initialize_unencrypted().unwrap();
    let pool = tokio::runtime::Runtime::new().unwrap();
    cx.update(gpui_component::init);
    cx.update(super::view::apply_theme);
    let mut view = None;
    let (_root, cx) = cx.add_window_view(|w, cx| {
        let vault = cx.new(|cx| Vault::new(rt.clone(), pool.handle().clone(), auth, w, cx));
        view = Some(vault.clone());
        Root::new(vault, w, cx)
    });
    let view = view.unwrap();
    click(cx, "empty-android");
    assert!(cx.debug_bounds("enable-host").is_some());
    cx.simulate_keystrokes("escape");
    for section in ["active", "packing"] {
        click(cx, section);
        for (index, selector) in ["empty-create", "sidebar-create"].into_iter().enumerate() {
            click(cx, selector);
            let title = if index == 0 { "one" } else { "two" };
            cx.simulate_keystrokes(if index == 0 { "o n e" } else { "t w o" });
            cx.simulate_keystrokes("cmd-s");
            cx.update(|_, cx| {
                let vault = view.read(cx);
                assert_eq!(vault.items.len(), index + 1, "{section} / {selector}");
                let editor = vault.editor.as_ref().unwrap();
                assert_eq!(editor.packing, section == "packing");
                assert_eq!(editor.base.title, title);
                assert!(vault.items.iter().any(|item| item.id == editor.base.id));
            });
        }
    }
}

#[gpui::test]
fn reopen_multiline_note_and_toggle_focus(cx: &mut TestAppContext) {
    check_note_layout(cx, "A first thought\nA second line\n\nOne more paragraph");
}

#[gpui::test]
fn reopen_wrapped_paragraph(cx: &mut TestAppContext) {
    check_note_layout(cx, &"A paragraph with a lot of words to wrap. ".repeat(20));
}

fn check_note_layout(cx: &mut TestAppContext, text: &str) {
    use gpui::{VisualContext, px, size};
    let dir = tempfile::tempdir().unwrap();
    let rt = Arc::new(RuntimeState::new(dir.path().join("vaultnote.db")).unwrap());
    let auth = rt.initialize_unencrypted().unwrap();

    let original = rt
        .with_services(|s| {
            let new = s.vault.create_note()?;
            s.vault.save_note(&new.id, "Journal", text)
        })
        .unwrap();
    let pool = tokio::runtime::Runtime::new().unwrap();
    cx.update(gpui_component::init);
    cx.update(super::view::apply_theme);
    let mut view = None;
    let (_root, cx) = cx.add_window_view(|w, cx| {
        let vault = cx.new(|cx| Vault::new(rt.clone(), pool.handle().clone(), auth, w, cx));
        view = Some(vault.clone());
        Root::new(vault, w, cx)
    });
    let view = view.unwrap();
    let check_body = |cx: &mut VisualTestContext| {
        let bounds = cx.debug_bounds("body-0").unwrap();
        assert!(
            bounds.size.height >= px(100.),
            "four lines require a taller field than {bounds:?}"
        );
        cx.update(|_, cx| {
            let v = view.read(cx);
            assert!(!v.dirty);
            assert_eq!(
                v.editor.as_ref().unwrap().base.local_revision,
                original.local_revision
            );
        });
    };
    check_body(cx);
    cx.simulate_window_resize(cx.window_handle(), size(px(940.), px(570.)));
    cx.run_until_parked();
    click(cx, "active");
    check_body(cx);
    click(cx, "focus-mode");
    assert!(cx.update(|_, cx| view.read(cx).focus_mode));
    cx.simulate_keystrokes("escape");
    assert!(!cx.update(|_, cx| view.read(cx).focus_mode));
    check_body(cx);
}

#[gpui::test]
fn first_run_android_setup_waits_for_real_items(cx: &mut TestAppContext) {
    use super::{Setup, network::Completed};
    use vaultnote_core::sync_engine::SyncRunReport;

    let dir = tempfile::tempdir().unwrap();
    let rt = Arc::new(RuntimeState::new(dir.path().join("vaultnote.db")).unwrap());
    let auth = rt.status().unwrap();
    let pool = tokio::runtime::Runtime::new().unwrap();
    cx.update(gpui_component::init);
    cx.update(super::view::apply_theme);
    let mut view = None;
    let (_root, cx) = cx.add_window_view(|w, cx| {
        let vault = cx.new(|cx| Vault::new(rt.clone(), pool.handle().clone(), auth, w, cx));
        view = Some(vault.clone());
        Root::new(vault, w, cx)
    });
    let view = view.unwrap();
    click(cx, "setup-local");
    cx.simulate_keystrokes("a b c");
    click(cx, "setup-back");
    click(cx, "setup-android");
    cx.update(|_, cx| {
        let v = view.read(cx);
        assert_eq!(v.setup, Setup::Android);
        assert!(v.password.read(cx).value().is_empty());
    });
    cx.simulate_keystrokes("escape");
    assert!(rt.status().unwrap().setup_required);
    click(cx, "setup-android");
    cx.simulate_keystrokes("a b c d e f g h i j k l tab");
    cx.update(|_, cx| assert!(view.read(cx).confirm.read(cx).value().is_empty()));
    cx.simulate_keystrokes("a b c d e f g h i j k l enter");
    wait_for_job(cx, &view);
    cx.update(|_, cx| {
        let v = view.read(cx);
        assert!(v.auth.unlocked && v.network_open, "{:?}", v.error);
        assert!(v.password.read(cx).value().is_empty());
        assert!(v.confirm.read(cx).value().is_empty());
        assert!(v.items.is_empty() && v.editor.is_none());
        assert!(!rt.embedded_relay().is_enabled());
    });
    assert!(cx.debug_bounds("enable-host").is_some());
    let complete = |cx: &mut VisualTestContext, count| {
        cx.update(|w, cx| {
            view.update(cx, |v, cx| {
                v.completed(
                    Completed::Synced(SyncRunReport {
                        pulled_changes: count,
                        ..Default::default()
                    }),
                    w,
                    cx,
                )
                .unwrap();
                cx.notify();
            })
        });
        cx.run_until_parked();
    };
    complete(cx, 0);
    assert!(cx.debug_bounds("open-synced").is_none());
    let list = rt.with_services(|s| s.vault.create_packing_list()).unwrap();
    complete(cx, 1);
    complete(cx, 0);
    click(cx, "open-synced");
    cx.update(|_, cx| {
        let v = view.read(cx);
        assert!(!v.network_open);
        assert_eq!(v.section, "packing");
        assert_eq!(v.editor.as_ref().unwrap().base.id, list.id);
    });
}

fn wait_for_job(cx: &mut VisualTestContext, view: &gpui::Entity<Vault>) {
    let start = std::time::Instant::now();
    while cx.update(|_, cx| view.read(cx).job.is_some()) {
        assert!(start.elapsed().as_secs() < 20);
        std::thread::sleep(std::time::Duration::from_millis(10));
        cx.run_until_parked();
    }
    cx.run_until_parked();
}

#[gpui::test]
fn plain_setup_import_then_encrypt(cx: &mut TestAppContext) {
    use super::{Operation, VaultEncryptionMode};
    use vaultnote_core::backup::BackupProtection;
    let source_dir = tempfile::tempdir().unwrap();
    let source = RuntimeState::new(source_dir.path().join("vaultnote.db")).unwrap();
    source.initialize_unencrypted().unwrap();
    let file = source_dir.path().join("test.vnb");
    source
        .with_services(|s| {
            let item = s.vault.create_note()?;
            s.vault.save_note(&item.id, "Journal", "Train ride")?;
            s.backup.export_plaintext_to(2000, file.clone())
        })
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let rt = Arc::new(RuntimeState::new(dir.path().join("vaultnote.db")).unwrap());
    let auth = rt.status().unwrap();
    let pool = tokio::runtime::Runtime::new().unwrap();
    cx.update(gpui_component::init);
    cx.update(super::view::apply_theme);
    let mut view = None;
    let (_root, cx) = cx.add_window_view(|w, cx| {
        let vault = cx.new(|cx| Vault::new(rt.clone(), pool.handle().clone(), auth, w, cx));
        view = Some(vault.clone());
        Root::new(vault, w, cx)
    });
    let view = view.unwrap();
    for id in ["setup-import", "setup-local"] {
        click(cx, id);
        click(cx, "Unencrypted");
        assert!(cx.update(|_, cx| view.read(cx).plaintext));
        click(cx, "setup-back");
        assert!(!cx.update(|_, cx| view.read(cx).plaintext));
    }
    click(cx, "setup-android");
    click(cx, "Unencrypted");
    click(cx, "continue-setup");
    wait_for_job(cx, &view);
    cx.update(|_, cx| {
        let v = view.read(cx);
        assert_eq!(v.auth.encryption_mode, VaultEncryptionMode::Unencrypted);
        assert!(v.network_open);
    });
    cx.simulate_keystrokes("escape");
    // Supply the file the OS picker would return.
    cx.update(|_, cx| {
        view.update(cx, |v, cx| {
            v.operation = Some(Operation::Import(file, BackupProtection::Plaintext));
            cx.notify();
        })
    });
    cx.run_until_parked();
    click(cx, "proceed");
    wait_for_job(cx, &view);
    assert_eq!(cx.update(|_, cx| view.read(cx).items.len()), 1);
    click(cx, "encrypt-vault");
    cx.simulate_keystrokes("a b c d e f g h i j k l enter a b c d e f g h i j k l enter");
    wait_for_job(cx, &view);
    cx.update(|_, cx| {
        let v = view.read(cx);
        assert_eq!(
            v.auth.encryption_mode,
            VaultEncryptionMode::Password,
            "{:?}",
            v.error
        );
        assert_eq!(v.items[0].title, "Journal");
    });
    cx.simulate_keystrokes("cmd-l");
    assert!(!rt.status().unwrap().unlocked);
    assert!(!rt.status().unwrap().setup_required);
    cx.simulate_keystrokes("a b c d e f g h i j k l enter");
    wait_for_job(cx, &view);
    assert!(rt.status().unwrap().unlocked);
    assert_eq!(
        cx.update(|_, cx| view.read(cx).items[0].title.clone()),
        "Journal"
    );
}
