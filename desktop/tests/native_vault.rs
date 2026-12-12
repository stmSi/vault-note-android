use vaultnote_core::{
    error::AppError,
    models::{NoteBlock, NoteBodyDocument},
    runtime::RuntimeState,
    services::VaultService,
};

fn with_vault(test: impl FnOnce(&VaultService)) {
    let root = tempfile::tempdir().unwrap();
    let runtime = RuntimeState::new(root.path().join("vaultnote.db")).unwrap();
    runtime.initialize_unencrypted().unwrap();
    runtime
        .with_services(|services| {
            test(&services.vault);
            Ok(())
        })
        .unwrap();
}

fn paragraph(text: &str) -> NoteBodyDocument {
    NoteBodyDocument {
        version: 1,
        blocks: vec![NoteBlock {
            id: uuid::Uuid::new_v4().to_string(),
            block_type: "PARAGRAPH".into(),
            text: text.into(),
            checked: false,
            read_only: false,
        }],
        read_only: false,
        packing_list: false,
    }
}

#[test]
fn autosave_keeps_metadata_and_rejects_stale_content_and_remote_deletion() {
    with_vault(|v| {
        let base = v.create_note().unwrap();
        v.set_pinned(&base.id, true).unwrap();
        let saved = v.save_draft(&base, "Shared", &paragraph("draft")).unwrap();
        assert!(saved.is_pinned);
        let remote = v.save_draft(&saved, "Shared", &paragraph("phone")).unwrap();
        assert!(matches!(
            v.save_draft(&saved, "Shared", &paragraph("new draft")),
            Err(AppError::SyncChangedLocally)
        ));
        assert_eq!(v.get_note(&saved.id).unwrap().body, "phone");
        v.move_to_trash(&saved.id).unwrap();
        assert!(matches!(
            v.save_draft(&remote, "Shared", &paragraph("oops")),
            Err(AppError::SyncChangedLocally)
        ));
    });
}

#[test]
fn protected_blocks_cannot_be_introduced_by_autosave() {
    with_vault(|v| {
        let base = v.create_note().unwrap();
        let mut doc = paragraph("immutable");
        doc.version = 2;
        doc.blocks[0].read_only = true;
        assert!(v.save_draft(&base, "", &doc).is_err());
        assert!(v.get_note(&base.id).unwrap().body.is_empty());
    });
}

#[test]
fn paging_and_search_keep_order_and_scope() {
    with_vault(|v| {
        for title in ["Coffee", "Calendar", "Travel"] {
            let note = v.create_note().unwrap();
            v.save_note(&note.id, title, "weekly plans").unwrap();
        }
        v.create_packing_list().unwrap();
        for query in ["", "week"] {
            let full = v.page("active", query, 0).unwrap();
            let next = v.page("active", query, 2).unwrap();
            assert_eq!(full.len(), 3);
            assert_eq!(next.len(), 1);
            assert_eq!(next[0].id, full[2].id);
        }
        assert_eq!(v.page("packing", "", 0).unwrap().len(), 1);
        assert_eq!(v.page("active", "cal", 0).unwrap().len(), 1);
    });
}

#[test]
fn favorites_include_starred_packing_lists_and_skip_archived_or_trashed_notes() {
    with_vault(|vault| {
        let note = vault.create_note().unwrap();
        let list = vault.create_packing_list().unwrap();
        vault.set_favorite(&note.id, true).unwrap();
        vault.set_favorite(&list.id, true).unwrap();
        assert_eq!(vault.page("favorites", "", 0).unwrap().len(), 2);
        vault.set_archived(&note.id, true).unwrap();
        assert_eq!(vault.page("favorites", "", 0).unwrap()[0].id, list.id);
        vault.move_to_trash(&list.id).unwrap();
        assert!(vault.page("favorites", "", 0).unwrap().is_empty());
    })
}
