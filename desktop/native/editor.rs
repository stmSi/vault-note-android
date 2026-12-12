use super::*;
use uuid::Uuid;

pub struct Row {
    pub input: Field,
    pub block: NoteBlock,
    continuation_ids: Vec<String>,
}
pub struct Editor {
    pub base: VaultNote,
    pub title: Field,
    pub rows: Vec<Row>,
    pub files: Vec<VaultAttachment>,
    pub packing: bool,
    pub readonly: bool,
}
fn block(check: bool) -> NoteBlock {
    NoteBlock {
        id: Uuid::new_v4().to_string(),
        block_type: if check { "CHECKLIST_ITEM" } else { "PARAGRAPH" }.into(),
        text: String::new(),
        checked: false,
        read_only: false,
    }
}
fn watch(f: &Field, cx: &mut Cx) {
    cx.subscribe(f, |v, _, evt: &InputEvent, cx| {
        if matches!(evt, InputEvent::Change) && v.auth.unlocked {
            v.changed(cx)
        }
    })
    .detach();
}
fn row(b: NoteBlock, w: &mut Window, cx: &mut Cx) -> Row {
    let check = b.block_type == "CHECKLIST_ITEM";
    let input = cx.new(|cx| {
        let f = InputState::new(w, cx);
        if check {
            f.placeholder("List item").default_value(b.text.clone())
        } else {
            // Populate after enabling auto-grow. default_value alone leaves the
            // row count at one until the first edit or window resize.
            let mut f = f.placeholder("Start writing…").auto_grow(1, 28);
            if !b.text.is_empty() {
                f.set_value(b.text.clone(), w, cx);
            }
            f
        }
    });
    watch(&input, cx);
    if check {
        cx.subscribe_in(&input, w, |v, _, evt, w, cx| {
            if matches!(evt, InputEvent::PressEnter { .. }) {
                v.dispatch(Cmd::Add(true), w, cx)
            }
        })
        .detach()
    }
    Row {
        block: b,
        input,
        continuation_ids: vec![],
    }
}
impl Editor {
    pub fn snapshot(&mut self, cx: &App) -> (String, NoteBodyDocument) {
        let mut blocks = vec![];
        for r in &mut self.rows {
            let mut b = r.block.clone();
            let value = r.input.read(cx).value();
            if b.read_only || b.block_type == "CHECKLIST_ITEM" || !value.contains('\n') {
                b.text = value.to_string();
                blocks.push(b);
            } else {
                // Android uses each paragraph ID as the anchor for its line controls.
                for (i, line) in value.split('\n').enumerate() {
                    let mut next = b.clone();
                    if i > 0 {
                        if r.continuation_ids.len() < i {
                            r.continuation_ids.push(Uuid::new_v4().to_string());
                        }
                        next.id.clone_from(&r.continuation_ids[i - 1]);
                    }
                    next.text = line.to_owned();
                    blocks.push(next);
                }
            }
        }
        let version = if self.packing {
            3
        } else if blocks.iter().any(|b| b.read_only) {
            2
        } else {
            1
        };
        (
            self.title.read(cx).value().to_string(),
            NoteBodyDocument {
                version,
                blocks,
                read_only: false,
                packing_list: self.packing,
            },
        )
    }
}
impl Vault {
    pub fn changed(&mut self, cx: &mut Cx) {
        self.dirty = true;
        self.save_due = Some(Instant::now() + Duration::from_millis(350));
        self.notice.clear();
        cx.notify();
    }
    pub fn flush(&mut self, cx: &mut Cx) -> Result<()> {
        self.save_due = None;
        if !self.dirty {
            return Ok(());
        }
        let editor = self.editor.as_mut().ok_or(AppError::InvalidState)?;
        let (title, doc) = editor.snapshot(cx);
        editor.base = self
            .runtime
            .with_services(|s| s.vault.save_draft(&editor.base, &title, &doc))?;
        self.dirty = false;
        self.conflict = false;
        self.error = None;
        self.refresh(cx)
    }
    pub fn show(&mut self, id: String, w: &mut Window, cx: &mut Cx) -> Result<()> {
        let note = self.runtime.with_services(|s| s.vault.get_note(&id))?;
        self.install(note, w, cx)
    }
    pub fn install(&mut self, note: VaultNote, w: &mut Window, cx: &mut Cx) -> Result<()> {
        let title = field(&note.title, "Untitled", false, w, cx);
        watch(&title, cx);
        cx.subscribe_in(&title, w, |v, _, evt, w, cx| {
            if matches!(evt, InputEvent::PressEnter { .. })
                && let Some(editor) = &v.editor
                && let Some(first) = editor.rows.iter().find(|r| !r.block.read_only)
            {
                focus(&first.input, w, cx);
            }
        })
        .detach();
        let files = self
            .runtime
            .with_services(|s| s.attachments.list(&note.id))?;
        let doc = note.body_document.as_ref();
        let packing = doc.is_some_and(|d| d.packing_list);
        let readonly = note.deleted_at_epoch_millis.is_some() || doc.is_some_and(|d| d.read_only);
        self.notice.clear();
        let mut rows = vec![];
        let mut blocks = doc.map(|d| d.blocks.clone()).unwrap_or_default();
        if blocks.is_empty() {
            let mut b = block(packing);
            b.text = note.body.clone();
            blocks.push(b)
        }
        // One native multiline field supports selection across ordinary paragraphs.
        let mut merged: Vec<(NoteBlock, Vec<String>)> = vec![];
        for b in blocks {
            if !b.read_only
                && b.block_type == "PARAGRAPH"
                && let Some((last, ids)) = merged.last_mut()
                && !last.read_only
                && last.block_type == "PARAGRAPH"
            {
                last.text.push('\n');
                last.text.push_str(&b.text);
                ids.push(b.id);
            } else {
                merged.push((b, vec![]))
            }
        }
        for (b, ids) in merged {
            let mut r = row(b, w, cx);
            r.continuation_ids = ids;
            rows.push(r)
        }
        self.editor = Some(Editor {
            base: note,
            title,
            rows,
            files,
            packing,
            readonly,
        });
        self.conflict = false;
        self.dirty = false;
        self.save_due = None;
        Ok(())
    }
    pub fn edit(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Cx) -> Result<()> {
        let Some(editor) = self.editor.as_mut() else {
            return Ok(());
        };
        let n = editor.base.clone();
        match cmd {
            Cmd::KeepCopy => {
                let (title, mut doc) = editor.snapshot(cx);
                // The original on the other device keeps its protections and files.
                for b in &mut doc.blocks {
                    b.id = Uuid::new_v4().to_string();
                    b.read_only = false;
                }
                let copy = self.runtime.with_services(|s| {
                    let fresh = if doc.packing_list {
                        s.vault.create_packing_list()?
                    } else {
                        s.vault.create_note()?
                    };
                    s.vault.save_draft(&fresh, &title, &doc)
                })?;
                self.install(copy, w, cx)?;
                self.notice = "Saved a separate text copy".into();
                return self.refresh(cx);
            }
            Cmd::Add(check) if !editor.readonly => {
                let r = row(block(check || editor.packing), w, cx);
                focus(&r.input, w, cx);
                editor.rows.push(r);
                self.changed(cx);
                return Ok(());
            }
            Cmd::Remove(i) | Cmd::Check(i) if !editor.readonly => {
                if !editor.rows.get(i).is_some_and(|r| !r.block.read_only) {
                    return Ok(());
                }
                if matches!(cmd, Cmd::Check(_)) {
                    let b = &mut editor.rows[i].block;
                    b.checked = !b.checked;
                } else {
                    editor.rows.remove(i);
                    if editor.rows.is_empty() {
                        editor.rows.push(row(block(editor.packing), w, cx));
                    }
                }
                self.changed(cx);
                return Ok(());
            }
            Cmd::Reset if !editor.readonly => {
                for r in &mut editor.rows {
                    if !r.block.read_only {
                        r.block.checked = false
                    }
                }
                self.changed(cx);
                return Ok(());
            }
            _ => {}
        }
        self.flush(cx)?;
        let id = &n.id;
        match cmd {
            Cmd::Attach if n.deleted_at_epoch_millis.is_none() => {
                if let Some(file) = rfd::FileDialog::new().pick_file() {
                    self.runtime
                        .with_services(|s| s.attachments.import_from(id, &file))?;
                    self.show(id.clone(), w, cx)?;
                }
            }
            Cmd::Export(file) => {
                let name = self
                    .runtime
                    .with_services(|s| s.attachments.export_filename(&file))?;
                if let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file() {
                    self.runtime
                        .with_services(|s| s.attachments.export_to(&file, &path))?;
                    self.notice = "File exported".into();
                }
            }
            Cmd::Pin | Cmd::Favorite | Cmd::Archive | Cmd::Restore | Cmd::Trash => {
                let note = self.runtime.with_services(|s| match cmd {
                    Cmd::Pin => s.vault.set_pinned(id, !n.is_pinned),
                    Cmd::Favorite => s.vault.set_favorite(id, !n.is_favorite),
                    Cmd::Archive => s.vault.set_archived(id, !n.is_archived),
                    Cmd::Restore => s.vault.restore(id),
                    _ => s.vault.move_to_trash(id),
                })?;
                if matches!(cmd, Cmd::Pin | Cmd::Favorite) {
                    self.install(note, w, cx)?
                } else {
                    self.focus_mode = false;
                    self.editor = None
                }
            }
            _ => {}
        }
        self.refresh(cx)
    }
}
