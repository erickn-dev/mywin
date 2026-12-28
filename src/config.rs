//! Configuração em %APPDATA%\\MyWin\\config.json.
use crate::widgets::{Look, COUNT, THEMES};
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Clone, PartialEq)]
pub struct Pin { pub path: String, pub exe: String, pub name: String }

#[derive(Clone)]
pub struct Config {
    pub theme: usize,
    pub glass: bool,
    pub wallpaper: bool,
    /// wallpaper parado: o pixel art fica como imagem fixa
    pub still: bool,
    /// 0 segue o visual geral, 1 pixel, 2 suave
    pub notch_style: u8,
    /// fundo preto em vez da cor do tema
    pub notch_dark: bool,
    /// 0 compacta, 1 normal, 2 grande
    pub notch_size: u8,
    pub notch_line: bool,
    pub notch_notes: bool,
    pub notch_music: bool,
    pub fps: u32,
    pub size: i32,
    pub opacity: u32,
    pub radius: i32,
    pub line: i32,
    /// painel, borda, destaque, texto; None = cor do tema
    pub colors: [Option<u32>; 4],
    pub styles: Vec<Look>,
    pub widgets: [bool; COUNT],
    pub pos: [Option<(i32, i32)>; COUNT],
    pub topic: u8,
    pub coins: [u8; 3],
    pub tasks: Vec<(bool, String)>,
    pub snap: bool,
    pub lock: bool,
    pub battery: bool,
    pub city: String,
    pub lat: f64,
    pub lon: f64,
    pub bar: bool,
    pub bar_float: bool,
    pub bar_left: bool,
    /// 0 ladrilho branco, 1 escuro, 2 tema, 3 original, 4 pixel art
    pub bar_icons: u8,
    pub bar_clock: bool,
    pub bar_status: bool,
    /// 0 compacta, 1 normal, 2 grande
    pub bar_size: u8,
    /// margem em volta das janelas maximizadas
    pub gap: i32,
    pub anim: bool,
    pub game_mode: bool,
    pub updates: bool,
    /// lançador rápido no teclado
    pub finder: bool,
    /// notas do widget
    pub stickies: Vec<String>,
    /// textos copiados que a pessoa fixou
    pub pinned: Vec<String>,
    pub focus_len: u32,
    pub layouts: Vec<crate::arrange::Layout>,
    /// 0 nenhum, 1 capivara, 2 gato, 3 fantasma
    pub pet: u8,
    /// bichinho também com janela maximizada
    pub pet_over: bool,
    pub rec_sound: bool,
    /// já abriu espaço para o clima com previsão
    pub tall_wx: bool,
    /// clima só com o tempo de agora
    pub wx_simple: bool,
    /// quantas vezes cada coisa foi aberta por ele
    pub uses: std::collections::HashMap<String, u32>,
    /// última versão nova já anunciada
    pub told: String,
    /// hora e status: 0 junto dos apps, 1 doca separada, 2 escondidos no canto
    pub side: u8,
    /// espessura e cor (0 destaque, 1 borda, 2 texto) da moldura das janelas maximizadas
    pub ring: i32,
    pub ring_color: u8,
    /// contorno colorido na janela ativa
    pub outline: bool,
    pub notch: bool,
    /// guarda os textos copiados (só na memória)
    pub clip: bool,
    pub shelf: Vec<String>,
    /// a notch escolhe a aba sozinha
    pub smart: bool,
    pub habits: crate::smart::Habits,
    /// (segundos desde 1970, texto)
    pub reminders: Vec<(u64, String)>,
    pub pins: Option<Vec<Pin>>,
    /// atalhos da barra do Windows que já foram trazidos; assim um app removido daqui não volta sozinho
    pub seen: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            theme: 0, glass: false, wallpaper: true, still: false, notch_style: 0, notch_dark: true, notch_size: 1, notch_line: true, notch_notes: true, notch_music: true, fps: 12, size: 2, opacity: 85, radius: 10, line: 1, colors: [None; 4], styles: vec![],
            widgets: std::array::from_fn(|i| i < 3), pos: [None; COUNT], topic: 0, coins: [0, 1, 2], tasks: vec![], snap: true, lock: false, battery: true, city: String::new(), lat: 0.0, lon: 0.0,
            bar: true, bar_float: false, bar_left: false, bar_icons: 0, bar_clock: true, bar_status: true, bar_size: 2, gap: 12, anim: true, game_mode: true, updates: true, finder: true, stickies: vec![], pinned: vec![], focus_len: 25, layouts: vec![], pet: 0, pet_over: true, rec_sound: true, tall_wx: true, wx_simple: false, uses: Default::default(), told: String::new(), side: 1, ring: 2, ring_color: 0, outline: false, notch: true, clip: false, shelf: vec![], smart: true, habits: Default::default(), reminders: vec![], pins: None, seen: vec![],
        }
    }
}

fn path() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("MyWin").join("config.json")
}

impl Config {
    pub fn look(&self) -> Look {
        let t = &THEMES[self.theme];
        let c = |i: usize, d: u32| self.colors[i].unwrap_or(d);
        Look { glass: self.glass, panel: c(0, t.panel), border: c(1, t.border), accent: c(2, t.accent), text: c(3, t.text),
            opacity: self.opacity as f32 / 100.0, radius: self.radius, line: self.line }
    }
    pub fn apply(&mut self, k: &Look) {
        self.glass = k.glass;
        self.colors = [Some(k.panel), Some(k.border), Some(k.accent), Some(k.text)];
        self.opacity = (k.opacity * 100.0).round() as u32;
        self.radius = k.radius;
        self.line = k.line;
    }

    pub fn load() -> Self {
        let mut c = Config::default();
        let Some(v) = std::fs::read(path()).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return c };
        let b = |k: &str, d: bool| v[k].as_bool().unwrap_or(d);
        let n = |k: &str, d: u64| v[k].as_u64().unwrap_or(d);
        let col = |x: &Value| x.as_u64().map(|x| x as u32 & 0xFFFFFF);
        c.theme = (n("theme", 0) as usize).min(THEMES.len() - 1);
        c.glass = b("glass", c.glass);
        c.wallpaper = b("wallpaper", c.wallpaper);
        c.still = b("still", false);
        c.notch_style = n("notch_style", 0).min(2) as u8;
        c.notch_dark = b("notch_dark", true);
        c.notch_size = n("notch_size", 1).min(2) as u8;
        c.notch_line = b("notch_line", true);
        c.notch_notes = b("notch_notes", true);
        c.notch_music = b("notch_music", true);
        c.fps = n("fps", 12).clamp(1, 30) as u32;
        c.size = n("size", 2).clamp(1, 6) as i32;
        c.opacity = n("opacity", 85).min(100) as u32;
        c.radius = n("radius", 10).min(26) as i32;
        c.line = n("line", 1).min(3) as i32;
        c.colors[2] = col(&v["accent"]);
        for i in 0..4 { c.colors[i] = col(&v["colors"][i]).or(c.colors[i]) }
        for s in v["styles"].as_array().into_iter().flatten().take(8) {
            c.styles.push(Look {
                glass: s["glass"].as_bool().unwrap_or(false), panel: col(&s["panel"]).unwrap_or(0), border: col(&s["border"]).unwrap_or(0),
                accent: col(&s["accent"]).unwrap_or(0xFFFFFF), text: col(&s["text"]).unwrap_or(0xFFFFFF),
                opacity: s["opacity"].as_f64().unwrap_or(0.85).clamp(0.0, 1.0) as f32,
                radius: s["radius"].as_i64().unwrap_or(10).clamp(0, 26) as i32, line: s["line"].as_i64().unwrap_or(1).clamp(0, 3) as i32,
            });
        }
        c.snap = b("snap", c.snap);
        c.lock = b("lock", c.lock);
        c.battery = b("battery", c.battery);
        c.city = v["city"].as_str().unwrap_or("").to_string();
        c.lat = v["lat"].as_f64().unwrap_or(0.0);
        c.lon = v["lon"].as_f64().unwrap_or(0.0);
        c.bar = b("bar", c.bar);
        c.bar_float = b("bar_float", c.bar_float);
        c.bar_left = b("bar_left", c.bar_left);
        c.bar_icons = n("bar_icons", 0).min(4) as u8;
        let fresh = v["side"].is_null();
        c.bar_clock = fresh || b("dock_clock", c.bar_clock);
        c.bar_status = fresh || b("dock_status", c.bar_status);
        c.side = n("side", 1).min(2) as u8;
        c.ring = n("ring", 2).min(10) as i32;
        c.ring_color = n("ring_color", 0).min(2) as u8;
        c.outline = b("outline", false);
        c.anim = b("anim", true);
        c.game_mode = b("game_mode", true);
        c.updates = b("updates", true);
        c.finder = b("finder", true);
        let list = |k: &str| v[k].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(str::to_string)).collect::<Vec<_>>();
        c.stickies = list("stickies");
        c.pet = n("pet", 0).min(3) as u8;
        c.pet_over = b("pet_over", true);
        c.rec_sound = b("rec_sound", true);
        c.tall_wx = b("tall_wx", false);
        c.wx_simple = b("wx_simple", false);
        c.layouts = v["layouts"].as_array().into_iter().flatten().filter_map(|l| Some(crate::arrange::Layout { name: l["name"].as_str()?.to_string(), slots: l["slots"].as_array()?.iter().filter_map(|s| {
            let r = |i: usize| s["rect"][i].as_i64().map(|v| v as i32);
            Some(crate::arrange::Slot { key: s["key"].as_str()?.to_string(), path: s["path"].as_str()?.to_string(), rect: [r(0)?, r(1)?, r(2)?, r(3)?], max: s["max"].as_bool()? })
        }).collect() })).collect();
        c.pinned = list("pinned");
        c.focus_len = Some(n("focus_len", 25) as u32).filter(|l| [15, 25, 50].contains(l)).unwrap_or(25);
        for (k, n) in v["uses"].as_object().into_iter().flatten() { if let Some(n) = n.as_u64() { c.uses.insert(k.clone(), n.min(999) as u32); } }
        c.told = v["told"].as_str().unwrap_or("").to_string();
        c.notch = b("notch", true);
        c.clip = b("clip", false);
        c.smart = b("smart", true);
        for (k, a) in v["habits"].as_object().into_iter().flatten() { c.habits.insert(k.clone(), std::array::from_fn(|i| a[i].as_f64().unwrap_or(0.0).clamp(0.0, 100.0) as f32)); }
        c.shelf = v["shelf"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(str::to_string)).collect();
        c.reminders = v["reminders"].as_array().into_iter().flatten().filter_map(|r| Some((r[0].as_u64()?, r[1].as_str()?.to_string()))).collect();
        c.gap = n("gap", 12).min(40) as i32;
        c.bar_size = n("bar_size", 2).min(2) as u8;
        c.pins = v["pins"].as_array().map(|a| a.iter().map(|p| {
            let s = |k: &str| p[k].as_str().unwrap_or("").to_string();
            Pin { path: s("path"), exe: s("exe"), name: s("name") }
        }).filter(|p| !p.path.is_empty()).collect());
        c.seen = match v["seen"].as_array() {
            Some(a) => a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect(),
            None => c.pins.iter().flatten().map(|p| p.path.clone()).collect(),
        };
        c.topic = n("topic", 0).min(6) as u8;
        for i in 0..3 { c.coins[i] = v["coins"][i].as_u64().unwrap_or(i as u64).min(6) as u8 }
        c.tasks = v["tasks"].as_array().into_iter().flatten().filter_map(|r| Some((r[0].as_bool()?, r[1].as_str()?.to_string()))).collect();
        for i in 0..COUNT {
            c.widgets[i] = v["widgets"][i].as_bool().unwrap_or(i < 3);
            if let (Some(x), Some(y)) = (v["pos"][i][0].as_i64(), v["pos"][i][1].as_i64()) { c.pos[i] = Some((x as i32, y as i32)) }
        }
        c
    }

    pub fn save(&self) {
        let pos: Vec<Value> = self.pos.iter().map(|p| p.map_or(Value::Null, |(x, y)| json!([x, y]))).collect();
        let styles: Vec<Value> = self.styles.iter().map(|s| json!({
            "glass": s.glass, "panel": s.panel, "border": s.border, "accent": s.accent, "text": s.text,
            "opacity": s.opacity, "radius": s.radius, "line": s.line })).collect();
        let layouts: Vec<Value> = self.layouts.iter().map(|l| json!({"name": l.name, "slots": l.slots.iter().map(|s| json!({"key": s.key, "path": s.path, "rect": s.rect, "max": s.max})).collect::<Vec<_>>()})).collect();
        let pins = self.pins.as_ref().map(|v| v.iter().map(|p| json!({"path": p.path, "exe": p.exe, "name": p.name})).collect::<Vec<_>>());
        let v = json!({
            "theme": self.theme, "glass": self.glass, "wallpaper": self.wallpaper, "still": self.still, "notch_style": self.notch_style, "notch_dark": self.notch_dark, "notch_size": self.notch_size, "notch_line": self.notch_line, "notch_notes": self.notch_notes, "notch_music": self.notch_music, "fps": self.fps, "size": self.size,
            "opacity": self.opacity, "radius": self.radius, "line": self.line, "colors": self.colors, "styles": styles,
            "widgets": self.widgets, "topic": self.topic, "coins": self.coins, "tasks": self.tasks, "pos": pos, "snap": self.snap, "lock": self.lock, "battery": self.battery,
            "city": self.city, "lat": self.lat, "lon": self.lon, "bar": self.bar, "bar_float": self.bar_float,
            "bar_left": self.bar_left, "bar_icons": self.bar_icons, "dock_clock": self.bar_clock, "dock_status": self.bar_status, "bar_size": self.bar_size, "gap": self.gap, "anim": self.anim, "game_mode": self.game_mode, "updates": self.updates, "finder": self.finder, "stickies": self.stickies, "pinned": self.pinned, "focus_len": self.focus_len, "pet": self.pet, "pet_over": self.pet_over, "rec_sound": self.rec_sound, "tall_wx": self.tall_wx, "wx_simple": self.wx_simple, "layouts": layouts, "uses": self.uses, "told": self.told, "side": self.side, "ring": self.ring, "ring_color": self.ring_color, "outline": self.outline, "notch": self.notch, "clip": self.clip, "smart": self.smart, "habits": self.habits, "shelf": self.shelf, "reminders": self.reminders, "pins": pins, "seen": self.seen
        });
        let p = path();
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        // grava ao lado e troca, para nunca deixar o arquivo pela metade
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, serde_json::to_vec_pretty(&v).unwrap()).is_ok() { let _ = std::fs::rename(tmp, p); }
    }
}
