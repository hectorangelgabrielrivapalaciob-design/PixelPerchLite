//! Program shortcuts panel: add, launch, and remove shortcuts to local programs.

use std::path::PathBuf;
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::config::Rgba;
use crate::i18n::tr;
use crate::layout::RectF;
use crate::panels::{Ctx, Panel, PanelId};
use crate::ui::hit::{Action, HitRegion};
use crate::ui::painter::{Align, Painter, TextStyle};

const HEADER_H: f32 = 34.0;
const CARD_H: f32 = 44.0;
const CARD_GAP: f32 = 8.0;
const CARD_R: f32 = 10.0;

const GLYPH_ADD: char = '\u{E710}';
const GLYPH_APP: char = '\u{E737}';
const GLYPH_DELETE: char = '\u{E74D}';

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShortcutAction {
    Add,
    Launch(usize),
    Delete(usize),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShortcutItem {
    pub name: String,
    pub path: String,
}

pub struct ShortcutsPanel {
    items: Vec<ShortcutItem>,
    scroll: f32,
}

impl ShortcutsPanel {
    pub fn new() -> Self {
        let items = load_shortcuts();
        Self { items, scroll: 0.0 }
    }

    fn save(&self) {
        let path = store_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.items) {
            let _ = std::fs::write(path, json);
        }
    }
}

fn store_path() -> PathBuf {
    crate::config::data_dir().join("shortcuts.json")
}

fn load_shortcuts() -> Vec<ShortcutItem> {
    let path = store_path();
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn pick_program() -> Option<ShortcutItem> {
    let script = "Add-Type -AssemblyName System.Windows.Forms; \
                  $f = New-Object System.Windows.Forms.OpenFileDialog; \
                  $f.Filter = 'Programs (*.exe;*.lnk;*.bat;*.cmd)|*.exe;*.lnk;*.bat;*.cmd|All files (*.*)|*.*'; \
                  if ($f.ShowDialog() -eq 'OK') { $f.FileName }";
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() {
        return None;
    }
    let name = std::path::Path::new(&path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Program")
        .to_string();
    Some(ShortcutItem { name, path })
}

fn faint(c: Rgba, a: u8) -> Rgba {
    Rgba(c.0, c.1, c.2, a)
}

impl Panel for ShortcutsPanel {
    fn id(&self) -> PanelId {
        PanelId::Shortcuts
    }

    fn on_open(&mut self, _ctx: &mut Ctx) {}

    fn on_close(&mut self, _ctx: &mut Ctx) {}

    fn on_event(&mut self, _e: &crate::events::AppEvent, _ctx: &mut Ctx) -> bool {
        false
    }

    fn draw(&mut self, p: &mut Painter, area: RectF, hits: &mut Vec<HitRegion>) {
        let theme = p.theme.clone();

        // Header with "+ Add shortcut" button
        let add_btn = RectF { x: area.x, y: area.y, w: 150.0, h: 28.0 };
        p.round_rect(add_btn, 14.0, faint(theme.accent, 0x28));
        p.icon(GLYPH_ADD, RectF { x: add_btn.x + 10.0, y: add_btn.y, w: 18.0, h: add_btn.h }, 12.0, theme.accent);
        let add_st = TextStyle { size: 12.0, weight: 600, color: theme.accent, ..TextStyle::default() };
        p.text(tr("Add shortcut"), RectF { x: add_btn.x + 32.0, y: add_btn.y, w: add_btn.w - 40.0, h: add_btn.h }, &add_st);
        hits.push(HitRegion { rect: add_btn, action: Action::Shortcut(ShortcutAction::Add), drag: false });

        let list_area = RectF {
            x: area.x,
            y: area.y + HEADER_H,
            w: area.w,
            h: (area.h - HEADER_H).max(0.0),
        };

        if self.items.is_empty() {
            let empty_st = TextStyle { size: 13.0, color: theme.subtext, align: Align::Center, ..TextStyle::default() };
            p.text(tr("No shortcuts yet. Click Add shortcut to pick a program."), list_area, &empty_st);
            return;
        }

        let mut y = list_area.y - self.scroll;
        for (idx, item) in self.items.iter().enumerate() {
            if y + CARD_H >= list_area.y && y <= list_area.y + list_area.h {
                let card = RectF { x: list_area.x, y, w: list_area.w, h: CARD_H };
                p.round_rect(card, CARD_R, faint(theme.text, 0x12));

                let icon_r = RectF { x: card.x + 10.0, y: card.y, w: 24.0, h: card.h };
                p.icon(GLYPH_APP, icon_r, 15.0, theme.accent);

                let del_r = RectF { x: card.x + card.w - 34.0, y: card.y, w: 28.0, h: card.h };
                p.icon(GLYPH_DELETE, del_r, 13.0, theme.subtext);
                hits.push(HitRegion { rect: del_r, action: Action::Shortcut(ShortcutAction::Delete(idx)), drag: false });

                let title_r = RectF { x: card.x + 40.0, y: card.y + 4.0, w: card.w - 80.0, h: 18.0 };
                let title_st = TextStyle { size: 12.5, weight: 600, color: theme.text, ..TextStyle::default() };
                p.text(&item.name, title_r, &title_st);

                let path_r = RectF { x: card.x + 40.0, y: card.y + 22.0, w: card.w - 80.0, h: 16.0 };
                let path_st = TextStyle { size: 10.5, color: theme.subtext, ..TextStyle::default() };
                p.text(&item.path, path_r, &path_st);

                let launch_r = RectF { x: card.x, y: card.y, w: card.w - 36.0, h: card.h };
                hits.push(HitRegion { rect: launch_r, action: Action::Shortcut(ShortcutAction::Launch(idx)), drag: false });
            }
            y += CARD_H + CARD_GAP;
        }
    }

    fn on_action(&mut self, a: &Action, _ctx: &mut Ctx) -> bool {
        let Action::Shortcut(act) = a else { return false };
        match act {
            ShortcutAction::Add => {
                if let Some(item) = pick_program() {
                    self.items.push(item);
                    self.save();
                }
            }
            ShortcutAction::Launch(idx) => {
                if let Some(item) = self.items.get(*idx) {
                    let _ = Command::new("cmd")
                        .args(["/C", "start", "", &item.path])
                        .spawn();
                }
            }
            ShortcutAction::Delete(idx) => {
                if *idx < self.items.len() {
                    self.items.remove(*idx);
                    self.save();
                }
            }
        }
        true
    }
}
