//! Lançador rápido: um atalho abre a busca de apps, jogos, arquivos e contas. Tudo é procurado neste PC;
//! só a linha "Pesquisar no Google" usa a internet, e só se a pessoa escolher.
use crate::anim::{ease, flag};
use crate::canvas::{squircle, wide, Canvas};
use crate::clip::Clip;
use crate::games::Game;
use crate::notch::fit;
use crate::scene::mix;
use crate::widgets::Look;
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::Path;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::System::Com::CoTaskMemFree;

const W: i32 = 580;
const TOP: i32 = 60;
const ROW: i32 = 46;
pub const SHOW: usize = 7;
const MAX_FILES: usize = 20000;

#[derive(Clone, PartialEq, Debug)]
pub enum Do { Run(String, String), Copy(String), Web(String), Cmd(u8), Layout(String) }
/// `pic` diz de onde vem o ícone; vazio usa um desenho nosso.
#[derive(Clone, PartialEq, Debug)]
pub struct Found { pub name: String, pub sub: String, pub pic: String, pub act: Do, score: i32 }
#[derive(Clone)]
pub struct Entry { name: String, low: String, path: String }

pub static APPS: Mutex<Vec<Entry>> = Mutex::new(vec![]);
pub static FILES: Mutex<Vec<Entry>> = Mutex::new(vec![]);
type Pics = Vec<(String, Option<Vec<u32>>)>;
pub static PICS: Mutex<Pics> = Mutex::new(vec![]);
/// Muda a cada abertura: uma varredura antiga percebe e para.
static TURN: AtomicU32 = AtomicU32::new(0);

/// Sem acentos e em minúsculas, para "musica" achar "Música".
pub fn plain(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).map(|c| match c { 'á' | 'à' | 'ã' | 'â' | 'ä' => 'a', 'é' | 'ê' | 'è' | 'ë' => 'e', 'í' | 'î' | 'ì' | 'ï' => 'i', 'ó' | 'õ' | 'ô' | 'ò' | 'ö' => 'o', 'ú' | 'û' | 'ù' | 'ü' => 'u', 'ç' => 'c', 'ñ' => 'n', c => c }).collect()
}

fn score(low: &str, q: &str) -> i32 {
    let words = || low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    let base = if low == q { 130 } else if low.starts_with(q) { 100 } else if words().any(|w| w.starts_with(q)) { 80 }
        else if q.len() >= 2 && words().filter_map(|w| w.chars().next()).collect::<String>().starts_with(q) { 70 }
        else if low.contains(q) { 50 } else if q.contains(' ') && q.split_whitespace().all(|p| low.contains(p)) { 45 } else { return 0 };
    (base - low.len() as i32 / 8).max(1)
}

const CMDS: [(&str, &str, u8); 9] = [("Gravar a tela", "começa ou termina a gravação", 6), ("Salvar arranjo de janelas", "guarda os programas abertos e o lugar de cada um", 7), ("Buscar nos copiados", "", 8), ("Personalizar o MyWin", "cores, widgets, barra e notch", 0), ("Novo lembrete", "aparece na notch na hora certa", 1), ("Nova tarefa", "vai para o widget de tarefas", 2), ("Bloquear o PC", "volta para a tela de entrada", 3), ("Configurações do Windows", "", 4), ("Lixeira", "", 5)];

/// Busca só no que foi copiado.
pub fn search_clips(text: &str, clips: &[Clip]) -> Vec<Found> {
    let q = plain(text.trim());
    clips.iter().filter(|c| c.img.is_none() && (q.is_empty() || plain(&c.text).contains(&q))).take(SHOW).map(|c| Found { name: c.text.split_whitespace().collect::<Vec<_>>().join(" "), sub: if c.pin { "Fixado" } else { "Copiado" }.into(), pic: String::new(), act: Do::Copy(c.text.clone()), score: 0 }).collect()
}
pub fn search(text: &str, apps: &[Entry], files: &[Entry], games: &[Game], layouts: &[String], uses: &HashMap<String, u32>) -> Vec<Found> {
    let text = text.trim();
    let q = plain(text);
    let used = |k: &str| uses.get(k).copied().unwrap_or(0).min(12) as i32 * 3;
    let mut out: Vec<Found> = vec![];
    if let Some(v) = calc(text) { let s = number(v); out.push(Found { name: format!("= {s}"), sub: "Enter copia o resultado".into(), pic: String::new(), act: Do::Copy(s), score: 1000 }) }
    // sem texto, sugere o que a pessoa mais abre por aqui
    let rank = |low: &str, key: &str, extra: i32| if q.is_empty() { used(key) } else { let s = score(low, &q); if s == 0 { 0 } else { s + extra + used(key) } };
    for g in games {
        let s = rank(&plain(&g.name), &g.run, 14);
        if s > 0 { out.push(Found { name: g.name.clone(), sub: "Jogo".into(), pic: g.icon(), act: Do::Run(g.run.clone(), g.args.clone()), score: s }) }
    }
    let seen: Vec<String> = out.iter().map(|f| plain(&f.name)).collect();
    for a in apps {
        let s = rank(&a.low, &a.path, 10);
        if s > 0 && !seen.contains(&a.low) { out.push(Found { name: a.name.clone(), sub: "App".into(), pic: a.path.clone(), act: Do::Run(a.path.clone(), String::new()), score: s }) }
    }
    if q.is_empty() { out.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.name.cmp(&b.name))); out.truncate(SHOW); return out }
    for (n, s, c) in CMDS { let v = score(&plain(n), &q); if v > 0 { out.push(Found { name: n.into(), sub: s.into(), pic: String::new(), act: Do::Cmd(c), score: v + 4 }) } }
    for l in layouts { let v = score(&plain(&format!("arranjo {l}")), &q); if v > 0 { out.push(Found { name: format!("Arranjo: {l}"), sub: "abre os programas e arruma as janelas".into(), pic: String::new(), act: Do::Layout(l.clone()), score: v + 12 }) } }
    if q.len() >= 2 {
        for f in files {
            let s = rank(&f.low, &f.path, -25);
            if s > 0 { out.push(Found { name: f.name.clone(), sub: Path::new(&f.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(), pic: f.path.clone(), act: Do::Run(f.path.clone(), String::new()), score: s }) }
        }
    }
    out.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.name.len().cmp(&b.name.len())));
    out.truncate(SHOW - 1);
    out.push(Found { name: format!("Pesquisar no Google: {text}"), sub: "abre no navegador".into(), pic: String::new(), act: Do::Web(text.into()), score: 0 });
    out
}

/// Conta simples: + - * / % ^ e parênteses, com vírgula ou ponto.
pub fn calc(s: &str) -> Option<f64> {
    let t: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).map(|c| match c { ',' => '.', 'x' | 'X' | '×' => '*', '÷' | ':' => '/', c => c }).collect();
    // precisa ter número e operação, senão "2024" viraria conta
    if t.len() > 80 || !t.iter().any(|c| c.is_ascii_digit()) || !t.iter().skip(1).any(|c| "+-*/%^".contains(*c)) { return None }
    struct Eval { t: Vec<char>, i: usize }
    impl Eval {
        fn eat(&mut self, c: char) -> bool { let ok = self.t.get(self.i) == Some(&c); self.i += ok as usize; ok }
        fn sum(&mut self) -> Option<f64> { let mut v = self.mul()?; loop { if self.eat('+') { v += self.mul()? } else if self.eat('-') { v -= self.mul()? } else { return Some(v) } } }
        fn mul(&mut self) -> Option<f64> { let mut v = self.sign()?; loop { if self.eat('*') { v *= self.sign()? } else if self.eat('/') { v /= self.sign()? } else if self.eat('%') {
            // "200*10%" é porcentagem; "7%3" é resto
            if self.t.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == '(') { v %= self.sign()? } else { v /= 100.0 }
        } else { return Some(v) } } }
        fn sign(&mut self) -> Option<f64> { if self.eat('-') { return self.sign().map(|v| -v) } let v = self.atom()?; if self.eat('^') { Some(v.powf(self.sign()?)) } else { Some(v) } }
        fn atom(&mut self) -> Option<f64> {
            if self.eat('(') { let v = self.sum()?; return self.eat(')').then_some(v) }
            let a = self.i;
            while self.t.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == '.') { self.i += 1 }
            self.t[a..self.i].iter().collect::<String>().parse().ok()
        }
    }
    let mut p = Eval { t, i: 0 };
    let v = p.sum()?;
    (p.i == p.t.len() && v.is_finite()).then_some(v)
}
fn number(v: f64) -> String {
    let s = format!("{v:.8}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.replace('.', ",") }
}

type P = *mut c_void;
unsafe fn vt<T: Copy>(o: P, i: usize) -> T { std::mem::transmute_copy(&*(*(o as *const *const P)).add(i)) }
unsafe fn release(o: P) { if !o.is_null() { vt::<unsafe extern "system" fn(P) -> u32>(o, 2)(o); } }
/// Todos os apps do menu Iniciar, inclusive os da Store.
fn list_apps() -> Vec<Entry> {
    let mut out = vec![];
    unsafe {
        let (mut dir, mut en): (P, P) = (null_mut(), null_mut());
        windows_sys::Win32::UI::Shell::SHCreateItemFromParsingName(wide("shell:AppsFolder").as_ptr(), null_mut(), &GUID::from_u128(0x43826D1E_E718_42EE_BC55_A1E261C37BFE), &mut dir);
        if dir.is_null() { return out }
        vt::<unsafe extern "system" fn(P, P, *const GUID, *const GUID, *mut P) -> i32>(dir, 3)(dir, null_mut(), &GUID::from_u128(0x94F60519_2850_4924_AA5A_D15E84868039), &GUID::from_u128(0x70629033_E363_4A28_A567_0DB78006E6D7), &mut en);
        while !en.is_null() {
            let (mut it, mut n): (P, u32) = (null_mut(), 0);
            if vt::<unsafe extern "system" fn(P, u32, *mut P, *mut u32) -> i32>(en, 3)(en, 1, &mut it, &mut n) != 0 || it.is_null() { break }
            let text = |kind: u32| {
                let mut s: *mut u16 = null_mut();
                if vt::<unsafe extern "system" fn(P, u32, *mut *mut u16) -> i32>(it, 5)(it, kind, &mut s) < 0 || s.is_null() { return String::new() }
                let n = (0..).take_while(|&i| *s.add(i) != 0).count();
                let t = String::from_utf16_lossy(std::slice::from_raw_parts(s, n));
                CoTaskMemFree(s as _);
                t
            };
            let (name, id) = (text(0), text(0x8001_8001));
            release(it);
            let low = plain(&name);
            // atalhos de desinstalar e páginas de ajuda não são o que se procura
            if name.is_empty() || id.is_empty() || id.starts_with("http") || low.contains("uninstall") || low.contains("desinstalar") { continue }
            out.push(Entry { path: format!("shell:AppsFolder\\{id}"), name, low });
        }
        release(en);
        release(dir);
    }
    out
}
pub fn folder(id: u128) -> Option<std::path::PathBuf> {
    unsafe {
        let mut s: *mut u16 = null_mut();
        if windows_sys::Win32::UI::Shell::SHGetKnownFolderPath(&GUID::from_u128(id), 0, null_mut(), &mut s) != 0 || s.is_null() { return None }
        let n = (0..).take_while(|&i| *s.add(i) != 0).count();
        let p = String::from_utf16_lossy(std::slice::from_raw_parts(s, n));
        CoTaskMemFree(s as _);
        Some(p.into())
    }
}
fn walk(dir: &Path, depth: u8, turn: u32, out: &mut Vec<Entry>) {
    use std::os::windows::fs::MetadataExt;
    let mut subs = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if out.len() >= MAX_FILES || TURN.load(Ordering::Relaxed) != turn { return }
        let name = e.file_name().to_string_lossy().into_owned();
        let Ok(m) = e.metadata() else { continue };
        // ocultos, de sistema e pastas de programação enchem a lista à toa
        if name.starts_with(['.', '~', '$']) || m.file_attributes() & 6 != 0 || ["node_modules", "target", "venv", "__pycache__", "desktop.ini"].contains(&name.as_str()) { continue }
        if m.is_dir() && m.file_attributes() & 0x400 == 0 && depth > 0 { subs.push(e.path()) }
        out.push(Entry { low: plain(&name), path: e.path().to_string_lossy().into_owned(), name });
    }
    for s in subs { walk(&s, depth - 1, turn, out) }
}
/// Lê apps e arquivos em segundo plano; os apps chegam primeiro.
pub fn scan(main: isize, msg: u32) {
    let turn = TURN.fetch_add(1, Ordering::Relaxed) + 1;
    std::thread::spawn(move || unsafe {
        use windows_sys::Win32::System::Threading::*;
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        windows_sys::Win32::System::Ole::OleInitialize(std::ptr::null());
        let tell = || windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(main as HWND, msg, 0, 0);
        let v = list_apps();
        if !v.is_empty() { *APPS.lock().unwrap() = v }
        tell();
        let mut v = vec![];
        // área de trabalho, documentos, downloads, imagens, vídeos e músicas
        for id in [0xB4BFCC3A_DB2C_424C_B029_7FE99A87C641, 0xFDD39AD0_238F_46AF_ADB4_6C85480369C7, 0x374DE290_123F_4565_9164_39C4925E467B, 0x33E28130_4E1E_4676_835A_98395C3BC3BB, 0x18989B1D_99B5_455B_841C_AB7C74E4DDFC, 0x4BD8D571_6D19_48D3_BE97_422220080E43] {
            if let Some(p) = folder(id) { walk(&p, 5, turn, &mut v) }
        }
        if TURN.load(Ordering::Relaxed) == turn { *FILES.lock().unwrap() = v; tell(); }
        windows_sys::Win32::System::Ole::OleUninitialize();
    });
}
/// Ao fechar, a lista de arquivos sai da memória.
pub fn forget() { TURN.fetch_add(1, Ordering::Relaxed); *FILES.lock().unwrap() = vec![] }

pub struct Finder {
    pub hwnd: HWND, /** procurando só nos copiados */ pub clips: bool, pub text: Vec<char>, caret: usize, all: bool, pub list: Vec<Found>, pub sel: usize, /** onde o mouse estava, na tela */ pub mouse: (i32, i32), slide: f32, h: f32, a: f32, pub closing: bool, pub blink: bool, pub moving: bool,
    dpi: i32, x: i32, y: i32, pics: HashMap<String, Option<Arc<Vec<u32>>>>, fresh: f32,
}

impl Finder {
    pub fn new(hwnd: HWND, dpi: u32, m: RECT) -> Self {
        let dpi = dpi as i32;
        Finder { hwnd, clips: false, text: vec![], caret: 0, all: false, list: vec![], sel: 0, mouse: (0, 0), slide: 0.0, h: TOP as f32, a: 0.0, closing: false, blink: true, moving: true, dpi, x: (m.left + m.right - W * dpi / 96) / 2, y: m.top + (m.bottom - m.top) * 20 / 100, pics: HashMap::new(), fresh: 1.0 }
    }
    pub fn gone(&self) -> bool { self.closing && self.a <= 0.0 }
    pub fn value(&self) -> String { self.text.iter().collect() }
    pub fn insert(&mut self, s: &str) {
        if self.all { self.text.clear(); self.caret = 0; self.all = false }
        for c in s.chars().map(|c| if c.is_control() { ' ' } else { c }) { if self.text.len() < 100 { self.text.insert(self.caret, c); self.caret += 1 } }
        self.touch()
    }
    pub fn erase(&mut self, ahead: bool) {
        if self.all { self.text.clear(); self.caret = 0; self.all = false } else if ahead { if self.caret < self.text.len() { self.text.remove(self.caret); } } else if self.caret > 0 { self.caret -= 1; self.text.remove(self.caret); }
        self.touch()
    }
    pub fn go(&mut self, d: i32) { self.caret = match d { -2 => 0, 2 => self.text.len(), d => (self.caret as i32 + d).clamp(0, self.text.len() as i32) as usize }; self.all = false; self.touch() }
    pub fn select(&mut self) { self.all = !self.text.is_empty(); self.touch() }
    fn touch(&mut self) { self.blink = true; self.moving = true }
    pub fn step(&mut self, d: i32) { let n = self.list.len() as i32; if n > 0 { self.sel = (self.sel as i32 + d).rem_euclid(n) as usize } self.moving = true }
    /// Linha sob o ponto, em coordenadas da janela.
    pub fn at(&self, y: i32) -> Option<usize> { let v = y * 96 / self.dpi - TOP; (v >= 0).then_some((v / ROW) as usize).filter(|i| *i < self.list.len()) }
    /// Troca a lista e devolve os ícones que ainda faltam.
    pub fn show(&mut self, list: Vec<Found>, keep: bool) -> Vec<String> {
        if list == self.list { return vec![] }
        // a lista cresceu enquanto a pessoa escolhia: segue o mesmo item, não a mesma linha
        let held = if keep && self.sel > 0 { self.list.get(self.sel).and_then(|o| list.iter().position(|n| n.act == o.act)) } else { None };
        if let Some(i) = held { if i != self.sel { self.sel = i; self.slide = i as f32 } } else if !keep { self.sel = 0 }
        self.sel = self.sel.min(list.len().saturating_sub(1));
        if self.list.is_empty() || list.is_empty() || self.list[0].name != list[0].name { self.fresh = 0.35 }
        self.list = list;
        self.moving = true;
        let need: Vec<String> = self.list.iter().map(|f| f.pic.clone()).filter(|p| !p.is_empty() && !self.pics.contains_key(p)).collect();
        for p in &need { self.pics.insert(p.clone(), None); }
        need
    }
    pub fn take_pics(&mut self) { for (k, v) in PICS.lock().unwrap().drain(..) { self.pics.insert(k, v.map(Arc::new)); } self.moving = true }

    pub fn draw(&mut self, dt: f32, k: &Look) {
        let cv = self.paint(dt, k);
        cv.present(self.hwnd, self.x, self.y - ((1.0 - self.a) * (14 * self.dpi / 96) as f32) as i32, self.a);
    }
    fn paint(&mut self, dt: f32, k: &Look) -> Canvas {
        let dpi = self.dpi;
        let d = |v: i32| v * dpi / 96;
        let goal = TOP + if self.list.is_empty() { 0 } else { self.list.len() as i32 * ROW + 10 };
        self.moving = ease(&mut self.a, flag(!self.closing), dt, if self.closing { 24.0 } else { 16.0 }, 0.01);
        self.moving |= ease(&mut self.h, goal as f32, dt, 18.0, 0.4) | ease(&mut self.slide, self.sel as f32, dt, 22.0, 0.005) | ease(&mut self.fresh, 1.0, dt, 14.0, 0.01);
        let (w, h) = (d(W), (self.h * dpi as f32 / 96.0).round() as i32);
        let mut cv = Canvas::new(w, h);
        let soft = k.glass;
        let bg = mix(k.panel, 0x0B0A0A, 0.72) & 0xFFFFFF;
        let u = d(2).max(1);
        let shape = |cv: &mut Canvas, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32, a: f32| {
            if soft { cv.round(x as f32, y as f32, w as f32, h as f32, d(r) as f32, |_, _| (c, a)); return }
            cv.rect(x + u, y, w - 2 * u, u, c, a);
            cv.rect(x, y + u, w, h - 2 * u, c, a);
            cv.rect(x + u, y + h - u, w - 2 * u, u, c, a);
        };
        let e = if soft { d(1).max(1) } else { u };
        shape(&mut cv, 0, 0, w, h, 22, mix(k.border, bg, if soft { 0.45 } else { 0.1 }), 1.0);
        shape(&mut cv, e, e, w - 2 * e, h - 2 * e, 21, bg, 1.0);
        lens(&mut cv, d(32) as f32, d(30) as f32, d(22) as f32, k.accent, 1.0);
        let (px, tx, ty, room) = (d(19), d(58), d(17), w - d(80));
        let meas = |a: usize, b: usize| Canvas::measure(&self.text[a..b].iter().collect::<String>(), px, 400);
        let mut first = 0;
        while first < self.caret && meas(first, self.caret) > room { first += 1 }
        let mut last = self.text.len();
        while last > self.caret && meas(first, last) > room { last -= 1 }
        if self.all { cv.rect(tx - d(2), d(15), meas(first, last) + d(4), d(30), k.accent, 0.38) }
        if self.text.is_empty() { cv.text(if self.clips { "Buscar no que você copiou" } else { "Buscar app, jogo, arquivo ou fazer uma conta" }, tx + d(3), ty, px, 400, k.text, 0.38, 0); }
        cv.text(&self.text[first..last].iter().collect::<String>(), tx, ty, px, 400, k.text, 1.0, 0);
        if self.blink && !self.all { cv.rect(tx + if self.caret > first { meas(first, self.caret) } else { 0 }, d(17), d(2).max(1), d(26), k.accent, 1.0) }
        if !self.list.is_empty() {
            cv.rect(d(16), d(TOP) - d(2), w - d(32), d(1).max(1), k.text, 0.10);
            shape(&mut cv, d(8), d(TOP) + d(4) + (self.slide * d(ROW) as f32).round() as i32, w - d(16), d(ROW - 4), 12, k.accent, 0.20);
        }
        for (i, f) in self.list.iter().enumerate() {
            let y = d(TOP) + d(4) + i as i32 * d(ROW);
            if y >= h { break }
            let on = (1.0 - (self.slide - i as f32).abs()).clamp(0.0, 1.0);
            let a = self.fresh;
            let (ix, iy, s) = (d(20), y + d(5), d(32));
            match self.pics.get(&f.pic).and_then(|p| p.as_ref()) {
                Some(p) => cv.icon(p, ix, iy, s, !soft, |x, y| if soft { squircle(x, y, s as f32) } else { 1.0 }),
                None => {
                    shape(&mut cv, ix, iy, s, s, 9, k.accent, 0.20);
                    let (cx, cy) = ((ix + s / 2) as f32, (iy + s / 2) as f32);
                    match &f.act {
                        Do::Web(_) => lens(&mut cv, cx, cy, d(18) as f32, k.accent, 1.0),
                        q => { let c = if matches!(q, Do::Copy(_)) { "=".to_string() } else { f.name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default() }; cv.text(&c, ix + (s - Canvas::measure(&c, d(16), 600)) / 2, iy + d(4), d(16), 600, k.accent, 1.0, 0); }
                    }
                }
            }
            let tip = if on > 0.5 { match f.act { Do::Copy(_) => "copiar", _ => "abrir" } } else { "" };
            let room = w - d(66) - d(84);
            let s = fit(&f.name, d(14), 600, room);
            cv.text(&s, d(66), if f.sub.is_empty() { y + d(11) } else { y + d(3) }, d(14), 600, mix(k.text, 0xFFFFFF, on * 0.4), a, 0);
            if !f.sub.is_empty() { let s = fit(&f.sub, d(11), 400, room); cv.text(&s, d(66), y + d(22), d(11), 400, k.text, 0.6 * a, 0); }
            if !tip.is_empty() { cv.text(tip, w - d(22), y + d(12), d(12), 600, k.accent, on, 1); }
        }
        cv
    }
}
fn lens(cv: &mut Canvas, x: f32, y: f32, s: f32, c: u32, a: f32) {
    cv.glyph(x, y, s, c, a, |a, b| { let r = (a - 10.0).hypot(b - 10.0); (r < 7.6 && r > 5.2) || (a > 14.0 && b > 14.0 && (a - b).abs() < 1.9 && a < 21.5) })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e(n: &str) -> Entry { Entry { name: n.into(), low: plain(n), path: format!("C:\\x\\{n}") } }
    #[test]
    fn contas() {
        for (s, v) in [("2+2*3", "8"), ("(2+2)*3", "12"), ("10/4", "2,5"), ("200*10%", "20"), ("7%3", "1"), ("2^3^2", "512"), ("-3+1", "-2"), ("1,5 x 2", "3"), ("0,1+0,2", "0,3")] { assert_eq!(calc(s).map(number).as_deref(), Some(v), "{s}") }
        for s in ["2024", "1/0", "2+", "abc", "a-1", "", "(1+2"] { assert_eq!(calc(s), None, "{s}") }
    }
    #[test]
    fn acha() {
        let apps = [e("Música"), e("Google Chrome"), e("Visual Studio Code"), e("Bloco de Notas")];
        let files = [e("notas da prova.docx")];
        let go = |q: &str| search(q, &apps, &files, &[], &[], &HashMap::new()).into_iter().map(|f| f.name).collect::<Vec<_>>();
        assert_eq!(go("musica")[0], "Música");
        assert_eq!(go("chro")[0], "Google Chrome");
        assert_eq!(go("vsc")[0], "Visual Studio Code");
        assert_eq!(go("notas")[0], "Bloco de Notas");
        assert!(go("notas").contains(&"notas da prova.docx".to_string()));
        assert!(go("zzz")[0].starts_with("Pesquisar no Google"));
        assert!(go("").is_empty());
        let uses = HashMap::from([("C:\\x\\Bloco de Notas".to_string(), 3)]);
        assert_eq!(search("", &apps, &files, &[], &[], &uses)[0].name, "Bloco de Notas");
    }
    #[test]
    fn segue_o_item() {
        let f = |n: &str| Found { name: n.into(), sub: String::new(), pic: String::new(), act: Do::Run(n.into(), String::new()), score: 1 };
        let mut q = Finder::new(null_mut(), 96, RECT { left: 0, top: 0, right: 1366, bottom: 768 });
        q.show(vec![f("a"), f("b"), f("c")], false);
        q.step(1);
        q.show(vec![f("a"), f("x"), f("b"), f("c")], true);
        assert_eq!(q.list[q.sel].name, "b");
        q.show(vec![f("z")], true); // sumiu: não aponta para fora
        assert_eq!(q.sel, 0);
        q.show(vec![f("a"), f("b")], false);
        assert_eq!(q.sel, 0);
    }
    /// Apps e arquivos deste PC (só a contagem): cargo test quantos -- --nocapture --ignored
    #[test]
    #[ignore]
    fn quantos() {
        unsafe { windows_sys::Win32::System::Ole::OleInitialize(std::ptr::null()) };
        let t = std::time::Instant::now();
        let a = list_apps();
        println!("{} apps em {:?}", a.len(), t.elapsed());
        let t = std::time::Instant::now();
        let mut v = vec![];
        for id in [0xB4BFCC3A_DB2C_424C_B029_7FE99A87C641, 0xFDD39AD0_238F_46AF_ADB4_6C85480369C7, 0x374DE290_123F_4565_9164_39C4925E467B, 0x33E28130_4E1E_4676_835A_98395C3BC3BB] { if let Some(p) = folder(id) { walk(&p, 5, TURN.load(Ordering::Relaxed), &mut v) } }
        println!("{} arquivos em {:?}", v.len(), t.elapsed());
        let t = std::time::Instant::now();
        search("no", &a, &v, &[], &[], &HashMap::new());
        println!("busca em {:?}", t.elapsed());
        assert!(a.len() > 5);
        // amostra visual com nomes inventados
        for soft in [false, true] {
            let mut f = Finder::new(null_mut(), 96, RECT { left: 0, top: 0, right: 1366, bottom: 768 });
            f.insert("no");
            let apps = [e("Bloco de Notas"), e("Norte Jogo de Corrida")];
            f.show(search("no", &apps, &[e("notas da prova.docx"), e("nota fiscal da geladeira.pdf")], &[], &[], &HashMap::new()), false);
            for q in f.list.clone() { if q.sub == "App" { f.pics.insert(q.pic.clone(), crate::bar::shell_picture("C:\\Windows\\System32\\notepad.exe").map(Arc::new)); } }
            let k = Look { glass: soft, ..crate::config::Config::default().look() };
            for _ in 0..60 { f.paint(0.05, &k); }
            crate::canvas::dump(&f.paint(0.05, &k), &format!("mywin-busca{}", soft as u8));
        }
    }
}
