use super::*;
use chrono::Timelike;
use gpui_component::{Icon, IconName as I, input::Input, tooltip::Tooltip};
use vaultnote_core::backup::BackupProtection;

const SIDEBAR: f32 = 211.;
const LIST: f32 = 282.;
const MAX_PAGE: f32 = 794.;
const GUTTER: f32 = 40.;
const BODY_FONT: f32 = 16.;
const LEADING: f32 = 27.;
// The top of night.svg blends into NAV. Keep the library and writing
// surface distinct without introducing a high-contrast gutter.
const NAV: u32 = 0x202337;
const LIBRARY: u32 = 0x1b1d2b;
const PAGE: u32 = 0x262736;
const FIELD: u32 = 0x303142;
const LINE: u32 = 0x414354;
const INK: u32 = 0xf3eee5;
const DIM: u32 = 0xb6b5cb;
const IRIS: u32 = 0xc5b5ff;
const GOLD: u32 = 0xffd38a;
const MINT: u32 = 0x98d9c4;
const CORAL: u32 = 0xffb4a7;
const SELECTED: u32 = 0x413b60;
const OUTLINE: u32 = 0x64627a;
const BOOK: &str = if cfg!(target_os = "macos") {
    "Iowan Old Style"
} else if cfg!(target_os = "windows") {
    "Georgia"
} else {
    "DejaVu Serif"
};

pub(super) fn apply_theme(cx: &mut App) {
    // InputState draws text, cursor and selection using the component theme.
    Theme::change(ThemeMode::Dark, None, cx);
    let theme = Theme::global_mut(cx);
    theme.background = rgb(PAGE).into();
    theme.foreground = rgb(INK).into();
    theme.muted_foreground = rgb(DIM).into();
    theme.caret = rgb(GOLD).into();
    theme.selection = rgba(0x9681e565).into();
    theme.ring = rgb(IRIS).into();
    theme.input = rgb(OUTLINE).into();
    theme.border = rgb(LINE).into();
    theme.popover = rgb(FIELD).into();
}

fn row() -> Div {
    div().flex().items_center()
}
fn stack() -> Div {
    div().flex().flex_col()
}
fn icon(i: I) -> Icon {
    Icon::new(i).size(px(17.))
}
fn hint(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(rgb(DIM))
        .child(text.into())
}
fn display(s: impl Into<SharedString>, size: f32) -> Div {
    div()
        .font_family(BOOK)
        .font_weight(FontWeight::BOLD)
        .text_size(px(size))
        .line_height(px(size * 1.26))
        .child(s.into())
}
fn heading(s: impl Into<SharedString>) -> Div {
    display(s, 27.)
}
fn brand() -> Div {
    row()
        .gap_2()
        .child(img("art/book.svg").size(px(35.)))
        .child(display("VaultNote", 23.).text_color(rgb(0xfff6df)))
}
fn keys(letter: &str) -> String {
    if cfg!(target_os = "macos") {
        format!("⌘{letter}")
    } else {
        format!("Ctrl+{letter}")
    }
}
fn shortcut(key: &str) -> Div {
    div()
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .child(keys(key))
}
fn glyph(cmd: &Cmd, i: I) -> Icon {
    match cmd {
        Cmd::Pin => icon(i).path("art/pin.svg"),
        Cmd::Trash | Cmd::Section("trash") => icon(i).path("art/trash.svg"),
        Cmd::Attach => icon(i).path("art/clip.svg"),
        Cmd::Section("packing") => icon(i).path("art/bag.svg"),
        _ => icon(i),
    }
}
fn plain_button(cmd: Cmd, i: I, label: impl Into<SharedString>, cx: &mut Cx) -> Stateful<Div> {
    let label = label.into();
    row()
        .id(SharedString::from(format!("{cmd:?}")))
        .cursor_pointer()
        .flex_none()
        .h(px(34.))
        .px_2()
        .gap_2()
        .rounded_md()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .child(glyph(&cmd, i))
        .when(!label.is_empty(), |el| el.child(label))
        .on_click(cx.listener(move |v, _, w, cx| v.dispatch(cmd.clone(), w, cx)))
}
fn button(cmd: Cmd, i: I, label: impl Into<SharedString>, cx: &mut Cx) -> Stateful<Div> {
    plain_button(cmd, i, label, cx).hover(|el| el.bg(rgba(0x8881ba23)))
}
fn tool(cmd: Cmd, i: I, label: impl Into<SharedString>, cx: &mut Cx) -> Stateful<Div> {
    let label = label.into();
    button(cmd, i, "", cx)
        .size(px(33.))
        .justify_center()
        .tooltip(move |w, cx| Tooltip::new(label.clone()).build(w, cx))
}
fn primary(cmd: Cmd, i: I, label: &'static str, cx: &mut Cx) -> Stateful<Div> {
    plain_button(cmd, i, label, cx)
        .justify_center()
        .bg(rgb(IRIS))
        .text_color(rgb(NAV))
        .px_4()
        .h(px(40.))
        .rounded_lg()
        .text_size(px(14.))
        .hover(|el| el.bg(rgb(0xd8ceff)))
}
fn day(ms: i64) -> String {
    let Some(t) = chrono::DateTime::from_timestamp_millis(ms) else {
        return String::new();
    };
    let date = t.with_timezone(&chrono::Local);
    let today = chrono::Local::now().date_naive();
    match (today - date.date_naive()).num_days() {
        0 => date.format("%-I:%M %p").to_string(),
        1 => "Yesterday".into(),
        2..=364 => date.format("%b %-d").to_string(),
        _ => date.format("%b %-d, %Y").to_string(),
    }
}
fn preview(item: &VaultItemSummary) -> String {
    let lines = item
        .body_preview
        .lines()
        .map(|s| {
            s.trim()
                .trim_start_matches("[ ]")
                .trim_start_matches("[x]")
                .trim()
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("  ·  ");
    if lines.is_empty() {
        if item.body_preview.starts_with("[ ]") {
            "No items yet".into()
        } else {
            "No text yet".into()
        }
    } else {
        lines
    }
}
fn field_box(f: &Field, index: isize) -> impl IntoElement {
    Input::new(f)
        .mask_toggle()
        .tab_index(index)
        .h(px(43.))
        .px_3()
        .rounded_lg()
        .bg(rgb(FIELD))
}
impl Vault {
    fn welcome(&self, cx: &mut Cx) -> Div {
        let setup = self.auth.setup_required;
        let form = if let Some(op) = &self.operation {
            self.operation_form(op, cx)
        } else if setup && self.setup == Setup::Choose {
            stack().w(px(352.)).gap_3()
                .child(display("Welcome.", 36.))
                .child(hint("Already use VaultNote on Android? Bring your notes and packing lists here over Wi-Fi. Changes will sync both ways.")
                    .text_size(px(15.)).line_height(px(23.)).mb_3())
                .child(primary(Cmd::Setup(Setup::Android), I::Replace, "Sync from Android", cx)
                    .debug_selector(|| "setup-android".into()).h(px(46.)))
                .child(button(Cmd::Setup(Setup::Local), I::Plus, "Create a new vault", cx)
                    .debug_selector(|| "setup-local".into())
                    .justify_center().h(px(44.)).rounded_lg().border_1().border_color(rgb(OUTLINE)))
                .child(button(Cmd::Setup(Setup::Backup), I::FolderOpen, "Import a backup", cx)
                    .debug_selector(|| "setup-import".into()).justify_center().text_color(rgb(IRIS)))
        } else {
            self.password_form(cx)
        };
        row()
            .size_full()
            .bg(rgb(PAGE))
            .child(
                stack()
                    .w(relative(0.45))
                    .h_full()
                    .bg(rgb(NAV))
                    .overflow_hidden()
                    .child(
                        stack()
                            .flex_1()
                            .justify_center()
                            .items_center()
                            .pt_10()
                            .gap_2()
                            .child(img("art/book.svg").size(px(66.)))
                            .child(display("VaultNote", 46.).text_color(rgb(0xfff6df))),
                    )
                    .child(
                        img("art/night.svg")
                            .w_full()
                            .h(relative(0.63))
                            .object_fit(ObjectFit::Fill),
                    ),
            )
            .child(row().flex_1().justify_center().child(form))
    }

    fn operation_form(&self, op: &Operation, cx: &mut Cx) -> Div {
        let busy = self.job.is_some();
        let mut form = stack().w(px(368.)).gap_3();
        let action = match op {
            Operation::Recovery => {
                return form
                    .child(heading("Reopen VaultNote"))
                    .child(hint(
                        "Encryption was interrupted. Quit and reopen the app to finish recovery.",
                    ))
                    .child(primary(Cmd::Quit, I::Close, "Quit VaultNote", cx));
            }
            Operation::Encrypt => {
                form = form.child(display("Encrypt this vault", 32.))
                    .child(hint("Choose a password of at least 12 characters. VaultNote will encrypt your notes and attachments on this computer. Keep the password safe. It can’t be recovered."))
                    .child(hint("Previously exported files and backups stay unchanged."))
                    .when(!busy, |f|f.child(field_box(&self.password,1)).child(field_box(&self.confirm,2)));
                if busy {
                    "Encrypting…"
                } else {
                    "Encrypt vault"
                }
            }
            Operation::Import(path, protection) => {
                form = form.child(display("Import backup",32.))
                    .child(hint(path.file_name().unwrap_or_default().to_string_lossy().into_owned()))
                    .child(hint("Import creates separate copies. If you plan to sync this phone, use Sync from Android instead to avoid duplicates."))
                    .child(hint(if self.auth.encryption_mode == VaultEncryptionMode::Password {
                        "Imported notes and files will be encrypted with your desktop vault password."
                    } else {
                        "This desktop vault is unencrypted. Anyone with access to its files can read the imported notes and attachments."
                    }));
                form = if *protection == BackupProtection::Encrypted {
                    form.child(hint(
                        "Enter the password used when this backup was created.",
                    ))
                    .when(!busy, |f| f.child(field_box(&self.password, 1)))
                } else {
                    form.child(
                        hint("This backup is unencrypted. Only import files you trust.")
                            .text_color(rgb(GOLD)),
                    )
                };
                if busy {
                    "Importing…"
                } else {
                    "Import notes and files"
                }
            }
        };
        form.when_some(self.error.clone(), |f, e| {
            f.child(hint(e).text_color(rgb(CORAL)))
        })
        .child(primary(Cmd::Proceed, I::Check, action, cx).debug_selector(|| "proceed".into()))
        .when(!busy, |f| {
            f.child(button(Cmd::Cancel, I::ArrowLeft, "Cancel", cx).justify_center())
        })
    }

    fn password_form(&self, cx: &mut Cx) -> Div {
        let setup = self.auth.setup_required;
        let plain = setup && self.plaintext;
        let busy = self.job.is_some();
        let title = if setup {
            match self.setup {
                Setup::Android => "Sync from Android",
                Setup::Backup => "Import a backup",
                _ => "Make it yours.",
            }
        } else {
            match chrono::Local::now().hour() {
                5..=11 => "Good morning.",
                12..=17 => "Good afternoon.",
                _ => "Good evening.",
            }
        };
        let mut form = stack().w(px(366.)).gap_3().child(display(title, 34.));
        if setup {
            form = form.child(
                row().gap_1().rounded_lg().p_1().bg(rgb(LIBRARY)).children(
                    [(false, "Encrypted"), (true, "Unencrypted")]
                        .into_iter()
                        .map(|(option, name)| {
                            let selected = option == plain;
                            row()
                                .id(name)
                                .flex_1()
                                .h(px(34.))
                                .justify_center()
                                .rounded_md()
                                .text_size(px(14.))
                                .child(name)
                                .debug_selector(move || name.into())
                                .when(selected, |b| b.bg(rgb(SELECTED)).text_color(rgb(INK)))
                                .when(!selected, |b| {
                                    b.cursor_pointer()
                                        .text_color(rgb(DIM))
                                        .hover(|b| b.bg(rgb(FIELD)))
                                        .on_click(cx.listener(|v, _, w, cx| {
                                            v.dispatch(Cmd::ToggleStorage, w, cx)
                                        }))
                                })
                        }),
                ),
            );
        }
        if plain {
            form=form.child(hint("This vault opens without a password. Anyone with access to its files can read your notes and attachments.").text_color(rgb(GOLD)).text_size(px(15.)).line_height(px(22.)))
                .child(hint(match self.setup {
                    Setup::Android => "Sync is still encrypted. You’ll enter the sync password after each restart. You can encrypt this vault later.",
                    Setup::Backup => "The backup file stays unchanged. You can encrypt your desktop copy later.",
                    _ => "You can add a password later with Encrypt vault in the sidebar.",
                }));
        } else {
            form=form.child(hint(if setup {
                match self.setup {
                    Setup::Android => "Protect the desktop copy with a new password of at least 12 characters. You’ll pair your phone next.",
                    Setup::Backup => "Choose a desktop password of at least 12 characters. You’ll select your VaultNote backup next.",
                    _ => "Pick a password with at least 12 characters. You’ll need it to open your notes, and it can’t be recovered.",
                }
            } else {"Unlock your notes to pick up where you left off."}).text_size(px(15.)).line_height(px(22.)))
                .child(field_box(&self.password,1))
                .when(setup, |f| f.child(field_box(&self.confirm,2)));
        }
        let action = if busy {
            "Opening…"
        } else if !setup {
            "Unlock vault"
        } else {
            match self.setup {
                Setup::Android => "Continue to pairing",
                Setup::Backup => "Choose backup file",
                _ if plain => "Create unencrypted vault",
                _ => "Create encrypted vault",
            }
        };
        form.when_some(self.error.clone(), |f, e| {
            f.child(hint(e).text_color(rgb(CORAL)))
        })
        .when(self.dirty, |f| {
            f.child(hint("An unsaved draft is waiting. Unlock to retry saving."))
        })
        .child(
            primary(Cmd::Unlock, I::ArrowRight, action, cx)
                .debug_selector(|| "continue-setup".into())
                .h(px(44.)),
        )
        .when(setup && !busy, |f| {
            f.child(
                button(Cmd::Setup(Setup::Choose), I::ArrowLeft, "Back", cx)
                    .debug_selector(|| "setup-back".into())
                    .justify_center(),
            )
        })
    }
    fn sidebar(&self, cx: &mut Cx) -> Div {
        let mut side = stack()
            .w(px(SIDEBAR))
            .flex_none()
            .h_full()
            .bg(rgb(NAV))
            .text_color(rgb(0xd8d8e8))
            .child(div().pl_5().pt(px(43.)).pb_5().child(brand()));
        let mut nav = stack().px_3().gap_1().child(
            plain_button(
                Cmd::New,
                I::Plus,
                if self.section == "packing" {
                    "New list"
                } else {
                    "New note"
                },
                cx,
            )
            .debug_selector(|| "sidebar-create".into())
            .px_3()
            .text_size(px(14.))
            .h(px(40.))
            .rounded_lg()
            .bg(rgb(GOLD))
            .text_color(rgb(NAV))
            .hover(|b| b.bg(rgb(0xffdf9f)))
            .child(div().flex_1())
            .child(shortcut("N").text_color(rgb(0x775829)))
            .mb_4(),
        );
        for (key, name, i) in [
            ("active", "Notes", I::BookOpen),
            ("favorites", "Favorites", I::Star),
            ("packing", "Packing lists", I::File),
            ("archived", "Archive", I::Folder),
            ("trash", "Trash", I::Delete),
        ] {
            let active = self.section == key && !self.network_open;
            nav = nav.child(
                plain_button(Cmd::Section(key), i, name, cx)
                    .debug_selector(|| key.to_owned())
                    .px_3()
                    .h(px(37.))
                    .gap_3()
                    .text_size(px(14.))
                    .rounded_lg()
                    .when(active, |b| b.bg(rgb(0x3b3d5e)).text_color(rgb(0xe4deff)))
                    .when(!active, |b| b.hover(|e| e.bg(rgb(0x2d3049)))),
            );
        }
        let connected = self.sync.as_ref().is_some_and(|s| s.unlocked) && !self.paused;
        nav = nav
            .child(div().mx_3().my_2().h(px(1.)).bg(rgb(0x393b51)))
            .child(
                button(
                    Cmd::Network,
                    I::Globe,
                    if self.sync.as_ref().is_some_and(|s| s.requires_password) {
                        "Unlock sync"
                    } else if self.pending.is_empty() {
                        "Device sync"
                    } else {
                        "Pair request"
                    },
                    cx,
                )
                .px_3()
                .gap_3()
                .text_size(px(14.))
                .child(div().flex_1())
                .when(self.network_open, |b| {
                    b.bg(rgb(0x393b56)).text_color(rgb(IRIS))
                })
                .when(connected || self.paused || !self.pending.is_empty(), |b| {
                    b.child(div().size_2().rounded_full().bg(rgb(
                        if self.paused || !self.pending.is_empty() {
                            GOLD
                        } else {
                            MINT
                        },
                    )))
                }),
            );
        if self.auth.encryption_mode == VaultEncryptionMode::Password {
            nav = nav.child(
                button(Cmd::Lock, I::EyeOff, "Lock vault", cx)
                    .px_3()
                    .gap_3()
                    .text_size(px(14.))
                    .child(div().flex_1())
                    .child(shortcut("L").text_color(rgb(0xa5a6c1))),
            );
        }
        if self.auth.encryption_mode == VaultEncryptionMode::Unencrypted {
            nav = nav.child(
                button(Cmd::Encrypt, I::EyeOff, "Encrypt vault", cx)
                    .debug_selector(|| "encrypt-vault".into())
                    .px_3()
                    .text_size(px(14.))
                    .text_color(rgb(GOLD)),
            );
        }
        side = side.child(nav.flex_none()).child(div().flex_1());
        side.child(
            img("art/night.svg")
                .w_full()
                .h(px(203.))
                .min_h_0()
                .object_fit(ObjectFit::Fill),
        )
    }
    fn library(&self, w: &Window, cx: &mut Cx) -> Div {
        let searching = !self.search.read(cx).value().trim().is_empty();
        let name = if searching {
            "Results"
        } else {
            match self.section {
                "favorites" => "Favorites",
                "packing" => "Packing lists",
                "archived" => "Archive",
                "trash" => "Trash",
                _ => "Notes",
            }
        };
        let mut list = stack()
            .id(SharedString::from(format!(
                "list-{}-{}-{searching}",
                self.section, self.offset
            )))
            .overflow_y_scroll()
            .min_h_0()
            .flex_1()
            .px_3()
            .pt_2()
            .pb_4()
            .gap_1();
        let mut title_font = w.text_style().font();
        title_font.weight = FontWeight::SEMIBOLD;
        let mut titles = cx.text_system().line_wrapper(title_font, px(15.));
        let mut snippets = cx
            .text_system()
            .line_wrapper(w.text_style().font(), px(13.));
        let mut last_pin = None;
        for n in &self.items {
            let active = self.editor.as_ref().is_some_and(|e| e.base.id == n.id);
            let id = n.id.clone();
            if !searching && self.section != "trash" && last_pin != Some(n.is_pinned) {
                if n.is_pinned || last_pin.is_some() {
                    list = list.child(
                        row()
                            .px_2()
                            .py_1()
                            .gap_2()
                            .text_color(rgb(DIM))
                            .text_size(px(12.))
                            .when(n.is_pinned, |b| {
                                b.child(glyph(&Cmd::Pin, I::ArrowUp).size(px(13.)))
                            })
                            .child(if n.is_pinned { "Pinned" } else { "Recent" }),
                    );
                }
                last_pin = Some(n.is_pinned);
            }
            let title = row()
                .gap_2()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(
                    div()
                        .truncate()
                        .flex_1()
                        .child(if n.title.trim().is_empty() {
                            "Untitled".to_owned()
                        } else {
                            titles
                                .truncate_line(
                                    n.title.clone().into(),
                                    px(if n.is_favorite { 201. } else { 226. }),
                                    "…",
                                    &mut vec![],
                                )
                                .to_string()
                        }),
                )
                .when(n.is_favorite, |r| {
                    r.child(div().text_color(rgb(GOLD)).child("★"))
                });
            list = list.child(
                stack()
                    .id(SharedString::from(id.clone()))
                    .cursor_pointer()
                    .flex_none()
                    .py_3()
                    .px_3()
                    .rounded_lg()
                    .gap_1()
                    .when(active, |b| b.bg(rgb(SELECTED)).text_color(rgb(0xf4eeff)))
                    .when(!active, |b| b.hover(|s| s.bg(rgb(0x2c2e40))))
                    .child(title)
                    .child(
                        row()
                            .gap_2()
                            .text_size(px(12.))
                            .text_color(rgb(DIM))
                            .child(div().flex_none().child(day(n.updated_at_epoch_millis)))
                            .child(div().w(px(1.)).h(px(12.)).bg(rgb(0x716f83)))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .text_size(px(13.))
                                    .truncate()
                                    .child(snippets.truncate_line(
                                        preview(n).into(),
                                        px(153.),
                                        "…",
                                        &mut vec![],
                                    )),
                            ),
                    )
                    .when(n.sync_status == "CONFLICT", |b| {
                        b.child(hint("Conflict copy").text_color(rgb(CORAL)))
                    })
                    .on_click(
                        cx.listener(move |v, _, w, cx| v.dispatch(Cmd::Open(id.clone()), w, cx)),
                    ),
            );
        }
        if self.items.is_empty() {
            let empty = if searching {
                "No matching notes"
            } else {
                match self.section {
                    "favorites" => "Star a note to find it here.",
                    "packing" => "No packing lists yet",
                    "archived" => "No archived notes",
                    "trash" => "Trash is empty",
                    _ => "No notes yet",
                }
            };
            list = list.child(hint(empty).p_3())
        }
        let mut pane = stack()
            .h_full()
            .w(px(LIST))
            .flex_none()
            .bg(rgb(LIBRARY))
            .border_r_1()
            .border_color(rgb(LINE))
            .child(
                stack()
                    .px_5()
                    .pt(px(38.))
                    .pb_2()
                    .gap_4()
                    .child(heading(name))
                    .child(
                        row()
                            .bg(rgb(PAGE))
                            .rounded_lg()
                            .border_1()
                            .border_color(rgb(LINE))
                            .px_2()
                            .h(px(36.))
                            .gap_1()
                            .text_color(rgb(DIM))
                            .child(icon(I::Search).size(px(15.)))
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&self.search)
                                        .appearance(false)
                                        .px_1()
                                        .cleanable(true),
                                ),
                            )
                            .when(!searching, |el| el.child(shortcut("K"))),
                    ),
            )
            .child(list);
        let limit = vaultnote_core::validation::MAX_RESULTS;
        if self.offset > 0 || self.items.len() == limit {
            pane = pane.child(
                row()
                    .justify_between()
                    .p_2()
                    .when(self.offset > 0, |r| {
                        r.child(button(
                            Cmd::Page(self.offset.saturating_sub(limit)),
                            I::ChevronLeft,
                            "Previous",
                            cx,
                        ))
                    })
                    .when(self.items.len() == limit, |r| {
                        r.child(button(
                            Cmd::Page(self.offset + limit),
                            I::ChevronRight,
                            "Next",
                            cx,
                        ))
                    }),
            );
        }
        pane
    }
    fn content(&self, w: &Window, cx: &mut Cx) -> Div {
        let pane = stack().flex_1().min_w_0().h_full().bg(rgb(PAGE));
        let Some(e) = &self.editor else {
            let packing = self.section == "packing";
            let (title, tip) = if !self.items.is_empty() {
                (
                    "Pick a page",
                    "Choose a note from the list to open it here.",
                )
            } else if !self.search.read(cx).value().trim().is_empty() {
                ("No matches", "Try a shorter search or start a new note.")
            } else {
                match self.section {
                    "packing" => (
                        "Where to next?",
                        "Make a checklist you can use again on your next trip.",
                    ),
                    "favorites" => ("Your favorites", "Star a note or list to keep it close."),
                    "archived" => (
                        "Nothing tucked away",
                        "Archived notes and lists will appear here.",
                    ),
                    "trash" => (
                        "Trash is empty",
                        "You can restore discarded notes and lists here.",
                    ),
                    _ => ("A blank page", "Jot down a thought, a list, or a story."),
                }
            };
            return pane
                .justify_center()
                .items_center()
                .gap_2()
                .pb_10()
                .child(
                    img(if packing {
                        "art/trip.svg"
                    } else {
                        "art/journal.svg"
                    })
                    .w(px(222.))
                    .h(px(144.))
                    .mb_3(),
                )
                .child(display(title, 31.))
                .child(hint(tip).text_size(px(14.)))
                .child(
                    primary(
                        Cmd::New,
                        I::Plus,
                        if packing {
                            "New packing list"
                        } else {
                            "New note"
                        },
                        cx,
                    )
                    .debug_selector(|| "empty-create".into())
                    .mt_4(),
                )
                .when(
                    self.section == "active"
                        && self.items.is_empty()
                        && self.search.read(cx).value().is_empty()
                        && !self.sync.as_ref().is_some_and(|s| s.configured),
                    |el| {
                        el.child(
                            button(Cmd::Network, I::Replace, "Sync from Android", cx)
                                .debug_selector(|| "empty-android".into())
                                .text_color(rgb(IRIS)),
                        )
                        .child(
                            button(Cmd::ImportBackup, I::FolderOpen, "Import a backup", cx)
                                .text_color(rgb(IRIS)),
                        )
                    },
                );
        };
        let n = &e.base;
        let trash = n.deleted_at_epoch_millis.is_some();
        let mut tools = row()
            .flex_none()
            .pt(px(33.))
            .pb_3()
            .px_6()
            .text_color(rgb(DIM))
            .gap_1();
        if trash {
            tools = tools
                .child(button(Cmd::Restore, I::Undo, "Restore", cx))
                .child(div().flex_1());
        } else {
            tools = tools
                .child(
                    tool(
                        Cmd::Favorite,
                        I::Star,
                        if n.is_favorite {
                            "Remove from favorites"
                        } else {
                            "Add to favorites"
                        },
                        cx,
                    )
                    .when(n.is_favorite, |b| b.text_color(rgb(GOLD)).bg(rgb(0x504234))),
                )
                .child(
                    tool(
                        Cmd::Pin,
                        I::ArrowUp,
                        if n.is_pinned { "Unpin" } else { "Pin to top" },
                        cx,
                    )
                    .when(n.is_pinned, |b| b.bg(rgb(SELECTED)).text_color(rgb(IRIS))),
                )
                .child(div().flex_1())
                .child(tool(
                    Cmd::Archive,
                    I::Folder,
                    if n.is_archived {
                        "Unarchive"
                    } else {
                        "Archive"
                    },
                    cx,
                ))
                .child(tool(Cmd::Trash, I::Delete, "Move to trash", cx));
        }
        tools = tools
            .child(div().mx_2().h(px(17.)).w(px(1.)).bg(rgb(LINE)))
            .child(
                tool(
                    Cmd::Focus,
                    if self.focus_mode {
                        I::PanelLeftOpen
                    } else {
                        I::PanelLeftClose
                    },
                    if self.focus_mode {
                        "Show library   Esc".to_owned()
                    } else {
                        format!("Focus mode   {}", keys("."))
                    },
                    cx,
                )
                .debug_selector(|| "focus-mode".into()),
            );
        let mut body = stack()
            .w_full()
            .max_w(px(MAX_PAGE))
            .px(px(GUTTER))
            .pt_2()
            .pb_10()
            .gap_2()
            .flex_none()
            .child(
                Input::new(&e.title)
                    .appearance(false)
                    .disabled(e.readonly)
                    .font_family(BOOK)
                    .text_size(px(33.))
                    .font_weight(FontWeight::BOLD)
                    .h(px(55.))
                    .line_height(px(43.))
                    .px_0(),
            )
            .child(
                row()
                    .gap_2()
                    .text_color(rgb(DIM))
                    .text_size(px(13.))
                    .child(icon(I::Calendar).size(px(14.)))
                    .child(format!("Edited {}", day(n.updated_at_epoch_millis)))
                    .when(e.readonly, |r| r.child("·  Read only"))
                    .child(div().flex_1())
                    .when(e.packing && !e.readonly, |r| {
                        r.child(button(Cmd::Reset, I::Undo, "Reset checks", cx))
                    }),
            )
            .child(div().my_3().h(px(1.)).bg(rgb(LINE)));
        for date in &n.dated_entries {
            body = body.child(
                row()
                    .gap_2()
                    .text_color(rgb(IRIS))
                    .child(icon(I::Calendar))
                    .child(format!(
                        "{}   ·   {}",
                        day(date.occurrence_at_epoch_millis),
                        date.label
                    )),
            );
        }
        if e.packing {
            let count = e.rows.iter().filter(|r| r.block.checked).count();
            let total = e.rows.len();
            let complete = total > 0 && count == total;
            body = body.child(
                stack()
                    .gap_2()
                    .mb_3()
                    .child(
                        row()
                            .justify_between()
                            .child(hint(if complete {
                                "All packed!".to_owned()
                            } else {
                                format!("{count} of {total} packed")
                            }))
                            .child(hint(format!("{}%", 100 * count / total.max(1)))),
                    )
                    .child(
                        div().rounded_full().h(px(6.)).bg(rgb(LINE)).child(
                            div()
                                .rounded_full()
                                .h_full()
                                .w(relative(count as f32 / total.max(1) as f32))
                                .bg(rgb(if complete { MINT } else { IRIS })),
                        ),
                    ),
            );
        }
        // GPUI measures auto-growing inputs after layout. Reserve the wrapped
        // height on the first frame as well, before the first keyboard event.
        let panels = if self.focus_mode { 0. } else { SIDEBAR + LIST };
        let width = (w.viewport_size().width - px(panels)).min(px(MAX_PAGE)) - px(2. * GUTTER);
        let mut wrapper = cx
            .text_system()
            .line_wrapper(w.text_style().font(), px(BODY_FONT));
        let mut words = 0;
        for (index, r) in e.rows.iter().enumerate() {
            let value = r.input.read(cx).value();
            if !e.packing {
                words += value.split_whitespace().count();
            }
            let mut field = Input::new(&r.input);
            if r.block.block_type == "PARAGRAPH" {
                let mut lines = 0;
                let available = (width - px(if r.block.read_only { 64. } else { 0. })).max(px(30.));
                for part in value.split('\n') {
                    lines += 1 + wrapper
                        .wrap_line(&[LineFragment::text(part)], available)
                        .take(28)
                        .count();
                    if lines >= 28 {
                        break;
                    }
                }
                field = field.min_h(px(LEADING * lines.min(28) as f32 + 16.));
            }
            let read = e.readonly || r.block.read_only;
            let mut line = row().items_start().flex_none().w_full();
            if r.block.block_type == "CHECKLIST_ITEM" {
                let check = row()
                    .justify_center()
                    .size(px(19.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(if r.block.checked { IRIS } else { 0x9694ae }))
                    .when(r.block.checked, |b| {
                        b.bg(rgb(IRIS))
                            .child(icon(I::Check).size(px(15.)).text_color(rgb(NAV)))
                    });
                line =
                    line.child(
                        row()
                            .h(px(34.))
                            .w(px(32.))
                            .child(check)
                            .id(("checkbox", index))
                            .when(!read, |b| {
                                b.cursor_pointer().on_click(cx.listener(move |v, _, w, cx| {
                                    v.dispatch(Cmd::Check(index), w, cx)
                                }))
                            }),
                    );
            }
            line = line.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .debug_selector(|| format!("body-{index}"))
                    .child(
                        field
                            .disabled(read)
                            .appearance(false)
                            .px_0()
                            .text_size(px(BODY_FONT))
                            .line_height(px(LEADING))
                            .when(r.block.checked, |el| el.opacity(0.69)),
                    ),
            );
            if r.block.read_only {
                line = line.child(hint("Protected").mt_2())
            } else if !read && r.block.block_type == "CHECKLIST_ITEM" {
                line = line.child(
                    tool(Cmd::Remove(index), I::Close, "Remove item", cx).text_color(rgb(0xaaa7bb)),
                )
            }
            body = body.child(line);
        }
        if !e.readonly {
            body = body.child(
                row()
                    .gap_2()
                    .mt_2()
                    .text_color(rgb(IRIS))
                    .child(button(
                        Cmd::Add(true),
                        I::Plus,
                        if e.packing {
                            "Add item"
                        } else {
                            "Checklist item"
                        },
                        cx,
                    ))
                    .when(
                        !e.packing
                            && e.rows.last().is_some_and(|r| {
                                r.block.block_type != "PARAGRAPH" || r.block.read_only
                            }),
                        |r| r.child(button(Cmd::Add(false), I::Plus, "Text", cx)),
                    ),
            );
        }
        if !e.files.is_empty() {
            body = body.child(self.attachments(&e.files, cx));
        }
        let mut footer = row()
            .border_t_1()
            .border_color(rgb(LINE))
            .h(px(50.))
            .px_5()
            .flex_none()
            .gap_2()
            .text_color(rgb(DIM));
        if !trash {
            footer = footer.child(button(Cmd::Attach, I::Plus, "Attach file", cx))
        }
        if !e.packing && self.notice.is_empty() {
            footer = footer.child(div().flex_1()).child(hint(if words == 1 {
                "1 word".to_owned()
            } else {
                format!("{words} words")
            }))
        } else {
            footer = footer
                .child(div().flex_1().min_w_0())
                .child(hint(self.notice.clone()).truncate());
        }
        footer = footer.child(
            button(
                Cmd::Save,
                if self.dirty { I::ArrowDown } else { I::Check },
                if self.dirty { "Save now" } else { "Saved" },
                cx,
            )
            .text_color(rgb(if self.dirty { IRIS } else { MINT })),
        );
        pane.child(tools)
            .child(
                stack()
                    .id(SharedString::from(format!("editor-{}", n.id)))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .items_center()
                    .child(body),
            )
            .child(footer)
    }
    fn attachments(&self, files: &[VaultAttachment], cx: &mut Cx) -> Div {
        let mut tiles = row().w_full().gap_3().flex_wrap();
        for (index, file) in files.iter().enumerate() {
            let id = file.id.clone();
            let name = file.display_name.clone();
            let pdf = file.mime_type == "application/pdf";
            let previewable = preview::supported(file);
            let thumb = self.gallery.thumbs.get(&id);
            let mut tile = row()
                .w_full()
                .h(px(100.))
                .overflow_hidden()
                .justify_center()
                .id(SharedString::from(format!("attachment-{id}")))
                .debug_selector(|| format!("attachment-{index}"))
                .bg(rgb(LIBRARY))
                .text_color(rgb(DIM))
                .tooltip(move |w, cx| Tooltip::new(name.clone()).build(w, cx));
            if previewable {
                tile = tile.cursor_pointer().hover(|el| el.opacity(0.82)).on_click(
                    cx.listener(move |v, _, w, cx| v.dispatch(Cmd::Preview(id.clone()), w, cx)),
                );
            }
            tile = match thumb {
                Some(Some(image)) => {
                    tile.child(img(image.clone()).size_full().object_fit(if pdf {
                        ObjectFit::Contain
                    } else {
                        ObjectFit::Cover
                    }))
                }
                None if previewable => tile.child(hint("Loading…")),
                _ => tile
                    .child(icon(I::File).size(px(28.)))
                    .when(pdf, |r| r.child(hint("PDF"))),
            };
            tiles = tiles.child(
                stack()
                    .w(px(134.))
                    .flex_none()
                    .rounded_lg()
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(LINE))
                    .bg(rgb(FIELD))
                    .child(tile)
                    .child(
                        row()
                            .pl_2()
                            .gap_1()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.))
                                    .child(file.display_name.clone()),
                            )
                            .child(
                                tool(
                                    Cmd::Export(file.id.clone()),
                                    I::ArrowDown,
                                    "Save a copy",
                                    cx,
                                )
                                .text_color(rgb(IRIS)),
                            ),
                    ),
            );
        }
        stack()
            .w_full()
            .mt_4()
            .gap_2()
            .child(hint(format!("Attachments  ·  {}", files.len())))
            .child(tiles)
    }

    fn preview_pane(&self, viewer: &preview::Viewer, w: &Window, cx: &mut Cx) -> Div {
        use preview::Viewer;
        let header = row()
            .w_full()
            .h(px(Viewer::HEADER))
            .flex_none()
            .pl(px(92.))
            .pr_5()
            .gap_3()
            .child(
                button(Cmd::ClosePreview, I::ArrowLeft, "Back", cx)
                    .debug_selector(|| "preview-back".into()),
            )
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .child(viewer.file.display_name.clone()),
            )
            .when(viewer.file.mime_type == "application/pdf", |r| {
                r.child(hint("Page 1"))
            })
            .child(
                button(
                    Cmd::Export(viewer.file.id.clone()),
                    I::ArrowDown,
                    "Save a copy",
                    cx,
                )
                .text_color(rgb(IRIS)),
            );
        let mut stage = row()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .justify_center()
            .bg(rgb(0x12131d))
            .id("preview-stage");
        let viewport = Viewer::viewport(w);
        if let Some(image) = &viewer.image {
            let bounds = viewer.geometry(viewport);
            let anchor = move |position: Point<Pixels>| {
                position
                    - point(
                        viewport.width / 2.,
                        viewport.height / 2. + px(Viewer::HEADER),
                    )
            };
            stage = stage
                .child(
                    img(image.clone())
                        .absolute()
                        .left(bounds.origin.x)
                        .top(bounds.origin.y)
                        .w(bounds.size.width)
                        .h(bounds.size.height)
                        .object_fit(ObjectFit::Contain),
                )
                .cursor(if viewer.drag.is_some() {
                    CursorStyle::ClosedHand
                } else if viewer.zoom > 1. {
                    CursorStyle::OpenHand
                } else {
                    CursorStyle::PointingHand
                })
                .on_scroll_wheel(cx.listener(move |v, e: &ScrollWheelEvent, _, cx| {
                    if let Some(viewer) = &mut v.gallery.viewer {
                        let dy = f32::from(e.delta.pixel_delta(px(32.)).y);
                        viewer.adjust(
                            viewport,
                            (dy * 0.004).exp().clamp(0.5, 2.),
                            anchor(e.position),
                        );
                        cx.notify();
                        cx.stop_propagation();
                    }
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |v, e: &MouseDownEvent, _, cx| {
                        if let Some(viewer) = &mut v.gallery.viewer {
                            if e.click_count == 2 {
                                viewer.adjust(
                                    viewport,
                                    if viewer.zoom > 1. { 0. } else { 2.5 },
                                    anchor(e.position),
                                );
                            }
                            viewer.drag = Some(e.position);
                            cx.notify();
                        }
                    }),
                )
                .on_mouse_move(cx.listener(move |v, e: &MouseMoveEvent, _, cx| {
                    if let Some(viewer) = &mut v.gallery.viewer
                        && let Some(last) = viewer.drag
                    {
                        if e.dragging() {
                            viewer.offset += e.position - last;
                            viewer.clamp(viewport);
                            viewer.drag = Some(e.position);
                        } else {
                            viewer.drag = None;
                        }
                        cx.notify();
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|v, _, _, cx| {
                        if let Some(viewer) = &mut v.gallery.viewer {
                            viewer.drag = None;
                            cx.notify();
                        }
                    }),
                )
                .on_mouse_up_out(
                    MouseButton::Left,
                    cx.listener(|v, _, _, cx| {
                        if let Some(viewer) = &mut v.gallery.viewer {
                            viewer.drag = None;
                            cx.notify();
                        }
                    }),
                );
        } else {
            stage = stage.child(hint(if viewer.loading {
                "Loading preview…"
            } else {
                "Preview unavailable. Save a copy to open in another app."
            }));
        }
        let footer = row()
            .justify_center()
            .gap_3()
            .h(px(Viewer::FOOTER))
            .flex_none()
            .when(viewer.image.is_some(), |r| {
                r.child(tool(Cmd::Zoom(-1), I::Minus, "Zoom out", cx))
                    .child(
                        hint(format!("{:.0}%", viewer.zoom * 100.))
                            .w(px(46.))
                            .text_center(),
                    )
                    .child(
                        tool(Cmd::Zoom(1), I::Plus, "Zoom in", cx)
                            .debug_selector(|| "zoom-in".into()),
                    )
                    .child(button(Cmd::Zoom(0), I::Maximize, "Fit", cx))
                    .child(hint("Scroll to zoom  ·  Drag to pan  ·  Esc to close"))
            });
        stack().size_full().child(header).child(stage).child(footer)
    }
    fn devices(&self, cx: &mut Cx) -> Div {
        let sync = self.sync.as_ref();
        let active = sync.is_some_and(|s| s.unlocked);
        let android = self.setup == Setup::Android;
        let ready = android && self.editor.is_some();
        let mut panel = stack().max_w(px(620.)).w_full().gap_4().flex_none().child(
            row()
                .justify_between()
                .child(heading(if android {
                    "Sync from Android"
                } else {
                    "Device sync"
                }))
                .child(if ready {
                    primary(Cmd::Network, I::BookOpen, "Open vault", cx)
                        .debug_selector(|| "open-synced".into())
                } else {
                    button(
                        Cmd::Network,
                        I::ArrowLeft,
                        if android {
                            "Finish later"
                        } else {
                            "Back to notes"
                        },
                        cx,
                    )
                }),
        );
        for p in &self.pending {
            panel = panel.child(
                stack()
                    .flex_none()
                    .p_4()
                    .border_1()
                    .border_color(rgb(LINE))
                    .rounded_lg()
                    .gap_2()
                    .child(p.device_name.clone())
                    .child(heading(p.verification_code.clone()).text_color(rgb(GOLD)))
                    .child(hint(
                        "Only approve if you started pairing and all six digits match your phone.",
                    ))
                    .child(
                        row()
                            .gap_3()
                            .child(primary(
                                Cmd::Approve(p.request_id.clone()),
                                I::Check,
                                "Codes match · Approve",
                                cx,
                            ))
                            .child(button(
                                Cmd::Reject(p.request_id.clone()),
                                I::Close,
                                "Decline",
                                cx,
                            )),
                    ),
            );
        }
        if ready {
            panel = panel.child(hint("Your first items are here. You can open your vault while the rest sync in the background.").text_color(rgb(MINT)));
        } else if active && self.host.is_some() && self.pending.is_empty() {
            panel = if self.phone_approved {
                panel.child(heading("Waiting for changes…")).child(hint(
                    "On Android, tap Sync now in Sync status. Keep both devices on the same Wi-Fi.",
                ))
            } else {
                panel.child(stack().gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("On your Android phone"))
                    .child("1. Connect to the same Wi-Fi and open VaultNote.")
                    .child("2. Go to Settings → Sync status → Find VaultNote Desktop.")
                    .child("3. Compare the six digits, approve here, then tap Sync now on Android."))
            };
        }
        if self.paused {
            panel = panel.child(primary(Cmd::Host, I::Globe, "Resume hosting", cx));
        } else if sync.is_some_and(|s| s.requires_password) {
            panel = panel
                .child(hint(
                    "Enter your sync password to resume encrypted sync with your phone.",
                ))
                .child(field_box(&self.password, 1))
                .child(primary(Cmd::UnlockSync, I::Check, "Unlock sync", cx));
        } else if !sync.is_some_and(|s| s.configured) {
            let recovery = self.job.is_none() && self.runtime.embedded_relay().is_enabled();
            let help = if recovery {
                "Setup was interrupted. Enter your existing sync password. Replacing the pairing token will require any connected phones to pair again."
            } else {
                "Choose a separate sync password of at least 8 characters for recovery and manual pairing. Keep it safe. Nearby pairing uses a six-digit code."
            };
            let action = if self.job.is_some() {
                primary(Cmd::Host, I::Loader, "Starting sync…", cx)
            } else if recovery {
                primary(
                    Cmd::RecoverHost,
                    I::Globe,
                    "Replace pairing token and retry",
                    cx,
                )
            } else {
                primary(Cmd::Host, I::Globe, "Enable LAN sync", cx)
            };
            panel = panel.child(
                stack()
                    .p_5()
                    .rounded_lg()
                    .bg(rgb(FIELD))
                    .gap_3()
                    .child(heading(if android { "Pair your phone" } else { "Sync with Android" }))
                    .child("Use the same trusted Wi-Fi on both devices. Enabling sync lets Android find this computer and sync changes both ways.")
                    .child(hint(help))
                    .child(field_box(&self.password, 1))
                    .child(field_box(&self.confirm, 2))
                    .child(action.debug_selector(|| "enable-host".into())),
            );
        } else if active {
            let s = sync.unwrap();
            let addr = self
                .host
                .as_ref()
                .and_then(|h| h.lan_address.clone())
                .or_else(|| s.host_address.clone())
                .unwrap_or_default();
            let mut tools = row()
                .gap_2()
                .child(primary(Cmd::Sync, I::Replace, "Sync now", cx));
            if self.host.is_some() {
                tools = tools.child(button(Cmd::Pause, I::Minus, "Pause hosting", cx))
            }
            panel = panel.child(
                stack()
                    .p_5()
                    .gap_3()
                    .bg(rgb(FIELD))
                    .rounded_lg()
                    .child(
                        row()
                            .gap_2()
                            .text_color(rgb(IRIS))
                            .child(icon(I::Globe))
                            .child(format!(
                                "{}   ·   {}:{}",
                                if self.host.is_some() {
                                    "Hosting"
                                } else {
                                    "Relay"
                                },
                                addr,
                                self.host
                                    .as_ref()
                                    .and_then(|h| h.port)
                                    .or(s.port)
                                    .unwrap_or_default()
                            )),
                    )
                    .child(hint(format!(
                        "{} queued    ·    {} retrying    ·    {} failed",
                        s.pending_count, s.retry_count, s.failed_count
                    )))
                    .child(tools),
            );
            if self.host.is_some() {
                panel = panel.child(hint("Keep VaultNote open and unlocked to sync. Hosting stays on while locked. Pause hosting to stop it for this session."));
            }
        }
        panel = panel.child(hint(if self.job.is_some() {
            "Working…".into()
        } else {
            self.sync_message.clone()
        }));
        if active && let Some(host) = &self.host {
            panel = panel.child(
                button(
                    Cmd::Manual,
                    I::EyeOff,
                    if self.manual.is_some() {
                        "Hide pairing details"
                    } else {
                        "Reveal manual pairing details"
                    },
                    cx,
                )
                .text_color(rgb(IRIS)),
            );
            if let Some((_, token)) = &self.manual {
                let fp = host.certificate_sha256.as_deref().unwrap_or_default();
                panel=panel.child(stack().flex_none().gap_2().p_4().rounded_lg().bg(rgb(FIELD))
                    .child("Manual pairing and recovery")
                    .child(hint("Enter the host and port above on Android. Compare the fingerprint, then enter the token and your sync password. Keep this token private. This panel hides after 90 seconds."))
                    .child(hint("Vault ID")).child(host.vault_id.clone().unwrap_or_default())
                    .child(hint("TLS certificate SHA-256")).child(div().font_family("monospace").text_sm().child(fp.to_owned()))
                    .child(hint("Phone pairing token")).child(div().font_family("monospace").text_sm().child(token.to_string())));
            }
        }
        stack().flex_1().h_full().child(
            stack()
                .id("pair")
                .overflow_y_scroll()
                .size_full()
                .items_center()
                .p_10()
                .child(panel),
        )
    }
}
impl Render for Vault {
    fn render(&mut self, w: &mut Window, cx: &mut Cx) -> impl IntoElement {
        self.sync_gallery(w, cx);
        let mut root = stack()
            .size_full()
            .bg(rgb(PAGE))
            .text_color(rgb(INK))
            .text_size(px(15.));
        if !self.auth.unlocked || self.operation.is_some() {
            return root.child(self.welcome(cx));
        }
        if let Some(err) = &self.error {
            root = root.child(
                row()
                    .pl(px(94.))
                    .pr_5()
                    .py_2()
                    .bg(rgb(0x492f37))
                    .text_color(rgb(CORAL))
                    .child(div().flex_1().child(err.clone()))
                    .when(self.conflict, |r| {
                        r.child(button(Cmd::KeepCopy, I::Copy, "Keep text copy", cx))
                    }),
            );
        }
        if let Some(viewer) = &self.gallery.viewer {
            return root.child(self.preview_pane(viewer, w, cx));
        }
        // Buttons use their command as a local ID. Scope the sidebar so its copy
        // of New or Network cannot consume a click intended for another pane.
        if self.focus_mode && self.editor.is_some() {
            return root.child(self.content(w, cx));
        }
        let mut space = row()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(self.sidebar(cx).id("sidebar"));
        if self.network_open {
            space = space.child(self.devices(cx))
        } else {
            space = space.child(self.library(w, cx)).child(self.content(w, cx))
        }
        root.child(space)
    }
}
