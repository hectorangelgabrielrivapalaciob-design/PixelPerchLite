//! Two tabs of things to open: programs (icons only) and web bookmarks.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, Result, w};

use crate::config::data_dir;
use crate::events::{AppEvent, EventSender};
use crate::kept;
use crate::layout::RectF;
use crate::log;
use crate::panels::{Ctx, Panel, PanelId};
use crate::render::image::exe_icon;
use crate::ui::hit::{Action, HitRegion};
use crate::ui::painter::{Align, Painter, TextStyle};
use crate::ui::textbox::TextBox;

const TOP_H: f32 = 30.0;
const GAP: f32 = 8.0;
const ICON_CELL: f32 = 52.0;
const ROW_H: f32 = 34.0;

#[derive(Clone, Debug, PartialEq)]
pub enum LaunchAction {
    Add,
    /// Turns removing on or off: while on, a click removes.
    Removing,
    Item(usize),
}

pub struct LaunchPanel {
    web: bool,
    items: Vec<String>,
    file: Option<PathBuf>,
    icons: HashMap<String, Option<ID2D1Bitmap1>>,
    input: TextBox,
    removing: bool,
    scroll: f32,
}

/// A bookmark as typed, made openable; `None` when it is no web address.
fn web_address(s: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty() || s.contains(char::is_whitespace) {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Some(s.to_string())
    } else if s.contains('.') && !s.contains("://") && !s.contains('\\') {
        Some(format!("https://{s}"))
    } else {
        None
    }
}

fn shown_address(url: &str) -> &str {
    let s = url.split_once("://").map_or(url, |(_, rest)| rest);
    s.strip_prefix("www.").unwrap_or(s).trim_end_matches('/')
}

fn pick_program() -> Result<String> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM)?;
        dialog.SetTitle(w!("Add a program"))?;
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Programs"), pszSpec: w!("*.exe;*.lnk;*.bat;*.cmd") }])?;
        dialog.Show(None)?;
        let p = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        Ok(s)
    }
}

/// Windows' dialog on a thread of its own, so the island goes on.
fn choose(tx: EventSender) {
    static UP: AtomicBool = AtomicBool::new(false);
    if UP.swap(true, Ordering::Relaxed) {
        return;
    }
    let spawned = std::thread::Builder::new().name("choose-program".into()).spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        if let Ok(path) = pick_program() {
            tx.send(AppEvent::Picked(path));
        }
        UP.store(false, Ordering::Relaxed);
    });
    if let Err(e) = spawned {
        UP.store(false, Ordering::Relaxed);
        log::debug(&format!("program dialog thread failed: {e}"));
    }
}

fn open(target: &str) {
    // Many programs look for their files beside themselves.
    let dir = Path::new(target).parent().filter(|d| d.is_absolute()).and_then(Path::to_str).unwrap_or("C:\\");
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(target), None, &HSTRING::from(dir), SW_SHOWNORMAL);
    }
}

impl LaunchPanel {
    pub fn new(web: bool) -> Self {
        Self { web, items: Vec::new(), file: None, icons: HashMap::new(), input: TextBox::default(), removing: false, scroll: 0.0 }
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        if let Err(e) = kept::save(file, &self.items) {
            log::debug(&format!("keeping the shortcuts failed: {e}"));
        }
    }

    fn load_icons(&mut self, ctx: &mut Ctx) {
        if self.web {
            return;
        }
        for path in &self.items {
            if !self.icons.contains_key(path) {
                self.icons.insert(path.clone(), exe_icon(ctx.dev, path).ok());
            }
        }
    }

    fn add(&mut self, item: String) {
        if !item.is_empty() && !self.items.contains(&item) {
            self.items.push(item);
            self.save();
        }
    }

    fn add_typed(&mut self) {
        if let Some(url) = web_address(self.input.text()) {
            self.add(url);
            self.input.set("");
        }
    }
}

fn button(p: &mut Painter, r: RectF, words: &str, on: bool, a: LaunchAction, hits: &mut Vec<HitRegion>) {
    let theme = p.theme.clone();
    let mut back = if on { theme.accent } else { theme.text };
    back.3 = if on { 0x55 } else { 0x1C };
    p.round_rect(r, r.h / 2.0, back);
    p.text(words, r, &TextStyle { size: 12.0, weight: 600, color: theme.text, align: Align::Center, ..TextStyle::default() });
    hits.push(HitRegion { rect: r, action: Action::Launch(a), drag: false });
}

impl Panel for LaunchPanel {
    fn id(&self) -> PanelId {
        if self.web { PanelId::Bookmarks } else { PanelId::Apps }
    }

    fn on_open(&mut self, ctx: &mut Ctx) {
        if self.file.is_none() {
            let file = data_dir().join(if self.web { "bookmarks.json" } else { "shortcuts.json" });
            self.items = kept::load::<Vec<String>>(&file);
            self.file = Some(file);
        }
        self.load_icons(ctx);
    }

    fn on_close(&mut self, _ctx: &mut Ctx) {
        self.input.keys.release();
        self.removing = false;
        self.scroll = 0.0;
    }

    fn draw(&mut self, p: &mut Painter, area: RectF, hits: &mut Vec<HitRegion>) {
        let theme = p.theme.clone();
        let mut faint = theme.text;
        faint.3 = 0x14;
        let remove = RectF { x: area.x + area.w - 76.0, w: 76.0, h: TOP_H, ..area };
        button(p, remove, if self.removing { "Done" } else { "Remove" }, self.removing, LaunchAction::Removing, hits);
        if self.web {
            let field = RectF { w: area.w - 76.0 - 60.0 - 2.0 * GAP, h: TOP_H, ..area };
            p.round_rect(field, 9.0, faint);
            self.input.draw(p, RectF { x: field.x + 10.0, y: field.y + 6.0, w: field.w - 20.0, h: field.h - 8.0 }, "Type or paste a web address", 12.5);
            button(p, RectF { x: field.x + field.w + GAP, w: 60.0, h: TOP_H, ..area }, "Add", false, LaunchAction::Add, hits);
        } else {
            button(p, RectF { w: 130.0, h: TOP_H, ..area }, "+ Add program", false, LaunchAction::Add, hits);
        }

        let list = RectF { y: area.y + TOP_H + GAP, h: area.h - TOP_H - GAP, ..area };
        let (cols, w, h) = if self.web {
            (2, (list.w - GAP) / 2.0, ROW_H)
        } else {
            (((list.w + GAP) / (ICON_CELL + GAP)).floor().max(1.0) as usize, ICON_CELL, ICON_CELL)
        };
        let all = self.items.len().div_ceil(cols) as f32 * (h + GAP) - GAP;
        self.scroll = self.scroll.min(all - list.h).max(0.0);
        p.push_clip(list);
        for (i, item) in self.items.iter().enumerate() {
            let cell = RectF { x: list.x + (i % cols) as f32 * (w + GAP), y: list.y + (i / cols) as f32 * (h + GAP) - self.scroll, w, h };
            let top = cell.y.max(list.y);
            let bottom = (cell.y + cell.h).min(list.y + list.h);
            if bottom <= top {
                continue;
            }
            p.round_rect(cell, 10.0, faint);
            if self.web {
                p.icon('\u{E774}', RectF { x: cell.x + 6.0, w: 22.0, ..cell }, 13.0, theme.accent);
                p.text(shown_address(item), RectF { x: cell.x + 34.0, w: cell.w - 56.0, ..cell }, &TextStyle { size: 12.0, color: theme.text, ..TextStyle::default() });
            } else {
                let icon = RectF { x: cell.x + 10.0, y: cell.y + 10.0, w: 32.0, h: 32.0 };
                match self.icons.get(item).and_then(Option::as_ref) {
                    Some(bmp) => p.image(bmp, icon, 4.0),
                    None => p.icon('\u{ECAA}', icon, 22.0, theme.subtext),
                }
            }
            if self.removing {
                p.icon('\u{E74D}', RectF { x: cell.x + cell.w - 18.0, y: cell.y + 2.0, w: 16.0, h: 16.0 }, 11.0, theme.accent);
            }
            hits.push(HitRegion { rect: RectF { y: top, h: bottom - top, ..cell }, action: Action::Launch(LaunchAction::Item(i)), drag: false });
        }
        p.pop_clip();
    }

    fn on_action(&mut self, a: &Action, ctx: &mut Ctx) -> bool {
        let Action::Launch(a) = a else { return false };
        match *a {
            LaunchAction::Add if self.web => self.add_typed(),
            LaunchAction::Add => choose(ctx.tx.clone()),
            LaunchAction::Removing => self.removing = !self.removing,
            LaunchAction::Item(i) if i >= self.items.len() => {}
            LaunchAction::Item(i) if self.removing => {
                self.items.remove(i);
                self.save();
            }
            LaunchAction::Item(i) => {
                open(&self.items[i]);
                ctx.tx.send(AppEvent::CloseIsland);
            }
        }
        true
    }

    fn on_event(&mut self, e: &AppEvent, ctx: &mut Ctx) -> bool {
        let AppEvent::Picked(path) = e else { return false };
        // Only the programs tab asks for files; it has been open, so it is loaded.
        if self.web || self.file.is_none() {
            return false;
        }
        self.add(path.clone());
        self.load_icons(ctx);
        true
    }

    fn on_char(&mut self, c: char, ctx: &mut Ctx) -> bool {
        if !self.input.keys.active() {
            return false;
        }
        match c {
            '\u{1b}' => self.input.keys.release(),
            '\r' | '\n' => self.add_typed(),
            _ => self.input.on_char(c, ctx.hwnd),
        }
        true
    }

    fn on_key(&mut self, key: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY, _ctx: &mut Ctx) -> bool {
        self.input.keys.active() && self.input.on_key(key)
    }

    fn on_press(&mut self, x: f32, y: f32, ctx: &mut Ctx) -> bool {
        if !self.web || !self.input.press(x, y) {
            return false;
        }
        self.input.keys.focus(ctx.hwnd);
        true
    }

    fn on_press_move(&mut self, x: f32, y: f32) {
        self.input.drag(x, y);
    }

    fn holds_open(&self) -> bool {
        self.input.keys.has_keyboard()
    }

    fn on_wheel(&mut self, delta: i32) -> bool {
        self.scroll -= delta as f32 / 120.0 * ROW_H;
        true
    }
}
