#![recursion_limit = "256"]
#![windows_subsystem = "windows"]
#![allow(clippy::too_many_arguments)]
mod ask;
mod photo;
mod shots;
mod topics;
mod feeds;
mod games;
mod update;
mod finder;
mod daily;
mod arrange;
mod pet;
mod rec;
mod anim; mod bar; mod canvas; mod clip; mod config; mod desktop; mod drop; mod font; mod media; mod notch; mod pix; mod ring; mod scene; mod smart; mod stats; mod sys; mod ui; mod weather; mod widgets;

use bar::{Bar, Hit, Icon, Preview};
use canvas::{bmi, dib, wide};
use config::Config;
use desktop::Monitor;
use scene::{Img, Scene};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use weather::Weather;
use notch::{Event, Hot, Notch};
use ui::{Act, Panel};
use widgets::{Data, Now, THEMES};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::System::Ole::OleInitialize;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::SystemServices::MK_SHIFT;
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const TICK: usize = 1;
const FRAME: usize = 2;
const PEEK: usize = 3;
const WM_ANIM: u32 = WM_APP + 7;
const WM_AUDIO: u32 = WM_APP + 8;
const WM_SHOTS: u32 = WM_APP + 12;
const TRAY: usize = 5;
const HOT: usize = 6;
const NOTCH: usize = 7;
const PET: usize = 8;
const WM_TRAY: u32 = WM_APP + 1;
const WM_WEATHER: u32 = WM_APP + 2;
const WM_STATS: u32 = WM_APP + 3;
const WM_CITY: u32 = WM_APP + 4;
const WM_MEDIA: u32 = WM_APP + 5;
const WM_FEED: u32 = WM_APP + 6;
const WM_PAGE: u32 = WM_APP + 9;
const WM_CMD: u32 = WM_APP + 10;
const WM_TEST: u32 = WM_APP + 11;
const WM_ICON: u32 = WM_APP + 13;
const WM_FIND: u32 = WM_APP + 15;
const WM_REC: u32 = WM_APP + 16;
const WM_ROOM: u32 = WM_APP + 17;
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

static STATS: Mutex<stats::Stats> = Mutex::new(stats::Stats { cpu: 0, ram: 0, gpu: None });
static STATS_ON: AtomicBool = AtomicBool::new(false);
static WEATHER: Mutex<Option<((f64, f64), Option<Weather>)>> = Mutex::new(None);
static PHOTOS: std::sync::Mutex<Vec<(String, std::sync::Arc<Vec<u32>>)>> = std::sync::Mutex::new(vec![]);
static HEADS: std::sync::Mutex<Option<(u8, Option<Vec<feeds::News>>)>> = std::sync::Mutex::new(None);
static RATES: std::sync::Mutex<Option<Vec<Option<feeds::Rate>>>> = std::sync::Mutex::new(None);
static CITY: Mutex<Option<Result<Option<(String, f64, f64)>, ()>>> = Mutex::new(None);

/// `old` guarda o quadro do tema anterior enquanto a fusão acontece.
struct Wall { hwnd: HWND, mon: Monitor, scale: i32, scene: Scene, frame: Img, covered: bool, old: Option<Vec<u32>>, fade: f32 }
/// (x, y) é o destino; (sx, sy) é onde o widget está sendo mostrado.
struct Widget { hwnd: HWND, kind: usize, x: i32, y: i32, u: i32, sx: f32, sy: f32, alpha: f32, cv: Option<canvas::Canvas>, prev: Option<Vec<u32>>, flip: f32 }

struct App {
    main: HWND, cfg: Config, mons: Vec<Monitor>, walls: Vec<Wall>, widgets: Vec<Widget>,
    t: f32, wall_t: f32, shell_at: u64, launch_at: u64, newborn: Option<(isize, u32, u64)>, start_wait: bool, news: bool, note_app: String, by_note: bool, running_fps: u32, on_battery: bool, last_min: u16,
    weather: Option<Weather>, weather_in: u32, heads: Option<Vec<feeds::News>>, heads_from: usize, perf: Vec<(f64, f32)>, photos: HashMap<String, std::sync::Arc<Vec<u32>>>, asked: Vec<String>, known: Vec<isize>, news_in: u32, rates: Vec<Option<feeds::Rate>>, money_in: u32, task_from: usize, games: Option<Vec<games::Game>>, games_from: usize, games_in: u32, /* nome do jogo clicado e segundos restantes do aviso */ going: (String, u32), whover: Option<(HWND, widgets::Spot)>, stats: stats::Stats,
    drag: Option<(usize, i32, i32, bool)>, ask: Option<ask::Ask>, retry: bool,
    seating: Vec<bar::Item>, rings: Vec<ring::Ring>, outlined: HWND, tray_step: u32, tray_again: bool, tray_from: HWND, animating: bool, last: f64, fresh_run: bool, audio: Option<std::sync::mpsc::Sender<bool>>, look: widgets::Look, look_from: widgets::Look, look_t: f32, shown: [f32; 3], seats: Vec<(usize, f32, f32)>,
    preview: Option<Preview>, wait: u32, press: Option<(Hit, i32, bool)>, hold: Option<(isize, u64)>,
    notes: Vec<media::Note>, notes_seen: Option<u32>, mix: Vec<sys::Chan>, clips: Vec<clip::Clip>, daily: daily::Daily, /* aparelhos já avisados de bateria baixa */ low: Vec<String>, power_in: u32, shots: Vec<shots::Shot>, shot_at: u64, announced: String, copied_at: u64, noted_at: u64, open_app: String, used: bool, nticks: u32,
    job: Option<arrange::Job>, pet: Option<pet::Pet>, pet_at: f64, finder: Option<finder::Finder>, /* atalho em uso: 1 Alt+Espaço, 2 Ctrl+Alt+Espaço */ keys: u8, /* modo jogo: ligado, janela conferida, conferências seguidas sem jogo, avisos segurados */ gaming: bool, beats: u32, wx_beat: u32, slide_to: Option<(i32, i32)>, wx_h: f32, front: (isize, bool), idle: u32, missed: u32, outs: Vec<sys::Out>, fresh: Option<String>, update_in: u32,
    pin_time: Option<std::time::SystemTime>, notch: Option<Notch>, media: Option<media::Media>, player: std::sync::mpsc::Sender<media::Cmd>, probe: u32,
    gaps: Vec<HWND>, bar: Option<Bar>, panel: Option<Panel>, icons: HashMap<String, Icon>,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

/// Executa com o estado, se ele não estiver em uso (o Windows reentra no wndproc).
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

fn hinst() -> HINSTANCE { unsafe { GetModuleHandleW(null()) } }

fn register(name: &str, f: WNDPROC) {
    let n = wide(name);
    unsafe {
        let mut c: WNDCLASSW = std::mem::zeroed();
        c.lpfnWndProc = f;
        c.hInstance = hinst();
        c.lpszClassName = n.as_ptr();
        c.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        c.hbrBackground = (COLOR_BTNFACE + 1) as usize as HBRUSH;
        RegisterClassW(&c);
    }
}

/// Nome curto do app em primeiro plano.
fn front_app() -> String {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
    std::path::Path::new(&bar::exe_of(pid)).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default()
}
fn unix() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn now() -> Now {
    let t = unsafe { let mut t = std::mem::zeroed(); GetLocalTime(&mut t); t };
    Now { hour: t.wHour, min: t.wMinute, day: t.wDay, month: t.wMonth, dow: t.wDayOfWeek }
}

/// Tamanho do "pixel" da cena: mantém a arte com cerca de 256 linhas em qualquer resolução.
fn art_scale(h: i32) -> i32 { ((h as f32 / 256.0).round() as i32).max(1) }

impl App {

    fn build(&mut self) {
        self.teardown();
        self.mons = desktop::monitors();
        self.retry = false;
        self.wall_t = anim::flag(self.cfg.wallpaper);
        if self.cfg.wallpaper { self.build_walls() }
        self.build_bar();
        self.build_gaps();
        self.mons = desktop::monitors(); // a barra pode ter mudado a área útil
        self.build_widgets();
        self.build_rings();
        self.build_notch();
        self.update_cover();
        self.refresh();
        self.sync_timer(true);
    }

    fn teardown(&mut self) {
        bar::settle();
        unsafe {
            for w in self.walls.drain(..) { if IsWindow(w.hwnd) != 0 { DestroyWindow(w.hwnd); } }
            self.seats = self.widgets.iter().map(|w| (w.kind, w.sx, w.sy)).collect();
            for w in self.widgets.drain(..) { if IsWindow(w.hwnd) != 0 { DestroyWindow(w.hwnd); } }
            for r in self.rings.drain(..) { DestroyWindow(r.hwnd); }
            if let Some(n) = self.notch.take() { DestroyWindow(n.hwnd); }
            if !self.outlined.is_null() { ring::outline(self.outlined, None); self.outlined = null_mut() }
            if let Some(mut p) = self.preview.take() { p.close() }
            for g in self.gaps.drain(..) { bar::reserve(g, std::mem::zeroed(), 0, 0); DestroyWindow(g); }
            if let Some(mut b) = self.bar.take() { self.seating = std::mem::take(&mut b.items); bar::reserve(b.hwnd, b.rc, 0, 0); DestroyWindow(b.tip); DestroyWindow(b.isle); DestroyWindow(b.hwnd); }
        }
        self.drag = None;
    }

    fn build_walls(&mut self) {
        let Some((parent, above)) = desktop::host() else { self.retry = true; return };
        let cls = wide("MyWinWall");
        for m in &self.mons {
            let r = m.rc;
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let mut p = POINT { x: r.left, y: r.top };
            let hwnd = unsafe {
                MapWindowPoints(null_mut(), parent, &mut p, 1);
                CreateWindowExW(WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, cls.as_ptr(), null(), WS_CHILD,
                    p.x, p.y, w, h, parent, null_mut(), hinst(), null())
            };
            if hwnd.is_null() { self.retry = true; continue }
            unsafe {
                SetLayeredWindowAttributes(hwnd, 0, (self.wall_t * 255.0) as u8, LWA_ALPHA);
                SetWindowPos(hwnd, above, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
            let s = art_scale(h);
            let (sw, sh) = ((w + s - 1) / s, (h + s - 1) / s);
            let scene = Scene::new(self.cfg.theme, sw, sh);
            let mut frame = Img::new(sw, sh);
            scene.render(self.t, &mut frame);
            self.walls.push(Wall { hwnd, mon: *m, scale: s, scene, frame, covered: false, old: None, fade: 1.0 });
        }
    }

    fn build_widgets(&mut self) {
        let Some(m) = self.mons.iter().find(|m| m.primary).or(self.mons.first()).copied() else { return };
        let cls = wide("MyWinWidget");
        // o dono é o Progman: assim os widgets continuam visíveis com Win+D
        let owner = desktop::progman();
        // áreas já ocupadas, para o posicionamento automático nunca empilhar um widget sobre outro
        let mut taken: Vec<RECT> = vec![];
        let place = |cfg: &Config, mons: &[Monitor], kind: usize| {
            let mon = cfg.pos[kind].and_then(|(x, y)| mons.iter().find(|q| x < q.rc.right - 20 && x > q.rc.left - 200 && y < q.rc.bottom - 20 && y >= q.rc.top - 20)).copied();
            let q = mon.unwrap_or(m);
            // widgets com texto corrido não cabem no tamanho mini
            let u = ((if matches!(kind, 1 | 3 | 5) { cfg.size.max(2) } else { cfg.size } as f32 * q.dpi as f32 / 96.0).round() as i32).max(1);
            let (w, h) = widgets::dims(kind);
            (mon.and(cfg.pos[kind]), u, w * u, h * u)
        };
        // quem vem de uma versão antiga tem o clima baixinho: monta assim e depois abre espaço para a previsão
        let grow = !self.cfg.tall_wx;
        self.cfg.tall_wx = true;
        self.wx_h = widgets::WX[if grow { 0 } else { !self.cfg.wx_simple as usize }] as f32;
        widgets::WX_H.store(self.wx_h as i32, Ordering::Relaxed);
        for kind in 0..widgets::COUNT {
            if let (true, (Some((x, y)), _, w, h)) = (self.cfg.widgets[kind], place(&self.cfg, &self.mons, kind)) { taken.push(RECT { left: x, top: y, right: x + w, bottom: y + h }) }
        }
        for kind in 0..widgets::COUNT {
            if !self.cfg.widgets[kind] { continue }
            let (pos, u, w, h) = place(&self.cfg, &self.mons, kind);
            let (x, y) = pos.unwrap_or_else(|| {
                let (mut x, mut y) = (m.work.right - w - 24, m.work.top + 24);
                while let Some(r) = taken.iter().find(|r| x < r.right && x + w > r.left && y < r.bottom && y + h > r.top) {
                    y = r.bottom + 12;
                    if y + h > m.work.bottom { y = m.work.top + 24; x -= w + 12; if x < m.work.left { break } }
                }
                taken.push(RECT { left: x, top: y, right: x + w, bottom: y + h });
                (x, y)
            });
            let hwnd = unsafe {
                CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, cls.as_ptr(), null(), WS_POPUP, x, y, w, h, owner, null_mut(), hinst(), null())
            };
            if hwnd.is_null() { self.retry = true; continue }
            // reaproveita a posição anterior para deslizar até a nova; sem ela, surge de baixo
            let from = self.seats.iter().find(|s| s.0 == kind).map(|s| (s.1, s.2));
            let (sx, sy) = from.unwrap_or((x as f32, y as f32 + 26.0));
            self.widgets.push(Widget { hwnd, kind, x, y, u, sx, sy, alpha: if from.is_some() { 1.0 } else { 0.0 }, cv: None, prev: None, flip: 1.0 });
            self.draw_widget(self.widgets.len() - 1);
            unsafe { SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
        }
        if grow { self.set_wx(false) }
        self.kick();
    }

    /// Troca o clima entre simples e completo; os widgets de baixo dão espaço ou voltam para perto.
    fn set_wx(&mut self, simple: bool) {
        self.cfg.wx_simple = simple;
        if let Some(i) = self.widgets.iter().position(|w| w.kind == 1) {
            let (x, y, u) = (self.widgets[i].x, self.widgets[i].y, self.widgets[i].u);
            let [low, tall] = widgets::WX.map(|h| h * u);
            let floor = self.mons.iter().find(|q| x >= q.rc.left - 200 && x < q.rc.right && y >= q.rc.top - 20 && y < q.rc.bottom).map_or(i32::MAX, |q| q.work.bottom);
            let wide = widgets::W * u;
            // (índice, x, y, largura, altura) de quem está abaixo, de cima para baixo
            let mut rest: Vec<(usize, i32, i32, i32, i32)> = self.widgets.iter().enumerate().filter(|(j, w)| *j != i && w.y >= y + low / 2 && w.y < floor).map(|(j, w)| { let g = widgets::dims(w.kind); (j, w.x, w.y, g.0 * w.u, g.1 * w.u) }).collect();
            rest.sort_by_key(|q| q.2);
            let mut to: Vec<(usize, i32)> = vec![];
            if simple {
                // sobe só quem estava encostado embaixo dele, em fila
                let mut end = y + tall;
                for (j, a, b, c, e) in rest { if a < x + wide && a + c > x && (0..=16).contains(&(b - end)) { to.push((j, b - (tall - low))); end = b + e } }
            } else {
                let y1 = y.min(floor.saturating_sub(tall + 12));
                to.push((i, y1));
                let mut set = vec![(x, y1, wide, tall)];
                for (j, a, b0, c, e) in rest {
                    let mut b = b0;
                    while let Some(s) = set.iter().find(|s| a < s.0 + s.2 && a + c > s.0 && b < s.1 + s.3 && b + e > s.1) { b = s.1 + s.3 + 12 }
                    if b + e > floor { b = b0 } // sem espaço embaixo: melhor cobrir um pouco do que sumir da tela
                    to.push((j, b));
                    set.push((a, b, c, e));
                }
            }
            for (j, b) in to { let w = &mut self.widgets[j]; if w.y != b { w.y = b; if self.cfg.pos[w.kind].is_some() { self.cfg.pos[w.kind] = Some((w.x, b)) } } }
        }
        self.cfg.save();
        self.kick()
    }

    /// Redesenha um tipo de widget; relógio e clima fazem fusão com o conteúdo anterior.
    fn draw_kind(&mut self, kind: usize) {
        for i in 0..self.widgets.len() {
            if self.widgets[i].kind != kind { continue }
            if kind != 2 && self.cfg.anim { let w = &mut self.widgets[i]; w.prev = w.cv.take().map(|c| c.px); w.flip = 0.0; self.kick() }
            self.draw_widget(i)
        }
    }

    fn draw_widget(&mut self, i: usize) {
        let w = &self.widgets[i];
        let st = stats::Stats { cpu: self.shown[0].round() as i32, ram: self.shown[1].round() as i32, gpu: self.stats.gpu.map(|_| self.shown[2].round() as i32) };
        let d = Data { t: self.t, news: self.heads.as_deref(), from: self.heads_from, photos: &self.photos, topic: self.cfg.topic as usize, unix: unix(), rates: &self.rates, coins: self.cfg.coins, tasks: &self.cfg.tasks, task_from: self.task_from, games: self.games.as_deref(), games_from: self.games_from, going: &self.going.0, hover: self.whover.filter(|q| q.0 == w.hwnd).map(|q| q.1), now: now(), weather: self.weather.as_ref(), city: &self.cfg.city, stats: st, daily: &self.daily, reminders: &self.cfg.reminders, stickies: &self.cfg.stickies, pc: battery().map(|b| b.0) };
        let (px, py) = (w.sx.round() as i32, w.sy.round() as i32);
        let (gw, gh) = widgets::dims(w.kind);
        let (cx, cy) = (px + gw * w.u / 2, py + gh * w.u / 2);
        let bd = self.wall_at(cx, cy).map(|q| (&q.frame, (px - q.mon.rc.left) as f32, (py - q.mon.rc.top) as f32, q.scale as f32));
        let cv = widgets::render(w.kind, w.u, &self.look, &d, bd);
        self.widgets[i].cv = Some(cv);
        self.show_widget(i);
    }

    /// Mostra o que já está desenhado, com posição, opacidade e fusão atuais.
    fn show_widget(&self, i: usize) {
        let w = &self.widgets[i];
        let Some(cv) = &w.cv else { return };
        let (x, y) = (w.sx.round() as i32, w.sy.round() as i32);
        match &w.prev {
            Some(p) if w.flip < 1.0 && p.len() == cv.px.len() => {
                let t = (w.flip * 256.0) as u32;
                let ch = |a: u32, b: u32, s: u32| (((a >> s & 255) * (256 - t) + (b >> s & 255) * t) >> 8) << s;
                let px = p.iter().zip(&cv.px).map(|(&a, &b)| if a == b { a } else { ch(a, b, 24) | ch(a, b, 16) | ch(a, b, 8) | ch(a, b, 0) }).collect();
                canvas::Canvas { w: cv.w, h: cv.h, px }.present(w.hwnd, x, y, w.alpha)
            }
            _ => cv.present(w.hwnd, x, y, w.alpha),
        }
    }

    /// Liga o motor de animação; ele se desliga sozinho quando tudo para.
    fn kick(&mut self) {
        if self.animating { return }
        self.animating = true;
        self.last = anim::clock();
        self.fresh_run = true;
        anim::live(true);
    }

    /// Mede cada quadro das animações; WM_TEST 10 grava o resumo na pasta temporária.
    fn animate(&mut self) {
        let t0 = anim::clock();
        let was = self.notch.as_ref().is_some_and(|n| n.moving);
        self.animate_all();
        if was && cfg!(feature = "dev") { let t1 = anim::clock(); self.perf.push((if std::mem::take(&mut self.fresh_run) { -1.0 } else { t0 }, (t1 - t0) as f32 * 1000.0)); if self.perf.len() > 4000 { self.perf.clear() } }
    }
    fn perf_dump(&mut self) {
        let v = std::mem::take(&mut self.perf);
        let q = |mut x: Vec<f32>| { x.sort_by(f32::total_cmp); let n = x.len().max(1); let g = |p: usize| x.get((n * p / 100).min(n - 1)).copied().unwrap_or(0.0); format!("meio {:.1} p90 {:.1} p99 {:.1} pior {:.1} ms", g(50), g(90), g(99), x.last().copied().unwrap_or(0.0)) };
        let gaps: Vec<f32> = v.windows(2).filter(|w| w[0].0 > 0.0 && w[1].0 > 0.0).map(|w| ((w[1].0 - w[0].0) * 1000.0) as f32).filter(|g| *g < 250.0).collect();
        let s = format!("{} quadros | trabalho: {} | intervalo: {}\n", v.len(), q(v.iter().map(|x| x.1).collect()), q(gaps));
        let _ = std::fs::write(std::env::temp_dir().join("mywin-perf.txt"), s);
    }

    fn animate_all(&mut self) {
        let t = anim::clock();
        let dt = ((t - self.last) as f32).clamp(0.001, 0.034); // depois de um tranco, continua de onde estava em vez de pular
        self.last = t;
        let mut mv = false;
        if let Some((x, y)) = self.slide_to.take() { self.slide(x, y) }
        // cores do tema
        let recolor = self.look_t < 1.0;
        if recolor {
            self.look_t = if self.cfg.anim { (self.look_t + dt / 0.45).min(1.0) } else { 1.0 };
            let k = self.look_t * self.look_t * (3.0 - 2.0 * self.look_t);
            self.look = widgets::Look::blend(&self.look_from, &self.cfg.look(), k);
            mv |= self.look_t < 1.0;
        }
        // fusão do wallpaper
        for w in &mut self.walls {
            if w.old.is_none() { continue }
            w.fade = if self.cfg.anim { (w.fade + dt / 0.6).min(1.0) } else { 1.0 };
            if w.fade >= 1.0 { w.old = None } else { mv = true }
            if !w.covered { unsafe { let dc = GetDC(w.hwnd); Self::draw_wall(w, dc); ReleaseDC(w.hwnd, dc); } }
        }
        // wallpaper aparecendo ou sumindo
        let goal = anim::flag(self.cfg.wallpaper);
        if self.wall_t != goal {
            if self.cfg.anim { mv |= anim::ease(&mut self.wall_t, goal, dt, 6.0, 0.01) } else { self.wall_t = goal }
            for w in &self.walls { unsafe { SetLayeredWindowAttributes(w.hwnd, 0, (self.wall_t * 255.0) as u8, LWA_ALPHA) }; }
            if self.wall_t == 0.0 { for w in self.walls.drain(..) { unsafe { DestroyWindow(w.hwnd) }; } }
            if self.cfg.glass && self.wall_t == goal { for i in 0..self.widgets.len() { self.draw_widget(i) } }
        }
        // widgets
        let to = [self.stats.cpu as f32, self.stats.ram as f32, self.stats.gpu.unwrap_or(0) as f32];
        let before = self.shown.map(|v| v.round());
        for i in 0..3 { mv |= anim::ease(&mut self.shown[i], to[i], dt, 5.0, 0.4) }
        let count = before != self.shown.map(|v| v.round());
        // clima abrindo ou fechando
        let goal = widgets::WX[!self.cfg.wx_simple as usize] as f32;
        let mut wx = false;
        if self.wx_h != goal {
            if self.cfg.anim { mv |= anim::ease(&mut self.wx_h, goal, dt, 11.0, 0.3) } else { self.wx_h = goal }
            let h = self.wx_h.round() as i32;
            wx = widgets::WX_H.swap(h, Ordering::Relaxed) != h;
        }
        for i in 0..self.widgets.len() {
            let w = &mut self.widgets[i];
            // o passo que chega ao destino também precisa ser mostrado
            let w_moving = w.sx != w.x as f32 || w.sy != w.y as f32;
            let dirty = w.sx != w.x as f32 || w.sy != w.y as f32 || w.alpha < 1.0 || w.flip < 1.0;
            let moved = anim::ease(&mut w.sx, w.x as f32, dt, 20.0, 0.4) | anim::ease(&mut w.sy, w.y as f32, dt, 20.0, 0.4);
            let faded = anim::ease(&mut w.alpha, 1.0, dt, 9.0, 0.01) | anim::ease(&mut w.flip, 1.0, dt, 9.0, 0.01);
            if !faded { w.prev = None }
            mv |= moved | faded;
            if recolor || (wx && self.widgets[i].kind == 1) || (count && self.widgets[i].kind == 2) || ((moved || dirty) && self.cfg.glass && w_moving) { self.draw_widget(i) } else if moved || faded || dirty { self.show_widget(i) }
        }
        for i in 0..self.rings.len() {
            let (on, a) = (self.rings[i].on, self.rings[i].a);
            let to = anim::flag(on);
            if a == to && !(recolor && on) { continue }
            if a == 0.0 { unsafe { ShowWindow(self.rings[i].hwnd, SW_SHOWNA); SetWindowPos(self.rings[i].hwnd, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) }; }
            mv |= anim::ease(&mut self.rings[i].a, to, dt, 11.0, 0.01);
            self.paint_ring(i);
            if self.rings[i].a == 0.0 { unsafe { ShowWindow(self.rings[i].hwnd, SW_HIDE) }; }
        }
        // notch
        if self.notch.as_ref().is_some_and(|n| n.moving) || (recolor && self.notch.is_some()) { self.draw_notch(dt); mv |= self.notch.as_ref().is_some_and(|n| n.moving) }
        // lançador
        if self.finder.as_ref().is_some_and(|f| f.moving) || (recolor && self.finder.is_some()) {
            let k = self.look;
            if let Some(f) = &mut self.finder { f.draw(dt, &k); mv |= f.moving; if f.gone() { let h = f.hwnd; self.finder = None; finder::forget(); unsafe { DestroyWindow(h) }; } }
        }
        // caixa de pergunta
        if self.ask.as_ref().is_some_and(|q| q.moving) { mv |= self.draw_ask(dt) }
        // barra e miniaturas
        if self.bar.as_ref().is_some_and(|b| b.moving) || recolor { self.draw_bar_dt(dt); mv |= self.bar.as_ref().is_some_and(|b| b.moving) }
        if let Some(b) = &self.bar { if b.hide && b.slide >= 1.0 { b.show(false, &self.cfg) } }
        if let Some(p) = self.preview.as_mut() { mv |= p.step(dt) }
        if self.panel.as_ref().is_some_and(|p| p.moving) || recolor { self.paint_panel_dt(dt); mv |= self.panel.as_ref().is_some_and(|p| p.moving) }
        if !mv { self.animating = false; anim::live(false); }
    }

    fn draw_ask(&mut self, dt: f32) -> bool {
        let k = self.look;
        let Some(q) = &mut self.ask else { return false };
        q.draw(dt, &k);
        if q.gone() { let h = q.hwnd; self.ask = None; unsafe { DestroyWindow(h) }; return false }
        q.moving
    }

    /// Começa a transição de cores a partir do que está na tela.
    fn fade_look(&mut self) { self.look_from = self.look; self.look_t = 0.0; self.kick() }

    fn wall_at(&self, x: i32, y: i32) -> Option<&Wall> {
        self.walls.iter().find(|q| { let r = q.mon.rc; x >= r.left && x < r.right && y >= r.top && y < r.bottom })
    }

    fn draw_wall(w: &Wall, dc: HDC) {
        let info = bmi(w.frame.w, w.frame.h);
        let mixed: Vec<u32>;
        let px = match &w.old {
            Some(o) if w.fade < 1.0 => {
                let t = (w.fade * w.fade * (3.0 - 2.0 * w.fade) * 256.0) as u32;
                // mistura dois canais por vez
                mixed = o.iter().zip(&w.frame.px).map(|(&a, &b)| {
                    let rb = ((a & 0xFF00FF) * (256 - t) + (b & 0xFF00FF) * t) >> 8 & 0xFF00FF;
                    let g = ((a & 0x00FF00) * (256 - t) + (b & 0x00FF00) * t) >> 8 & 0x00FF00;
                    rb | g
                }).collect();
                &mixed
            }
            _ => &w.frame.px,
        };
        unsafe {
            SetStretchBltMode(dc, COLORONCOLOR);
            StretchDIBits(dc, 0, 0, w.frame.w * w.scale, w.frame.h * w.scale, 0, 0, w.frame.w, w.frame.h,
                px.as_ptr() as _, &info, DIB_RGB_COLORS, SRCCOPY);
        }
    }

    /// Redesenha tudo que depende da aparência.
    fn refresh(&mut self) {
        for w in &self.walls { unsafe { let dc = GetDC(w.hwnd); Self::draw_wall(w, dc); ReleaseDC(w.hwnd, dc); } }
        for i in 0..self.widgets.len() { self.draw_widget(i) }
        self.draw_bar();
        self.paint_panel();
    }

    fn build_rings(&mut self) {
        if self.cfg.ring == 0 || self.cfg.gap == 0 { return }
        for (i, m) in self.mons.iter().enumerate() {
            let h = unsafe { CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, wide("MyWinTip").as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, desktop::progman(), null_mut(), hinst(), null()) };
            if h.is_null() { continue }
            // fica no nível do desktop: só aparece na folga em volta da janela maximizada
            unsafe { SetWindowPos(h, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
            self.rings.push(ring::Ring::new(h, m.work, i));
        }
    }

    fn paint_ring(&mut self, i: usize) {
        let k = self.look;
        let c = [k.accent, k.border, k.text][self.cfg.ring_color as usize];
        let m = self.mons.get(self.rings[i].mon).map_or(96, |m| m.dpi) as i32;
        let t = (self.cfg.ring.min(self.cfg.gap) * m / 96).max(1);
        let r = if k.glass { k.radius * m / 96 } else { 0 };
        self.rings[i].paint(t, c, r);
    }

    /// Contorno do Windows 11 na janela ativa.
    fn update_outline(&mut self) {
        let h = if self.cfg.outline { unsafe { GetForegroundWindow() } } else { null_mut() };
        if h != self.outlined && !self.outlined.is_null() { ring::outline(self.outlined, None); }
        self.outlined = h;
        if !h.is_null() { let k = self.look; ring::outline(h, Some([k.accent, k.border, k.text][self.cfg.ring_color as usize])); }
    }

    /// Margem das janelas maximizadas: reserva uma faixa em cada borda de cada monitor.
    /// Acompanha o que é fixado ou desafixado na barra do Windows.
    fn sync_pins(&mut self) {
        if !self.cfg.bar || self.cfg.pins.is_none() { return }
        let dir = bar::pin_dir();
        let t = std::fs::metadata(&dir).and_then(|m| m.modified()).ok();
        if t == self.pin_time { return }
        self.pin_time = t;
        let have = bar::import_pins();
        if have.is_empty() { return }
        let Some(pins) = self.cfg.pins.as_mut() else { return };
        let before = pins.len();
        pins.retain(|p| !std::path::Path::new(&p.path).starts_with(&dir) || std::path::Path::new(&p.path).exists());
        let mut changed = pins.len() != before;
        for p in &have {
            if self.cfg.seen.contains(&p.path) { continue }
            changed = true;
            if !pins.iter().any(|q| q.path == p.path || (!p.exe.is_empty() && q.exe.eq_ignore_ascii_case(&p.exe))) { pins.push(p.clone()) }
        }
        self.cfg.seen = have.into_iter().map(|p| p.path).collect();
        if changed { self.cfg.save(); self.update_bar(true); self.paint_panel() }
    }

    // ------------------------------------------------------------- notch
    fn build_notch(&mut self) {
        media::ON.store(self.cfg.notch, Ordering::Relaxed);
        if !self.cfg.notch { return }
        let Some(m) = self.mons.iter().find(|m| m.primary).copied() else { return };
        let h = unsafe { CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, wide("MyWinNotch").as_ptr(), null(), WS_POPUP, m.rc.left, m.rc.top, 10, 10, null_mut(), null_mut(), hinst(), null()) };
        if h.is_null() { return }
        let mut n = Notch::new(h, m.rc, m.dpi);
        n.level = sys::volume();
        n.power = battery();
        n.live = self.media.as_ref().is_some_and(|m| m.playing);
        self.notch = Some(n);
        let _ = self.player.send(media::Cmd::Wake);
        self.draw_notch(0.0);
        unsafe { ShowWindow(h, SW_SHOWNA) };
        drop::register(h);
        clip::listen(self.main, self.cfg.clip);
        self.wake_notch();
    }

    fn draw_notch(&mut self, dt: f32) {
        let Some(mut n) = self.notch.take() else { return };
        let city = self.weather.as_ref().map(|w| format!("{}°C agora em {}", w.temp, self.cfg.city));
        n.setup(&self.cfg);
        let mut icons = std::mem::take(&mut self.icons);
        n.draw(dt, &self.look, &notch::View { now: &now(), media: self.media.as_ref(), city, notes: &self.notes, news: self.news && !self.notes.is_empty(), mix: &self.mix, outs: &self.outs, fresh: self.fresh.is_some(), clips: &self.clips, clip_on: self.cfg.clip, shots: &self.shots,
            shelf: &self.cfg.shelf, reminders: &self.cfg.reminders, unix: unix(), icons: self.cfg.bar_icons }, &mut icons);
        self.icons = icons;
        self.notch = Some(n);
    }

    /// Algo mudou: anima e mantém o relógio da notch enquanto ela estiver em uso.
    fn wake_notch(&mut self) {
        if let Some(n) = &mut self.notch { n.moving = true; unsafe { SetTimer(self.main, NOTCH, 100, None) }; self.kick() }
    }

    fn notch_event(&mut self, e: Event) {
        if self.gaming && !matches!(e, Event::Volume | Event::Power | Event::Remind | Event::Video) { return }
        if (matches!(e, Event::Note | Event::Shot) && !self.cfg.notch_notes) || (e == Event::Track && !self.cfg.notch_music) { return self.wake_notch() }
        let Some(n) = &mut self.notch else { return };
        n.event = Some((e, unsafe { GetTickCount64() } + match e { Event::Track => 3500, Event::Note | Event::Shot => 5000, Event::Remind | Event::Update => 12000, Event::Video => 7000, _ => 2200 }));
        self.wake_notch();
    }

    fn notch_tick(&mut self) {
        let Some(n) = &mut self.notch else { unsafe { KillTimer(self.main, NOTCH) }; return };
        let mut p = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut p) };
        let over = !n.hidden && n.over(p.x, p.y);
        (n.inside, n.outside) = if over { (n.inside + 1, 0) } else { (0, n.outside + 1) };
        let was = (n.big, n.event.is_some());
        // pequena espera dos dois lados, para não abrir nem fechar sem querer
        if n.inside >= 2 { n.big = true } else if n.outside >= 4 && n.drag.is_none() && n.hold < unsafe { GetTickCount64() } { n.big = false; n.hover = None }
        if n.event.is_some_and(|e| e.1 < unsafe { GetTickCount64() }) { n.event = None }
        let fresh = n.big && !was.0;
        let (ev, tab, closed) = (n.event.map(|e| e.0), n.tab, was.0 && !n.big);
        if fresh {
            self.used = false;
            self.open_app = front_app();
            if self.cfg.smart {
                let t = unix();
                let ago = |x: u64| (x > 0).then(|| t.saturating_sub(x));
                let pick = smart::pick(&self.cfg.habits, &smart::Now {
                    app: self.open_app.clone(), playing: self.media.as_ref().is_some_and(|m| m.playing), copied: ago(self.copied_at), shot: ago(self.shot_at), noted: ago(self.noted_at), from: self.note_app.clone(),
                    event: ev.map(|e| match e { Event::Note => 1, Event::Remind => 5, Event::Shot => 4, Event::Video => notch::FILES, _ => 0 }),
                    remind: self.cfg.reminders.first().map(|r| r.0.saturating_sub(t)),
                    count: [1, self.notes.len(), 1, self.cfg.shelf.len(), self.clips.len() + self.shots.len(), self.cfg.reminders.len()],
                });
                self.by_note = pick == 1 && self.noted_at > 0;
                if let Some(n) = &mut self.notch { n.jump(pick) }
            }
        }
        if closed {
            if tab == 1 { self.noted_at = 0; if self.by_note && self.used { smart::judge(&mut self.cfg.habits, &self.note_app, true) } }
            self.by_note = false;
            // só aprende quando a pessoa usou alguma coisa
            if self.used && self.cfg.smart { smart::learn(&mut self.cfg.habits, &self.open_app, tab); self.cfg.save() }
        }
        let Some(n) = &mut self.notch else { return };
        self.nticks = self.nticks.wrapping_add(1);
        let ask = if n.big && n.tab == 2 && n.drag.is_none() && (fresh || self.nticks % 10 == 0) { Some(true) } else { fresh.then_some(false) };
        if n.big && n.tab == 1 { self.news = false }
        if let (Some(m), Some(t)) = (ask, &self.audio) { let _ = t.send(m); }
        let alive = n.big || n.pill() || over;
        n.pulse();
        if (n.big, n.event.is_some()) != was || alive { n.moving = true; self.kick() }
        else if n.outside > 8 { unsafe { KillTimer(self.main, NOTCH) }; }
    }

    fn ask_audio(&self, mix: bool) { if let Some(t) = &self.audio { let _ = t.send(mix); } }
    /// Pede o volume; a resposta chega em audio_in, que avisa se ele mudou.
    fn check_volume(&mut self) { self.ask_audio(false) }
    fn audio_in(&mut self) {
        let Some((v, mix)) = AUDIO.lock().unwrap().take() else { return };
        if let Some(o) = OUTS.lock().unwrap().take() { if o != self.outs { self.outs = o; self.wake_notch() } }
        let Some(n) = &mut self.notch else { return };
        if let Some(m) = mix { if !matches!(n.drag, Some(Hot::Chan(_))) && m != self.mix { self.mix = m; n.moving = true; self.kick() } }
        let Some(n) = &mut self.notch else { return };
        if v == n.level || v.is_none() || n.drag == Some(Hot::Vol) { return }
        let first = n.level.is_none();
        n.level = v;
        if n.big || first { self.wake_notch() } else { self.notch_event(Event::Volume) }
        if let Some(b) = &mut self.bar { b.vol = v }
        self.draw_bar();
    }

    /// Uma vez por segundo: tela cheia, energia, volume e andamento da música.
    fn tick_notch(&mut self) {
        let Some(n) = &mut self.notch else { return };
        let full = bar::fullscreen(n.hwnd);
        let (hid, bat) = (n.hidden, battery());
        let old = n.power;
        n.hidden = full;
        n.power = bat;
        if !full { unsafe { SetWindowPos(n.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) }; }
        let slim = !n.big && !n.pill() && n.live;
        if full != hid || slim { self.wake_notch() }
        if let (Some((p, ac)), Some((q, bc))) = (bat, old) { if ac != bc || (!ac && p <= 20 && q > 20) { self.notch_event(Event::Power) } }
        self.check_volume();
        // lembretes: em tela cheia, esperam ela terminar
        if !full {
            let t = unix();
            if let Some(i) = self.cfg.reminders.iter().position(|r| r.0 <= t) {
                let (_, s) = self.cfg.reminders.remove(i);
                self.cfg.save();
                self.draw_kind(7);
                if let Some(n) = &mut self.notch { n.msg = (s, String::new()) }
                unsafe { MessageBeep(MB_ICONASTERISK) };
                self.notch_event(Event::Remind);
            }
        }
    }

    fn shelf_at(&self, x: i32, y: i32) -> bool { self.notch.as_ref().is_some_and(|n| !n.hidden && n.over(x, y)) }
    fn set_tab(&mut self, t: usize) {
        if t == 1 { self.news = false }
        // abriu nos avisos e a pessoa saiu: não era isso que ela queria
        else if self.by_note { self.by_note = false; self.noted_at = 0; smart::judge(&mut self.cfg.habits, &self.note_app, false); self.cfg.save() }
        if t == 2 { self.ask_audio(true) }
        if let Some(n) = &mut self.notch { n.go(t) }
        self.wake_notch();
    }
    /// Remove um item da aba aberta.
    fn notch_del(&mut self, i: usize) {
        let Some(t) = self.notch.as_ref().map(|n| n.tab) else { return };
        match t {
            1 if i < self.notes.len() => { let n = self.notes.remove(i); let _ = self.player.send(media::Cmd::Dismiss(n.id)); }
            3 if i < self.cfg.shelf.len() => { self.cfg.shelf.remove(i); self.cfg.save() }
            4 if i < self.clips.len() => { self.clips.remove(i); self.save_pins() }
            5 if i < self.cfg.reminders.len() => { self.cfg.reminders.remove(i); self.cfg.save(); self.draw_kind(7) }
            _ => {}
        }
        self.wake_notch();
    }
    fn set_clip(&mut self, on: bool) {
        self.cfg.clip = on;
        self.clips = self.cfg.pinned.iter().map(|s| clip::Clip::text(s.clone(), true, 0)).collect();
        clip::listen(self.main, on);
        if on { if let Some(s) = clip::read(self.main) { clip::add(&mut self.clips, clip::Clip::text(s, false, 0)) } }
        self.cfg.save();
        self.wake_notch()
    }
    fn save_pins(&mut self) {
        let v: Vec<String> = self.clips.iter().filter(|c| c.pin).map(|c| c.text.clone()).collect();
        if v != self.cfg.pinned { self.cfg.pinned = v; self.cfg.save() }
    }
    fn pin_clip(&mut self, i: usize) {
        if i >= self.clips.len() || self.clips[i].img.is_some() { return }
        let mut c = self.clips.remove(i);
        c.pin ^= true;
        let at = self.clips.iter().take_while(|q| q.pin).count();
        self.clips.insert(at, c);
        self.save_pins();
        self.wake_notch()
    }

    fn notch_drag(&mut self, h: Hot, sx: i32) {
        let Some(n) = &mut self.notch else { return };
        let v = n.along(h, sx);
        n.preview(h, v);
        if let Hot::Chan(i) = h { if let Some(c) = self.mix.get_mut(i) { c.vol = v; c.mute = false; sys::set_session(&c.exe, Some(v), Some(false)) } }
        if h == Hot::Vol { sys::set_volume((v * 100.0).round() as i32); if let Some(b) = &mut self.bar { b.vol = n.level } }
        self.wake_notch();
    }

    /// Aplica margem e borda sem recriar o resto da interface.
    fn sync_frame(&mut self) {
        if self.gaps.len() != self.mons.len() * 4 {
            bar::settle();
            for g in self.gaps.drain(..) { bar::reserve(g, unsafe { std::mem::zeroed() }, 0, 0); unsafe { DestroyWindow(g) }; }
            self.build_gaps();
        } else {
            let v = self.gaps.iter().enumerate().map(|(i, &g)| { let m = &self.mons[i / 4]; (g as isize, [m.rc.left, m.rc.top, m.rc.right, m.rc.bottom], [ABE_LEFT, ABE_TOP, ABE_RIGHT, ABE_BOTTOM][i % 4], self.cfg.gap * m.dpi as i32 / 96) }).collect();
            return bar::reserve_later(v, self.main as isize, WM_ROOM); // a borda se ajusta quando terminar
        }
        self.mons = desktop::monitors();
        self.sync_rings();
    }

    fn sync_rings(&mut self) {
        if self.cfg.ring == 0 || self.cfg.gap == 0 {
            for r in self.rings.drain(..) { unsafe { DestroyWindow(r.hwnd) }; }
            return;
        }
        if self.rings.len() != self.mons.len() {
            for r in self.rings.drain(..) { unsafe { DestroyWindow(r.hwnd) }; }
            self.build_rings();
            self.update_cover();
            return;
        }
        for i in 0..self.rings.len() {
            self.rings[i].area = self.mons[self.rings[i].mon].work;
            if self.rings[i].on { self.paint_ring(i) }
        }
    }

    /// Troca só a barra; a antiga sai da tela depois que a nova já está pronta.
    fn swap_bar(&mut self) {
        if let Some(mut p) = self.preview.take() { p.close() }
        bar::settle();
        // a margem de baixo fica em cima da barra: sai antes e volta depois. Senão a barra nova se encaixa acima dela
        // e, quando a margem diminui, sobra um buraco que ninguém devolve
        for &g in self.gaps.iter().skip(3).step_by(4) { bar::reserve(g, unsafe { std::mem::zeroed() }, 0, 0) }
        let old = self.bar.take().map(|mut b| {
            self.seating = std::mem::take(&mut b.items);
            bar::reserve(b.hwnd, b.rc, 0, 0);
            [b.tip, b.isle, b.hwnd]
        });
        self.build_bar();
        for h in old.into_iter().flatten() { unsafe { DestroyWindow(h) }; }
        for (&g, m) in self.gaps.iter().skip(3).step_by(4).zip(&self.mons) { bar::reserve(g, m.rc, ABE_BOTTOM, self.cfg.gap * m.dpi as i32 / 96) }
        self.mons = desktop::monitors();
        self.sync_rings();
    }

    /// Hora e status mudam de lugar na mesma barra.
    fn sync_side(&mut self) {
        let Some(b) = self.bar.as_mut() else { return };
        b.reveal = false;
        b.show(true, &self.cfg);
        unsafe { SetTimer(self.main, HOT, if self.cfg.side == 2 { 120 } else { 300 }, None) };
        self.draw_bar();
    }

    fn build_gaps(&mut self) {
        if self.cfg.gap == 0 { return }
        for m in &self.mons {
            for edge in [ABE_LEFT, ABE_TOP, ABE_RIGHT, ABE_BOTTOM] {
                let g = unsafe { CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, wide("MyWinTip").as_ptr(), null(), WS_POPUP, m.rc.left, m.rc.top, 1, 1, null_mut(), null_mut(), hinst(), null()) };
                if g.is_null() { continue }
                bar::reserve(g, m.rc, edge, self.cfg.gap * m.dpi as i32 / 96);
                self.gaps.push(g);
            }
        }
    }

    fn build_bar(&mut self) {
        if !self.cfg.bar { bar::ghost(false); bar::show_native(true); return }
        let nat = bar::native();
        let Some(m) = self.mons.iter().find(|m| m.primary).copied() else { return };
        if nat.is_null() { self.retry = true; return }
        if self.cfg.pins.is_none() { self.cfg.pins = Some(bar::import_pins()); self.cfg.save() }
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(nat, &mut r);
            let nat_h = (r.bottom - r.top).clamp(20, 120 * m.dpi as i32 / 96);
            let h = nat_h.max([[48, 58, 68], [56, 66, 78]][self.cfg.bar_float as usize][self.cfg.bar_size.min(2) as usize] * m.dpi as i32 / 96);
            let rc = RECT { left: m.rc.left, top: m.rc.bottom - h, right: m.rc.right, bottom: m.rc.bottom };
            let mk = |c: &str, ex: u32| CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | ex, wide(c).as_ptr(), null(), WS_POPUP, rc.left, rc.top, 10, 10, null_mut(), null_mut(), hinst(), null());
            let (hwnd, isle, tip) = (mk("MyWinBar", 0), mk("MyWinIsle", 0), mk("MyWinTip", WS_EX_TRANSPARENT));
            if hwnd.is_null() || isle.is_null() || tip.is_null() { self.retry = true; return }
            if h > nat_h { bar::reserve(hwnd, m.rc, ABE_BOTTOM, h - nat_h) }
            let mut b = Bar::new(hwnd, isle, tip, rc);
            b.battery = battery();
            b.vol = sys::volume();
            b.net = sys::network();
            b.items = std::mem::take(&mut self.seating);
            b.update(&self.cfg);
            self.bar = Some(b);
            self.draw_bar();
            self.kick();
            if let Some(b) = &self.bar { b.show(true, &self.cfg) }
            if self.cfg.side == 2 { SetTimer(self.main, HOT, 120, None); } else { SetTimer(self.main, HOT, 300, None); }
            bar::ghost(false);
            bar::show_native(false);
            drop::register(hwnd);
        }
    }

    fn dpi(&self) -> u32 { self.mons.iter().find(|m| m.primary).map_or(96, |m| m.dpi) }

    fn draw_bar(&mut self) { self.draw_bar_dt(0.0); if self.bar.as_ref().is_some_and(|b| b.moving) { self.kick() } }
    fn draw_bar_dt(&mut self, dt: f32) {
        let Some(mut b) = self.bar.take() else { return };
        let dpi = self.dpi();
        let mut icons = std::mem::take(&mut self.icons);
        let wall = self.wall_at(b.rc.left, b.rc.top).map(|q| (&q.frame, q.mon.rc, q.scale as f32));
        b.draw(dt, &self.cfg, &self.look, &now(), dpi, &mut icons, wall);
        self.icons = icons;
        self.bar = Some(b);
    }

    fn update_bar(&mut self, force: bool) {
        let Some(b) = self.bar.as_mut() else { return };
        if b.update(&self.cfg) || force { self.draw_bar() }
    }

    fn hover_bar(&mut self, h: Option<Hit>) {
        let Some(b) = self.bar.as_mut() else { return };
        if b.hover == h { return }
        b.hover = h;
        self.draw_bar();
        let dpi = self.dpi();
        let k = self.look;
        if let Some(b) = &mut self.bar { b.tooltip(&k, dpi); b.moving = true }
        self.kick();
    }

    /// Uma janela nasceu (ou pediu atenção) logo depois de a pessoa abrir um app.
    fn watch_newborn(&mut self, h: isize, limit: u64) {
        let t = unsafe { GetTickCount64() };
        if bar::shell_front() > 0 { self.launch_at = t }
        if t - self.launch_at > limit { return }
        if self.newborn.is_some_and(|n| n.0 == h) { return }
        self.newborn = Some((h, 0, t));
        self.start_wait = false;
        bar::trace("nasceu", h as HWND);
        if self.bar.is_some() { unsafe { SetTimer(self.main, HOT, 120, None) }; }
    }
    /// Acompanha a janela por alguns segundos: enquanto a pessoa não clicar em outro lugar, ela fica na frente.
    /// Num PC carregado o app de trás pode retomar o foco mais de uma vez.
    fn settle_newborn(&mut self, t: u64) {
        let Some((h, tries, born)) = self.newborn else { return };
        let age = t - born;
        if self.start_wait {
            // o Windows recusa trocar a janela da frente enquanto o Iniciar não termina de fechar
            if bar::start_open() && age < 900 { return }
            self.start_wait = false;
            unsafe { SetTimer(self.main, HOT, 120, None) };
            bar::activate(h as HWND);
            self.newborn = Some((h, 0, t));
            return;
        }
        if age < 150 { return }
        let w = h as HWND;
        let now = unsafe { GetForegroundWindow() };
        let down = |k: u16| unsafe { GetAsyncKeyState(k as i32) } < 0;
        let touched = age > 250 && (down(VK_LBUTTON) || down(VK_RBUTTON) || down(VK_MENU) || down(VK_LWIN));
        let mine = now == w || (!now.is_null() && bar::pid_of(now) == bar::pid_of(w) && bar::shell_front() != 2);
        if unsafe { IsWindow(w) } == 0 || touched || (mine && age > 2000) || age > 6000 || tries >= 8 {
            if !mine { bar::trace(if touched { "a pessoa saiu" } else { "desistiu" }, now) }
            self.newborn = None;
        } else if mine { bar::uncover(now) } else if unsafe { IsWindowVisible(w) } != 0 {
            bar::trace("estava atras de", now);
            bar::activate(w);
            self.newborn = Some((h, tries + 1, born));
        }
        if self.newborn.is_none() && self.cfg.side != 2 { unsafe { SetTimer(self.main, HOT, 300, None) }; }
    }

    /// Encostar o mouse no canto inferior direito mostra a doca escondida.
    fn hot_tick(&mut self) {
        let open = self.tray_step > 0;
        let Some(b) = self.bar.as_mut() else { return };
        let t = unsafe { GetTickCount64() };
        let shell = bar::shell_front();
        if shell > 0 { self.launch_at = t; if shell == 2 { self.shell_at = t } }
        // O Explorer reexibe a barra nativa ao abrir o Iniciar. Escondê-la nessa hora devolve o foco à janela
        // de trás e o app que está abrindo perde a vez; por isso ela só fica transparente até o foco assentar.
        if !open && b.peek == 0 && unsafe { IsWindowVisible(bar::native()) } != 0 {
            if t - self.shell_at < 1500 { bar::ghost(true) } else { bar::hide_native(); bar::ghost(false) }
        }
        bar::watch_top();
        if t - self.launch_at < 12000 { let _ = b.update(&self.cfg); }
        let wins: Vec<isize> = b.items.iter().flat_map(|i| i.wins.iter().copied()).collect();
        let new = wins.iter().copied().find(|w| !self.known.contains(w));
        let first = self.known.is_empty();
        self.known = wins;
        if let Some(w) = new { if !first { self.draw_bar(); self.watch_newborn(w, 12000) } }
        self.settle_newborn(t);
        let Some(b) = self.bar.as_mut() else { return };
        if self.cfg.side != 2 { return }
        let mut p = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut p) };
        let on = (b.corner(p.x, p.y) || (open && b.reveal)) && !b.hide;
        if on != b.reveal { b.reveal = on; b.moving = true; if !on { b.hover = None } self.kick() }
    }

    /// Abre só a caixinha de ícones ocultos. A barra nativa participa invisível, porque é dona dela.
    fn open_tray(&mut self) {
        if self.tray_step > 0 {
            // segundo clique devolve o foco ao app de antes e o Windows recolhe a caixinha; uma tecla deixaria o contorno de foco na próxima vez
            if !bar::overflow().is_null() && bar::class_of(unsafe { GetForegroundWindow() }).contains("Overflow") {
                let from = self.tray_from;
                if from != bar::native() && unsafe { IsWindowVisible(from) != 0 && IsIconic(from) == 0 } { bar::activate(from) } else { bar::keys(&[VK_ESCAPE]) }
            }
            return;
        }
        self.hover_bar(None);
        self.tray_step = 1;
        self.tray_again = true;
        self.tray_from = unsafe { GetForegroundWindow() };
        bar::ghost(true);
        bar::show_native(true);
        bar::claim();
        bar::press_arrow();
        unsafe { SetTimer(self.main, TRAY, 30, None) };
    }

    fn tray_tick(&mut self) {
        const OPENING: u32 = 100;
        const OPEN: u32 = 200;
        let o = bar::overflow();
        if !o.is_null() {
            if self.tray_step < OPEN { self.tray_step = OPEN }
            // encosta a caixinha acima da nossa barra, centralizada na setinha
            if let Some(b) = &self.bar {
                unsafe {
                    let mut r: RECT = std::mem::zeroed();
                    GetWindowRect(o, &mut r);
                    let (w, h) = (r.right - r.left, r.bottom - r.top);
                    let x = (b.center(Hit::Tray) - w / 2).clamp(b.rc.left + 8, (b.rc.right - w - 8).max(b.rc.left + 8));
                    let y = b.rc.top - h - 8;
                    if (r.left - x).abs() > 1 || (r.top - y).abs() > 1 { SetWindowPos(o, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
                }
            }
            return;
        }
        self.tray_step += 1;
        // o caminho normal aciona a setinha direto; o teclado abaixo é só a reserva
        match bar::ARROW.load(Ordering::SeqCst) {
            _ if self.tray_step > OPEN => bar::ARROW.store(0, Ordering::SeqCst),
            1 if self.tray_step < 40 => return,
            2 => { bar::ARROW.store(0, Ordering::SeqCst); self.tray_step = OPENING; return }
            1 | 3 => {
                bar::ARROW.store(0, Ordering::SeqCst);
                self.tray_step = 1;
                bar::keys(&[VK_LWIN, b'B' as u16]);
                return;
            }
            _ => {}
        }
        // só manda Enter quando a setinha nativa tem mesmo o foco; nunca para outro app
        if self.tray_step < OPENING && self.tray_step >= 5 && bar::class_of(unsafe { GetForegroundWindow() }) == "Shell_TrayWnd" {
            bar::keys(&[VK_RETURN]);
            self.tray_step = OPENING;
            return;
        }
        let failed = self.tray_step == 25 || self.tray_step == OPENING + 25;
        // outro app pode ter tomado o foco no meio do caminho: tenta mais uma vez
        if failed && self.tray_again {
            self.tray_again = false;
            self.tray_step = 1;
            bar::show_native(true);
            bar::keys(&[VK_LWIN, b'B' as u16]);
            return;
        }
        if failed || self.tray_step > OPEN + 3 {
            unsafe { KillTimer(self.main, TRAY) };
            self.tray_step = 0;
            bar::show_native(false);
            bar::ghost(false);
        }
    }

    fn show_preview(&mut self, i: usize) {
        let from = self.preview.take().map(|mut p| { p.close(); p.pos });
        let dpi = self.dpi();
        let Some(b) = self.bar.as_ref() else { return };
        let Some(it) = b.items.get(i).filter(|i| !i.wins.is_empty()) else { return };
        let h = unsafe { CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, wide("MyWinPeek").as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hinst(), null()) };
        if h.is_null() { return }
        let mut p = Preview::new(h, i, it.wins.clone(), dpi);
        p.show(b.center(Hit::App(i)), b.rc.top - 8 * dpi as i32 / 96, b.rc, &self.look, from);
        drop::register(h);
        self.preview = Some(p);
        self.kick();
    }

    /// Abre a miniatura depois de um instante sobre o app e fecha ao sair dele.
    fn peek_tick(&mut self) {
        let mut c = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut c) };
        let hit = self.bar_at(c.x, c.y);
        let inside = self.preview.as_ref().is_some_and(|p| unsafe {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(p.hwnd, &mut r);
            c.x >= r.left && c.x < r.right && c.y >= r.top && c.y < r.bottom + 14
        });
        let want = match hit { Some(Hit::App(i)) if self.bar.as_ref().is_some_and(|b| b.items.get(i).is_some_and(|q| !q.wins.is_empty())) => Some(i), _ => None };
        let open = self.preview.as_ref().map(|p| p.app);
        let dragging = self.press.is_some_and(|p| p.2);
        if inside && want.is_none() || (open.is_some() && want == open) { self.wait = 0; return }
        self.wait += 1;
        if let (Some(i), false) = (want, dragging) {
            if self.wait >= if open.is_some() { 1 } else { 4 } { self.wait = 0; self.show_preview(i) }
        } else if open.is_some() {
            if self.wait >= 3 || dragging { self.wait = 0; self.preview.take().unwrap().close() }
        } else if hit.is_none() { self.wait = 0; unsafe { KillTimer(self.main, PEEK) }; }
    }

    fn bar_at(&self, x: i32, y: i32) -> Option<Hit> {
        let b = self.bar.as_ref()?;
        if y < b.rc.top || y >= b.rc.bottom || unsafe { IsWindowVisible(b.hwnd) } == 0 { return None }
        b.hit(x)
    }

    /// Janela que um item arrastado deve trazer para a frente neste ponto.
    fn drag_window(&self, x: i32, y: i32) -> Option<isize> {
        if let Some(p) = &self.preview {
            let mut c = POINT { x, y };
            unsafe { ScreenToClient(p.hwnd, &mut c) };
            if let Some((i, _)) = p.at(c.x, c.y) { return p.wins.get(i).copied() }
        }
        match self.bar_at(x, y)? { Hit::App(i) => { let w = &self.bar.as_ref()?.items.get(i)?.wins; if w.len() == 1 { Some(w[0]) } else { None } } _ => None }
    }

    /// Arrastar um ícone fixado troca a posição dele com o vizinho.
    fn drag_pin(&mut self, x: i32) {
        let Some((Hit::App(i), x0, moved)) = self.press else { return };
        if !moved && (x - x0).abs() < 7 { return }
        self.press = Some((Hit::App(i), x0, true));
        let Some(b) = self.bar.as_ref() else { return };
        let Some(Hit::App(j)) = b.hit(x) else { return };
        let (Some(a), Some(c)) = (b.items.get(i).and_then(|q| q.pin), b.items.get(j).and_then(|q| q.pin)) else { return };
        if a == c { return }
        if let Some(p) = self.cfg.pins.as_mut() { let q = p.remove(a); p.insert(c, q) }
        self.press = Some((Hit::App(j), x0, true));
        if let Some(b) = self.bar.as_mut() { b.hover = Some(Hit::App(j)) }
        self.update_bar(true);
    }

    fn tick_bar(&mut self) {
        if self.tray_step > 0 { return }
        let Some(b) = self.bar.as_mut() else { return };
        if b.peek > 0 {
            unsafe {
                let (mut p, mut r) = (POINT { x: 0, y: 0 }, std::mem::zeroed::<RECT>());
                GetCursorPos(&mut p);
                GetWindowRect(bar::native(), &mut r);
                let mut c = [0u16; 48];
                let n = GetClassNameW(GetForegroundWindow(), c.as_mut_ptr(), 48);
                let c = String::from_utf16_lossy(&c[..n.max(0) as usize]);
                // o foco costuma ficar preso na barra nativa, então só o mouse ou um menu aberto a mantêm
                if p.y >= r.top - 8 || c.contains("Overflow") { b.peek = b.peek.max(2) } else { b.peek -= 1 }
            }
            if b.peek > 0 { return }
        }
        let mut wake = false;
        let full = b.fullscreen();
        let bat = battery();
        let (vol, net) = if self.cfg.bar_status { (self.notch.as_ref().map_or_else(sys::volume, |n| n.level.or(b.vol)), sys::network()) } else { (b.vol, b.net) };
        let force = bat != b.battery || vol != b.vol || net != b.net;
        b.battery = bat;
        b.vol = vol;
        b.net = net;
        unsafe {
            // com o Iniciar aberto quem cuida disso é o hot_tick: esconder agora tiraria a vez do app que vai abrir
            if bar::shell_front() != 2 && GetTickCount64() - self.shell_at > 1500 { bar::hide_native() }
            if full != b.hide || (!full && IsWindowVisible(b.hwnd) == 0) {
                b.hide = full;
                b.moving = true;
                if !full { b.show(true, &self.cfg); self.games_in = self.games_in.min(2) } // talvez tenha saído de um jogo
                wake = true;
            }
            if !full { for w in [b.isle, b.hwnd] { SetWindowPos(w, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
        }
        if wake { self.kick() }
        self.update_bar(force);
    }

    fn paint_panel(&mut self) { self.paint_panel_dt(0.0); if self.panel.as_ref().is_some_and(|p| p.moving) { self.kick() } }
    fn paint_panel_dt(&mut self, dt: f32) {
        let Some(mut p) = self.panel.take() else { return };
        let mut icons = std::mem::take(&mut self.icons);
        if p.drag.is_none() { p.sync_color(&self.cfg.look()) }
        let d = Data { t: self.t, news: self.heads.as_deref(), from: self.heads_from, photos: &self.photos, topic: self.cfg.topic as usize, unix: unix(), rates: &self.rates, coins: self.cfg.coins, tasks: &self.cfg.tasks, task_from: self.task_from, games: self.games.as_deref(), games_from: self.games_from, going: &self.going.0, hover: None, now: now(), weather: self.weather.as_ref(), city: &self.cfg.city, stats: self.stats, daily: &self.daily, reminders: &self.cfg.reminders, stickies: &self.cfg.stickies, pc: battery().map(|b| b.0) };
        p.dt = dt;
        p.fresh = self.fresh.clone();
        p.keys = self.keys;
        p.paint(&self.cfg, &d, &mut icons, autostart_get(), self.look);
        // direto na tela: o WM_PAINT só chega quando o mouse para, e a janela pareceria travada
        unsafe {
            let (dc, info) = (GetDC(p.hwnd), bmi(p.cv.w, p.cv.h));
            SetDIBitsToDevice(dc, 0, 0, p.cv.w as u32, p.cv.h as u32, 0, 0, 0, p.cv.h as u32, p.cv.px.as_ptr() as _, &info, DIB_RGB_COLORS);
            ReleaseDC(p.hwnd, dc);
        }
        self.icons = icons;
        self.panel = Some(p);
    }

    /// Arraste de controle deslizante ou do seletor de cor.
    fn slide(&mut self, x: i32, y: i32) {
        let Some(p) = self.panel.as_mut() else { return };
        let Some((a, r)) = p.drag else { return };
        let fx = ((x - r[0]) as f32 / r[2] as f32).clamp(0.0, 1.0);
        let fy = ((y - r[1]) as f32 / r[3] as f32).clamp(0.0, 1.0);
        match a {
            Act::Slide(0) => self.cfg.opacity = (fx * 100.0).round() as u32,
            Act::Slide(1) => self.cfg.radius = (fx * 26.0).round() as i32,
            // só reposiciona as janelas ao soltar
            Act::Slide(4) => { let v = (fx * 10.0).round() as i32; if v != self.cfg.ring { self.cfg.ring = v; p.moving = true; self.sync_rings() } return self.kick() }
            Act::Slide(3) => { self.cfg.gap = (fx * 40.0).round() as i32; p.moving = true; return self.kick() }
            Act::Slide(_) => self.cfg.line = (fx * 3.0).round() as i32,
            Act::Sv => { p.hsv.1 = fx; p.hsv.2 = 1.0 - fy }
            Act::Hue => p.hsv.0 = fx.min(0.999),
            _ => return,
        }
        if matches!(a, Act::Sv | Act::Hue) { self.cfg.colors[p.sel] = Some(ui::hsv(p.hsv.0, p.hsv.1, p.hsv.2)) }
        self.look = self.cfg.look(); // ao arrastar, a resposta é imediata
        self.look_t = 1.0;
        // o wallpaper não depende das cores
        for i in 0..self.widgets.len() { self.draw_widget(i) }
        self.draw_bar();
        if let Some(p) = self.panel.as_mut() { p.moving = true }
        self.kick()
    }

    fn act(&mut self, a: Act) {
        let Some(p) = self.panel.as_mut() else { return };
        let mut save = true;
        match a {
            Act::Page(i) => { if p.page != i { p.enter = 0.0 } p.page = i; save = false }
            Act::Color(i) => { p.sel = i; save = false }
            Act::PinSel(i) => { p.pin = i; save = false }
            Act::Layout(i) => { self.arrange(i); return }
            Act::DelLayout(i) => if i < self.cfg.layouts.len() { self.cfg.layouts.remove(i); },
            Act::SaveStyle => { let k = self.cfg.look(); if !self.cfg.styles.contains(&k) { self.cfg.styles.push(k) } }
            Act::UseStyle(i) => if let Some(k) = self.cfg.styles.get(i).copied() { self.cfg.apply(&k); self.fade_look() },
            Act::DelStyle(i) => if i < self.cfg.styles.len() { self.cfg.styles.remove(i); },
            Act::PinMove(d) => {
                let v = self.cfg.pins.get_or_insert_with(Vec::new);
                let j = p.pin as i32 + d;
                if j >= 0 && (j as usize) < v.len() && p.pin < v.len() { v.swap(p.pin, j as usize); p.pin = j as usize }
            }
            Act::PinDel => { let v = self.cfg.pins.get_or_insert_with(Vec::new); if p.pin < v.len() { v.remove(p.pin); p.pin = p.pin.min(v.len().saturating_sub(1)) } }
            Act::Cmd(id) => return self.command(id),
            _ => return,
        }
        if !save { return self.paint_panel() }
        self.cfg.save();
        if matches!(a, Act::PinMove(_) | Act::PinDel) { self.update_bar(true); self.paint_panel() } else { self.refresh() }
    }

    fn add_pin(&mut self, p: config::Pin) {
        let v = self.cfg.pins.get_or_insert_with(Vec::new);
        if v.iter().any(|q| q.path == p.path || (!p.exe.is_empty() && q.exe.eq_ignore_ascii_case(&p.exe))) { return }
        v.push(p);
        self.cfg.save();
        self.update_bar(true);
        self.paint_panel();
    }

    fn frame(&mut self) {
        if self.notch.as_ref().is_some_and(|n| n.moving && n.turning()) { return }
        self.t += 1.0 / self.running_fps.max(1) as f32;
        let t = self.t;
        for w in self.walls.iter_mut().filter(|w| !w.covered) {
            w.scene.render(t, &mut w.frame);
            unsafe { let dc = GetDC(w.hwnd); Self::draw_wall(w, dc); ReleaseDC(w.hwnd, dc); }
        }
        // chuva caindo no clima, no ritmo do wallpaper e só com a área de trabalho à vista
        self.wx_beat = self.wx_beat.wrapping_add(1);
        let every = if self.cfg.glass { 4 } else { 2 }; // o vidro custa mais para desenhar
        if self.cfg.anim && self.wx_beat % every == 0 && self.weather.as_ref().is_some_and(|w| weather::wet(w.code) || w.steps(unix()).iter().any(|q| weather::wet(q.code))) {
            for i in 0..self.widgets.len() {
                let w = &self.widgets[i];
                if w.kind == 1 && w.flip >= 1.0 && w.alpha >= 1.0 && self.wall_at(w.x + 60, w.y + 50).is_some_and(|q| !q.covered) { self.draw_widget(i) }
            }
        }
    }

    fn update_cover(&mut self) {
        let c = desktop::covered(&self.mons);
        for w in &mut self.walls {
            let r = w.mon.rc;
            w.covered = self.mons.iter().position(|m| m.rc.left == r.left && m.rc.top == r.top).is_some_and(|i| c[i]);
        }
        let mut wake = false;
        if let Some(n) = &mut self.notch { let on = self.mons.iter().position(|m| m.primary).is_some_and(|i| c[i]); if on != n.covered { n.covered = on; n.moving = true; wake = true; unsafe { SetTimer(self.main, NOTCH, 100, None) }; } }
        for r in &mut self.rings { let on = c.get(r.mon) == Some(&true); if on != r.on { r.on = on; wake = true } }
        if wake { self.kick() }
        STATS_ON.store(self.cfg.widgets[2] && !self.gaming && c.iter().any(|x| !x), Ordering::Relaxed);
    }

    /// Abre o que falta e põe cada janela no lugar; termina nos próximos segundos.
    fn arrange(&mut self, i: usize) {
        let Some(l) = self.cfg.layouts.get(i) else { return };
        self.job = Some(arrange::Job::new(l));
        self.arrange_tick()
    }
    fn arrange_tick(&mut self) {
        let (Some(j), Some(b)) = (&mut self.job, &self.bar) else { self.job = None; return };
        match j.step(&b.items) { None => self.job = None, Some(v) if v.is_empty() => {} Some(v) => { let main = self.main as isize; *OPEN.lock().unwrap() = v; unsafe { PostMessageW(main as HWND, WM_FIND, 2, 0) }; } }
    }

    /// Cria ou tira o bichinho conforme a escolha.
    fn sync_pet(&mut self) {
        if let Some(p) = self.pet.take() { unsafe { DestroyWindow(p.hwnd) }; }
        unsafe { KillTimer(self.main, PET) };
        if self.cfg.pet == 0 || !self.cfg.bar { return }
        let h = unsafe { CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, wide("MyWinPet").as_ptr(), null(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), hinst(), null()) };
        if h.is_null() { return }
        self.pet = Some(pet::Pet::new(h, self.cfg.pet, self.dpi(), unsafe { GetTickCount64() } as u32));
        self.pet_at = anim::clock();
        unsafe { SetTimer(self.main, PET, 50, None) };
    }
    fn pet_tick(&mut self) {
        let t = anim::clock();
        let dt = ((t - self.pet_at) as f32).clamp(0.0, 0.5);
        self.pet_at = t;
        let full = self.notch.as_ref().is_some_and(|n| n.covered);
        let (Some(p), Some(b)) = (&mut self.pet, &self.bar) else { unsafe { KillTimer(self.main, PET) }; return };
        // some junto com a barra, em jogos e, se a pessoa quiser, com janelas maximizadas
        let on = !b.hide && !self.gaming && b.slide <= 0.01 && unsafe { IsWindowVisible(b.hwnd) } != 0 && (self.cfg.pet_over || !full);
        if on != p.shown { p.shown = on; unsafe { ShowWindow(p.hwnd, if on { SW_SHOWNA } else { SW_HIDE }) }; }
        if !on { unsafe { SetTimer(self.main, PET, 700, None) }; return }
        let (mut rc, hour) = (unsafe { std::mem::zeroed::<RECT>() }, now().hour);
        unsafe { GetWindowRect(b.hwnd, &mut rc) };
        let tired = b.battery.is_some_and(|q| q.0 <= 20 && !q.1);
        p.step(dt, &pet::World { rc, playing: self.media.as_ref().is_some_and(|m| m.playing && m.music), tired, night: !(6..23).contains(&hour) });
        // parado não precisa de tantos quadros; sem animações, só o básico
        unsafe { SetTimer(self.main, PET, if self.cfg.anim { p.pace() } else { 500 }, None) };
    }

    /// Começa ou termina a gravação da tela.
    fn record(&mut self) {
        if rec::on() { rec::stop(); return }
        let mut p = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut p) };
        let Some(m) = self.mons.iter().find(|m| p.x >= m.rc.left && p.x < m.rc.right && p.y >= m.rc.top && p.y < m.rc.bottom).or(self.mons.first()) else { return };
        rec::start(self.main as isize, WM_REC, m.rc, self.cfg.rec_sound);
        self.show_rec(true)
    }
    /// A notch mostra o tempo, mas não aparece dentro do vídeo.
    fn show_rec(&mut self, on: bool) {
        if let Some(n) = &mut self.notch { n.rec = on.then_some(0); unsafe { SetWindowDisplayAffinity(n.hwnd, if on { 0x11 } else { 0 }) }; }
        self.wake_notch()
    }

    /// Reserva o atalho do lançador. Durante um jogo ele é devolvido: Alt e Espaço costumam ser comandos.
    fn sync_keys(&mut self) {
        unsafe {
            UnregisterHotKey(self.main, 1);
            UnregisterHotKey(self.main, 2);
            // gravar vale até dentro do jogo
            RegisterHotKey(self.main, 2, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, b'R' as u32);
            self.keys = 0;
            if !self.cfg.finder || self.gaming { return }
            for (i, m) in [(1, MOD_ALT), (2, MOD_ALT | MOD_CONTROL)] { if RegisterHotKey(self.main, 1, m | MOD_NOREPEAT, VK_SPACE as u32) != 0 { self.keys = i; return } }
        }
    }
    /// Refaz a lista do lançador com o texto atual.
    fn find(&mut self, keep: bool) {
        let Some(f) = &mut self.finder else { return };
        let list = if f.clips { finder::search_clips(&f.value(), &self.clips) } else { finder::search(&f.value(), &finder::APPS.lock().unwrap(), &finder::FILES.lock().unwrap(), self.games.as_deref().unwrap_or(&[]), &self.cfg.layouts.iter().map(|l| l.name.clone()).collect::<Vec<_>>(), &self.cfg.uses) };
        let need = f.show(list, keep);
        if !need.is_empty() {
            let main = self.main as isize;
            std::thread::spawn(move || unsafe {
                OleInitialize(null());
                for p in need { let i = bar::shell_picture(&p); finder::PICS.lock().unwrap().push((p, i)); PostMessageW(main as HWND, WM_FIND, 1, 0); }
                windows_sys::Win32::System::Ole::OleUninitialize();
            });
        }
        self.kick()
    }

    /// Com um jogo na frente, o MyWin para tudo que pode esperar e segura os avisos; ao sair, conta o que chegou.
    fn check_game(&mut self) {
        let h = unsafe { GetForegroundWindow() };
        // o título do Java muda depois que a janela abre: confere de novo de vez em quando
        if h as isize != self.front.0 || self.beats % 8 == 0 {
            let exe = bar::exe_of(bar::pid_of(h));
            let mut t = [0u16; 120];
            let n = unsafe { GetWindowTextW(h, t.as_mut_ptr(), 120) }.max(0) as usize;
            if h as isize != self.front.0 || exe.to_lowercase().ends_with("javaw.exe") { self.front = (h as isize, games::is_game(&exe, &String::from_utf16_lossy(&t[..n]), self.games.as_deref().unwrap_or(&[]))) }
        }
        let on = self.cfg.game_mode && self.front.1;
        // sair do jogo por um instante não conta
        self.idle = if on { 0 } else { self.idle + 1 };
        if on == self.gaming || (!on && self.cfg.game_mode && self.idle < 3) { return }
        self.gaming = on;
        self.sync_keys();
        unsafe {
            use windows_sys::Win32::System::Threading::*;
            SetPriorityClass(GetCurrentProcess(), if on { BELOW_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS });
        }
        if on { self.missed = 0 } else {
            self.games_in = self.games_in.min(2);
            let n = std::mem::take(&mut self.missed);
            if n > 0 {
                if let Some(q) = &mut self.notch { q.msg = ("Enquanto você jogava".into(), if n == 1 { "1 aviso".into() } else { format!("{n} avisos") }) }
                self.notch_event(Event::Note)
            }
        }
        self.sync_timer(true);
    }

    /// Liga, desliga ou muda o ritmo da animação conforme a visibilidade e a bateria.
    fn sync_timer(&mut self, force: bool) {
        let active = !self.cfg.still && !self.gaming && self.walls.iter().any(|w| !w.covered);
        let fps = if !active { 0 } else if self.on_battery && self.cfg.battery { self.cfg.fps.min(5) } else { self.cfg.fps };
        if fps == self.running_fps && !force { return }
        self.running_fps = fps;
        unsafe { if fps == 0 { KillTimer(self.main, FRAME); } else { SetTimer(self.main, FRAME, 1000 / fps, None); } }
    }

    fn tick(&mut self) {
        let lost = self.walls.iter().any(|w| unsafe { IsWindow(w.hwnd) } == 0) || self.widgets.iter().any(|w| unsafe { IsWindow(w.hwnd) } == 0);
        let m = desktop::monitors();
        if m.len() == self.mons.len() && m.iter().zip(&self.mons).any(|(a, b)| (a.work.left, a.work.top, a.work.right, a.work.bottom) != (b.work.left, b.work.top, b.work.right, b.work.bottom)) { self.mons = m; self.sync_rings() }
        if (lost || self.retry) && !desktop::progman().is_null() { self.build() }
        self.on_battery = unsafe { let mut p: SYSTEM_POWER_STATUS = std::mem::zeroed(); GetSystemPowerStatus(&mut p) != 0 && p.ACLineStatus == 0 };
        self.beats = self.beats.wrapping_add(1);
        self.check_game();
        self.update_cover();
        self.sync_timer(false);
        let m = now().min;
        self.sync_pins();
        self.tick_bar();
        self.tick_notch();
        if m != self.last_min { self.last_min = m; self.draw_kind(0); self.draw_kind(7); if self.cfg.glass || m == 0 { self.draw_kind(1) } self.draw_kind(3); self.draw_bar() }
        if self.job.is_some() { self.arrange_tick() }
        if let (true, Some(n)) = (rec::on(), &mut self.notch) { n.rec = Some(rec::secs()); if !n.hidden { self.wake_notch() } }
        // foco: anda a cada segundo; só redesenha se o widget existir
        if self.daily.focus.on {
            let end = self.daily.focus.tick(unix());
            for i in 0..self.widgets.len() { if self.widgets[i].kind == 8 { self.draw_widget(i) } }
            if let Some((a, b)) = end { if let Some(n) = &mut self.notch { n.msg = (a.into(), b.into()) } unsafe { MessageBeep(MB_ICONASTERISK) }; self.notch_event(Event::Remind) }
        }
        if self.power_in > 0 { self.power_in -= 1; if self.power_in == 0 && self.cfg.widgets[10] { self.power_in = 60; daily::scan(self.main as isize, WM_FEED, 5) } }
        if self.gaming { return } // internet e buscas esperam o jogo acabar
        if self.update_in > 0 { self.update_in -= 1; if self.update_in == 0 { self.update_in = 6 * 3600; if self.cfg.updates { update::check(self.main as isize, WM_FEED, 4) } } }
        if self.weather_in > 0 { self.weather_in -= 1; if self.weather_in == 0 { self.fetch_weather() } }
        if self.news_in > 0 { self.news_in -= 1; if self.news_in == 0 { self.fetch_news() } }
        if self.money_in > 0 { self.money_in -= 1; if self.money_in == 0 { self.fetch_rates() } }
        if self.games_in > 0 { self.games_in -= 1; if self.games_in == 0 && self.cfg.widgets[6] { self.games_in = 300; games::scan(self.main as isize, WM_FEED, 3) } }
        if self.going.1 > 0 { self.going.1 -= 1; if self.going.1 == 0 { self.going.0.clear(); self.draw_kind(6) } }
    }

    /// Troca o tema das notícias; a lista antiga some e a nova entra quando chegar.
    fn set_topic(&mut self, t: u8) {
        self.cfg.topic = t;
        self.cfg.save();
        self.heads = None;
        self.heads_from = 0;
        self.news_in = 1;
        self.draw_kind(3);
        self.paint_panel();
    }
    fn fetch_news(&mut self) {
        let (t, city) = (self.cfg.topic as usize, self.cfg.city.clone());
        if !self.cfg.widgets[3] || (t == 1 && city.is_empty()) { return }
        self.news_in = 900;
        let h = self.main as isize;
        std::thread::spawn(move || {
            let r = feeds::news(t, &city);
            *HEADS.lock().unwrap() = Some((t as u8, r));
            unsafe { PostMessageW(h as HWND, WM_FEED, 0, 0) };
        });
    }
    /// Baixa as fotos que estão à vista e as próximas, cada uma uma vez só.
    fn fetch_photos(&mut self) {
        let Some(v) = &self.heads else { return };
        if self.photos.len() > 60 { self.photos.clear(); self.asked.clear() }
        let want: Vec<String> = v.iter().skip(self.heads_from).take(widgets::NEWS * 2).map(|n| n.image.clone()).filter(|u| !u.is_empty() && !self.asked.contains(u)).collect();
        if want.is_empty() { return }
        self.asked.extend(want.iter().cloned());
        let h = self.main as isize;
        std::thread::spawn(move || for u in want {
            if let Some(p) = photo::fetch(&u) {
                PHOTOS.lock().unwrap().push((u, std::sync::Arc::new(p)));
                unsafe { PostMessageW(h as HWND, WM_FEED, 2, 0) };
            }
        });
    }
    fn fetch_rates(&mut self) {
        if !self.cfg.widgets[4] { return }
        self.money_in = 600;
        let h = self.main as isize;
        std::thread::spawn(move || {
            *RATES.lock().unwrap() = feeds::rates();
            unsafe { PostMessageW(h as HWND, WM_FEED, 1, 0) };
        });
    }
    /// Parte do widget sob o ponto da tela.
    fn spot_at(&self, h: HWND, x: i32, y: i32) -> Option<widgets::Spot> {
        let w = self.widgets.iter().find(|w| w.hwnd == h)?;
        let n = match w.kind { 3 => self.heads.as_ref().map_or(0, |v| v.len().saturating_sub(self.heads_from)).min(widgets::NEWS), 5 => self.cfg.tasks.len().saturating_sub(self.task_from).min(widgets::TASKS), 6 => self.games.as_ref().map_or(0, |v| v.len().saturating_sub(self.games_from)).min(widgets::GAMES), 9 => self.cfg.stickies.len().saturating_sub(self.daily.note_from).min(widgets::NOTES), _ => 0 };
        widgets::spot(w.kind, (x - w.x) / w.u, (y - w.y) / w.u, n)
    }
    fn hover_widget(&mut self, h: HWND, s: Option<widgets::Spot>) {
        let new = s.map(|s| (h, s));
        if self.whover == new { return }
        self.whover = new;
        if let Some(k) = self.widgets.iter().find(|w| w.hwnd == h).map(|w| w.kind) { self.draw_kind(k) }
    }

    fn fetch_weather(&mut self) {
        if self.cfg.city.is_empty() || !self.cfg.widgets[1] { return }
        self.weather_in = 1800;
        let (lat, lon, h) = (self.cfg.lat, self.cfg.lon, self.main as isize);
        std::thread::spawn(move || {
            let r = weather::fetch(lat, lon);
            *WEATHER.lock().unwrap() = Some(((lat, lon), r));
            unsafe { PostMessageW(h as HWND, WM_WEATHER, 0, 0) };
        });
    }

    fn drag_to(&mut self, i: usize, mut x: i32, mut y: i32) {
        let (w, h) = { let (q, g) = (&self.widgets[i], widgets::dims(self.widgets[i].kind)); (g.0 * q.u, g.1 * q.u) };
        if self.cfg.snap {
            const D: i32 = 12;
            let (mut xs, mut ys) = (vec![], vec![]);
            for m in &self.mons {
                let r = m.work;
                if x + w / 2 < r.left || x + w / 2 > r.right || y + h / 2 < r.top || y + h / 2 > r.bottom { continue }
                xs.extend([r.left + 24, r.right - 24 - w, (r.left + r.right - w) / 2]);
                ys.extend([r.top + 24, r.bottom - 24 - h, (r.top + r.bottom - h) / 2]);
            }
            for (j, o) in self.widgets.iter().enumerate() {
                if j == i { continue }
                let g = widgets::dims(o.kind);
                let (ow, oh) = (g.0 * o.u, g.1 * o.u);
                xs.extend([o.x, o.x + ow - w, o.x + ow + 12, o.x - w - 12]);
                ys.extend([o.y, o.y + oh - h, o.y + oh + 12, o.y - h - 12]);
            }
            if let Some(v) = xs.into_iter().filter(|v| (v - x).abs() <= D).min_by_key(|v| (v - x).abs()) { x = v }
            if let Some(v) = ys.into_iter().filter(|v| (v - y).abs() <= D).min_by_key(|v| (v - y).abs()) { y = v }
        }
        if (x, y) != (self.widgets[i].x, self.widgets[i].y) {
            self.widgets[i].x = x;
            self.widgets[i].y = y;
            self.kick();
        }
    }

    /// Liga, para ou desliga só o wallpaper; o resto da interface nem percebe.
    fn sync_wall(&mut self) {
        if self.cfg.wallpaper && self.walls.is_empty() {
            self.wall_t = 0.0;
            self.build_walls();
            self.update_cover();
            for w in &self.walls { unsafe { let dc = GetDC(w.hwnd); Self::draw_wall(w, dc); ReleaseDC(w.hwnd, dc); } }
        }
        self.sync_timer(true);
        self.kick();
    }

    /// Abre a notch por um instante, para ver a mudança de aparência.
    fn show_notch(&mut self) {
        if let Some(n) = &mut self.notch { n.big = true; n.hold = unsafe { GetTickCount64() } + 2600 }
        self.wake_notch();
    }

    fn rebuild_widgets(&mut self) {
        self.seats = self.widgets.iter().map(|w| (w.kind, w.sx, w.sy)).collect();
        for w in self.widgets.drain(..) { unsafe { DestroyWindow(w.hwnd) }; }
        self.drag = None;
        self.build_widgets();
        self.update_cover();
    }

    fn command(&mut self, id: usize) {
        let c = &mut self.cfg;
        match id {
            100..=149 => {
                c.theme = (id - 100).min(THEMES.len() - 1);
                c.colors = [None; 4];
                let (theme, t) = (c.theme, self.t);
                for w in &mut self.walls { w.old = Some(w.frame.px.clone()); w.fade = 0.0; w.scene = Scene::new(theme, w.frame.w, w.frame.h); w.scene.render(t, &mut w.frame) }
                self.fade_look();
            }
            200 | 201 => { c.glass = id == 201; self.fade_look() }
            300..=310 => { c.widgets[id - 300] ^= true; self.weather_in = 1; self.news_in = 1; self.money_in = 1; self.games_in = 1; self.power_in = 1; self.rebuild_widgets() }
            311..=313 => { c.wallpaper = id != 313; c.still = id == 312; self.sync_wall() }
            370..=372 => { c.notch_style = (id - 370) as u8; self.show_notch() }
            373 | 374 => { c.notch_dark = id == 373; self.show_notch() }
            375..=377 => { c.notch_size = (id - 375) as u8; self.show_notch() }
            378 => { c.notch_line ^= true; self.wake_notch() }
            379 => { c.notch_notes ^= true; self.wake_notch() }
            380 => { c.notch_music ^= true; self.wake_notch() }
            381 => self.show_notch(),
            382 => { let on = !c.clip; self.set_clip(on) }
            320 => { c.bar ^= true; self.swap_bar(); self.sync_pet() }
            321 | 322 => { c.bar_float = id == 322; self.swap_bar() }
            330..=334 => c.bar_icons = (id - 330) as u8,
            325 | 326 => c.bar_left = id == 326,
            327 => c.bar_clock ^= true,
            340 => c.bar_status ^= true,
            343..=345 => { c.side = (id - 343) as u8; self.sync_side() }
            346..=348 => { c.ring_color = (id - 346) as u8; for i in 0..self.rings.len() { if self.rings[i].on { self.paint_ring(i) } } self.update_outline() }
            360 => { c.notch ^= true; if let Some(n) = self.notch.take() { unsafe { DestroyWindow(n.hwnd) }; } self.build_notch() }
            349 => { c.outline ^= true; self.update_outline() }
            350..=352 => { c.bar_size = (id - 350) as u8; self.swap_bar() }
            401 => { c.battery ^= true; self.sync_timer(true) }
            402 => c.snap ^= true,
            403 => c.lock ^= true,
            405 => { c.still ^= true; self.sync_timer(false) }
            406 => { c.pos = [None; widgets::COUNT]; self.rebuild_widgets() }
            501..=530 => { c.fps = (id - 500) as u32; self.sync_timer(true) }
            610..=616 => self.set_topic((id - 610) as u8),
            601..=606 => { c.size = (id - 600) as i32; c.pos = [None; widgets::COUNT]; self.rebuild_widgets() }
            900 => { c.colors = [None; 4]; self.fade_look() }
            361 => c.smart ^= true,
            411 => c.rec_sound ^= true,
            412 => return self.record(),
            413 => { let s = !c.wx_simple; self.set_wx(s) }
            620..=623 => { c.pet = (id - 620) as u8; self.sync_pet() }
            624 => c.pet_over ^= true,
            409 => { c.finder ^= true; self.sync_keys() }
            407 => c.game_mode ^= true,
            408 => { c.updates ^= true; self.update_in = 2 }
            342 => { c.anim ^= true; anim::ON.store(c.anim, Ordering::Relaxed) }
            _ => return,
        }
        self.cfg.save();
        // só redesenha tudo quando a aparência muda; o resto se atualizou acima
        match id {
            300..=310 | 406 | 601..=606 => { self.draw_bar(); self.paint_panel() }
            361 | 370..=382 | 360 | 401..=403 | 405 | 407..=409 | 411 | 413 | 501..=530 | 610..=616 | 620..=624 => self.paint_panel(),
            _ => self.refresh(),
        }
    }
}

fn battery() -> Option<(u8, bool)> {
    unsafe {
        let mut p: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut p) == 0 || p.BatteryFlag & 128 != 0 || p.BatteryLifePercent > 100 { return None }
        Some((p.BatteryLifePercent, p.ACLineStatus == 1))
    }
}

// ------------------------------------------------------------------ registro
fn autostart_get() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), wide("MyWin").as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0 }
}
/// Se a inicialização está ligada, mantém o registro apontando para este executável.
fn autostart_fix() {
    if autostart_get() { autostart_set(true) }
}
fn autostart_set(on: bool) {
    let (k, n) = (wide(RUN_KEY), wide("MyWin"));
    unsafe {
        if !on { RegDeleteKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr()); return }
        let Ok(exe) = std::env::current_exe() else { return };
        let v = wide(&format!("\"{}\"", exe.display()));
        RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), REG_SZ, v.as_ptr() as _, v.len() as u32 * 2);
    }
}

// ------------------------------------------------------------------- bandeja
/// Janelinha pixelada 32x32, usada na bandeja e na barra.
pub fn logo() -> Vec<u32> {
    let mut px = vec![0u32; 32 * 32];
    for y in 3..29usize { for x in 3..29usize {
        let bar = x == 15 || x == 16 || y == 15 || y == 16;
        let c = match (x < 15, y < 15) { (true, true) => 0xFFFCC25C, (false, true) => 0xFFF5736A, (true, false) => 0xFF5CC8C0, _ => 0xFFB48CFF };
        px[y * 32 + x] = if bar { 0 } else { c };
    } }
    px
}

fn tray_icon() -> HICON {
    let px = logo();
    unsafe {
        let dc = GetDC(null_mut());
        let (color, bits) = dib(dc, 32, 32);
        ReleaseDC(null_mut(), dc);
        if color.is_null() { return LoadIconW(null_mut(), IDI_APPLICATION) }
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits, px.len());
        let mask = CreateBitmap(32, 32, 1, 1, null());
        let ii = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let ic = CreateIconIndirect(&ii);
        DeleteObject(mask as _);
        DeleteObject(color as _);
        ic
    }
}

fn tray(hwnd: HWND, msg: u32) {
    unsafe {
        let mut n: NOTIFYICONDATAW = std::mem::zeroed();
        n.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        n.hWnd = hwnd;
        n.uID = 1;
        if msg == NIM_ADD {
            n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            n.uCallbackMessage = WM_TRAY;
            n.hIcon = tray_icon();
            for (a, b) in n.szTip.iter_mut().zip(wide("MyWin")) { *a = b }
        }
        Shell_NotifyIconW(msg, &n);
        if !n.hIcon.is_null() { DestroyIcon(n.hIcon); }
    }
}

fn popup(hwnd: HWND, items: &[(usize, String, bool)]) -> usize {
    unsafe {
        let m = CreatePopupMenu();
        for (id, s, on) in items {
            if *id == 0 { AppendMenuW(m, MF_SEPARATOR, 0, null()); } else { AppendMenuW(m, if *on { MF_CHECKED } else { 0 }, *id, wide(s).as_ptr()); }
        }
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, null()) as usize;
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(m);
        id
    }
}

fn menu(hwnd: HWND) {
    let Some(c) = with(|a| a.cfg.clone()) else { return };
    let mut v = vec![(1, "Personalizar...".to_string(), false), (8, "Buscar app, jogo ou arquivo".into(), false), (0, String::new(), false), (5, "Wi-Fi, som e bateria\tWin+A".into(), false), (6, "Notificações e calendário\tWin+N".into(), false), (0, String::new(), false)];
    for (i, t) in THEMES.iter().enumerate() { v.push((100 + i, t.name.into(), c.theme == i)) }
    v.extend([(0, String::new(), false), (200, "Pixel".into(), !c.glass), (201, "Glass".into(), c.glass), (0, String::new(), false),
        (320, "Barra do MyWin".into(), c.bar), (405, "Wallpaper parado".into(), c.still), (999, "Sair".into(), false)]);
    if let Some(Some(f)) = with(|a| a.fresh.clone()) { v.insert(1, (7, format!("Baixar o MyWin {f}"), false)) }
    match popup(hwnd, &v) {
        0 => {}
        1 => open_panel(),
        8 => open_finder(false),
        5 => bar_click(Hit::Quick),
        6 => bar_click(Hit::Bell),
        7 => launch(update::SITE),
        999 => { unsafe { DestroyWindow(hwnd) }; }
        id => { with(|a| a.command(id)); }
    }
}

// -------------------------------------------------------------------- painel
fn open_panel() {
    let Some((open, look)) = with(|a| (a.panel.as_ref().map(|p| p.hwnd), a.cfg.look())) else { return };
    unsafe {
        if let Some(h) = open { if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); } bar::activate(h); return }
        let dpi = GetDpiForSystem();
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut r = RECT { left: 0, top: 0, right: ui::W * dpi as i32 / 96, bottom: ui::H * dpi as i32 / 96 };
        AdjustWindowRectExForDpi(&mut r, style, 0, 0, dpi);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let mut wa: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut _ as _, 0);
        let (x, y) = (wa.left + (wa.right - wa.left - w) / 2, (wa.top + (wa.bottom - wa.top - h) / 2).max(wa.top));
        let hwnd = CreateWindowExW(0, wide("MyWinPanel").as_ptr(), wide("MyWin").as_ptr(), style, x, y, w, h, null_mut(), null_mut(), hinst(), null());
        if hwnd.is_null() { return }
        let dark = 1i32;
        DwmSetWindowAttribute(hwnd, 20, &dark as *const _ as _, 4);
        SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, tray_icon() as LPARAM);
        with(|a| { a.panel = Some(Panel::new(hwnd, dpi, look)); a.paint_panel() });
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
}

fn pick_files(owner: HWND, filter: &str, many: bool) -> Vec<String> {
    let mut b = vec![0u16; 32768];
    let filter: Vec<u16> = filter.encode_utf16().collect();
    let ok = unsafe {
        let mut o: OPENFILENAMEW = std::mem::zeroed();
        o.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        o.hwndOwner = owner;
        o.lpstrFilter = filter.as_ptr();
        o.lpstrFile = b.as_mut_ptr();
        o.nMaxFile = b.len() as u32;
        o.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_NODEREFERENCELINKS | if many { OFN_ALLOWMULTISELECT } else { 0 };
        GetOpenFileNameW(&mut o) != 0
    };
    if !ok { return vec![] }
    // um arquivo: o caminho; vários: a pasta e depois os nomes
    let v: Vec<String> = b.split(|&c| c == 0).take_while(|s| !s.is_empty()).map(String::from_utf16_lossy).collect();
    if v.len() > 1 { let d = std::path::Path::new(&v[0]); v[1..].iter().map(|f| d.join(f).to_string_lossy().into_owned()).collect() } else { v }
}
fn pick_app(owner: HWND) {
    let Some(f) = pick_files(owner, "Apps e atalhos\0*.exe;*.lnk;*.url;*.bat\0Todos os arquivos\0*.*\0\0", false).pop() else { return };
    let p = bar::make_pin(std::path::Path::new(&f));
    with(|a| a.add_pin(p));
}

unsafe extern "system" fn panel_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (x, y) = ((l & 0xFFFF) as i16 as i32, (l >> 16 & 0xFFFF) as i16 as i32);
    match m {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            with(|a| if let Some(p) = &a.panel {
                let info = bmi(p.cv.w, p.cv.h);
                SetDIBitsToDevice(dc, 0, 0, p.cv.w as u32, p.cv.h as u32, 0, 0, 0, p.cv.h as u32, p.cv.px.as_ptr() as _, &info, DIB_RGB_COLORS);
            });
            EndPaint(h, &ps);
            0
        }
        WM_SETCURSOR if (l & 0xFFFF) as u32 == HTCLIENT => {
            let hand = with(|a| a.panel.as_ref().is_some_and(|p| p.hover.is_some())).unwrap_or(false);
            SetCursor(LoadCursorW(null_mut(), if hand { IDC_HAND } else { IDC_ARROW }));
            1
        }
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
            with(|a| {
                let Some(p) = a.panel.as_mut() else { return };
                // o movimento só anota o ponto; quem aplica é o próximo quadro, uma vez só
                if p.drag.is_some() { a.slide_to = Some((x, y)); return a.kick() }
                let n = p.at(x, y).map(|q| q.0);
                if n != p.hover { p.hover = n; a.paint_panel() }
            });
            0
        }
        WM_MOUSELEAVE => { with(|a| if let Some(p) = a.panel.as_mut() { p.hover = None; a.paint_panel() }); 0 }
        WM_LBUTTONDOWN => {
            let Some(Some((act, r))) = with(|a| a.panel.as_ref().and_then(|p| p.at(x, y))) else { return 0 };
            match act {
                Act::Slide(_) | Act::Sv | Act::Hue => { SetCapture(h); with(|a| { if let Some(p) = a.panel.as_mut() { p.drag = Some((act, r)) } a.slide(x, y) }); }
                Act::City => city_dialog(),
                Act::Site => launch(update::SITE),
                Act::NewLayout => open_ask(ask::Kind::Layout, "", 0),
                Act::AddApp => pick_app(h),
                Act::Auto => { autostart_set(!autostart_get()); with(|a| a.paint_panel()); }
                Act::Quit => { if let Some(main) = with(|a| a.main) { DestroyWindow(main); } }
                _ => { with(|a| a.act(act)); }
            }
            0
        }
        WM_LBUTTONUP => { ReleaseCapture(); 0 }
        WM_CAPTURECHANGED => { with(|a| if let Some((x, y)) = a.slide_to.take() { a.slide(x, y) }); with(|a| if let Some(p) = a.panel.as_mut() { let d = p.drag.take(); if let Some((q, _)) = d { a.cfg.save(); if matches!(q, Act::Slide(3)) { a.sync_frame() } } }); 0 }
        WM_PAGE => { with(|a| a.act(Act::Page(w.min(7)))); 0 }
        WM_DESTROY => { with(|a| a.panel = None); 0 }
        _ => DefWindowProcW(h, m, w, l),
    }
}

// --------------------------------------------------------------------- barra
pub fn drag_over(x: i32, y: i32, _first: bool) {
    let now = unsafe { GetTickCount64() };
    if with(|a| a.shelf_at(x, y)) == Some(true) {
        if drop::OUT.load(Ordering::Relaxed) { return } // saiu daqui mesmo
        with(|a| { if let Some(n) = &mut a.notch { n.big = true; n.outside = 0 } a.set_tab(notch::FILES) });
        return;
    }
    let go = with(|a| {
        let hit = a.bar_at(x, y);
        a.hover_bar(hit);
        // várias janelas: abre as miniaturas para escolher
        if let Some(Hit::App(i)) = hit { if a.bar.as_ref().is_some_and(|b| b.items.get(i).is_some_and(|q| q.wins.len() > 1)) && a.preview.as_ref().map(|p| p.app) != Some(i) { a.show_preview(i) } }
        let w = a.drag_window(x, y);
        match (w, a.hold) {
            (Some(w), Some((h, t))) if w == h => if now - t > 450 { a.hold = Some((w, now - 250)); return Some(w) },
            (Some(w), _) => a.hold = Some((w, now)),
            _ => a.hold = None,
        }
        None
    }).flatten();
    // repete a cada 200 ms até a janela chegar ao primeiro plano
    if let Some(w) = go { if unsafe { GetForegroundWindow() } as isize != w { bar::activate(w as HWND) } }
}
pub fn drag_end() { with(|a| { a.hold = None; a.hover_bar(None); if let Some(mut p) = a.preview.take() { p.close() } }); }
pub fn can_drop(x: i32, y: i32) -> bool {
    if with(|a| a.shelf_at(x, y)) == Some(true) { return !drop::OUT.load(Ordering::Relaxed) }
    with(|a| match a.bar_at(x, y) { Some(Hit::App(i)) => a.bar.as_ref().is_some_and(|b| b.items.get(i).is_some_and(|q| !q.uwp && !q.exe.is_empty() && !q.exe.starts_with("pwa:"))), _ => false }).unwrap_or(false)
}
/// Soltar arquivos em um app abre os arquivos com ele, sem mover nem copiar nada.
pub fn dropped(x: i32, y: i32, files: Vec<String>) {
    if with(|a| a.shelf_at(x, y)) == Some(true) {
        with(|a| { for f in files { if !a.cfg.shelf.contains(&f) { a.cfg.shelf.insert(0, f) } } a.cfg.shelf.truncate(30); a.cfg.save(); a.wake_notch() });
        return;
    }
    let exe = with(|a| match a.bar_at(x, y)? { Hit::App(i) => a.bar.as_ref()?.items.get(i).filter(|q| !q.uwp && !q.exe.starts_with("pwa:")).map(|q| q.exe.clone()), _ => None }).flatten();
    let Some(exe) = exe.filter(|e| !e.is_empty()) else { return };
    let args = files.iter().map(|f| format!("\"{f}\"")).collect::<Vec<_>>().join(" ");
    unsafe { ShellExecuteW(null_mut(), null(), wide(&exe).as_ptr(), wide(&args).as_ptr(), null(), SW_SHOWNORMAL) };
}

unsafe extern "system" fn peek_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (x, y) = ((l & 0xFFFF) as i16 as i32, (l >> 16 & 0xFFFF) as i16 as i32);
    let hover = |n: Option<(usize, bool)>| { with(|a| { let k = a.look; if let Some(p) = a.preview.as_mut() { if p.hover != n { p.hover = n; p.paint(&k); InvalidateRect(h, null(), 0); } } }); };
    match m {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            with(|a| if let Some(p) = a.preview.as_ref().filter(|p| p.hwnd == h) {
                let info = bmi(p.cv.w, p.cv.h);
                SetDIBitsToDevice(dc, 0, 0, p.cv.w as u32, p.cv.h as u32, 0, 0, 0, p.cv.h as u32, p.cv.px.as_ptr() as _, &info, DIB_RGB_COLORS);
            });
            EndPaint(h, &ps);
            0
        }
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
            hover(with(|a| a.preview.as_ref().and_then(|p| p.at(x, y))).flatten());
            0
        }
        WM_MOUSELEAVE => { hover(None); 0 }
        WM_LBUTTONUP | WM_MBUTTONUP => {
            let q = with(|a| a.preview.as_ref().and_then(|p| { let (i, c) = p.at(x, y)?; Some((*p.wins.get(i)? as HWND, c)) })).flatten();
            if let Some((win, cross)) = q {
                with(|a| if let Some(mut p) = a.preview.take() { p.close() });
                if cross || m == WM_MBUTTONUP { bar::close(win) } else { focus_window(win) }
            }
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

type Audio = (Option<(i32, bool)>, Option<Vec<sys::Chan>>);
/// Programas de um arranjo esperando para abrir.
static OPEN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(vec![]);
static OUTS: std::sync::Mutex<Option<Vec<sys::Out>>> = std::sync::Mutex::new(None);
static AUDIO: std::sync::Mutex<Option<Audio>> = std::sync::Mutex::new(None);
/// Consultar o som leva de 5 a 80 ms; aqui isso não segura a animação. Recebe true para reler também os canais.
fn audio_thread(main: isize) -> std::sync::mpsc::Sender<bool> {
    let (tx, rx) = std::sync::mpsc::channel::<bool>();
    std::thread::spawn(move || {
        unsafe { OleInitialize(null()) };
        while let Ok(mut mix) = rx.recv() {
            while let Ok(m) = rx.try_recv() { mix |= m }
            let v = sys::volume();
            let m = mix.then(sys::sessions);
            if mix { *OUTS.lock().unwrap() = Some(sys::outputs()) }
            let mut q = AUDIO.lock().unwrap();
            let old = q.take().and_then(|o| o.1);
            *q = Some((v, m.or(old)));
            drop(q);
            unsafe { PostMessageW(main as HWND, WM_AUDIO, 0, 0) };
        }
    });
    tx
}

fn launch(path: &str) { launch_with(path, "") }
fn launch_with(path: &str, args: &str) {
    if path.is_empty() { return }
    let dir = std::path::Path::new(path).parent().map(|p| wide(&p.to_string_lossy())).unwrap_or_else(|| wide(""));
    let args_w = wide(args);
    with(|a| a.launch_at = unsafe { GetTickCount64() });
    bar::close_start();
    bar::claim();
    unsafe { ShellExecuteW(null_mut(), null(), wide(path).as_ptr(), if args.is_empty() { null() } else { args_w.as_ptr() }, dir.as_ptr(), SW_SHOWNORMAL) };
}

/// Traz a janela para a frente e confere logo depois se ela veio mesmo.
fn focus_window(w: HWND) {
    bar::trace("clique em", w);
    let wait = with(|a| a.bar.is_some()).unwrap_or(false) && bar::close_start();
    if !wait { bar::activate(w) }
    with(|a| { a.newborn = Some((w as isize, 0, unsafe { GetTickCount64() })); a.start_wait = wait; if a.bar.is_some() { unsafe { SetTimer(a.main, HOT, if wait { 20 } else { 120 }, None) }; } });
}

fn bar_click(hit: Hit) {
    match hit {
        Hit::Start => bar::keys(&[VK_LWIN]),
        Hit::Quick => bar::keys(&[VK_LWIN, b'A' as u16]),
        Hit::Clock => bar::keys(&[VK_LWIN, b'N' as u16]),
        Hit::Desk => bar::keys(&[VK_LWIN, b'D' as u16]),
        Hit::Tray => { with(|a| a.open_tray()); }
        Hit::Bell => { with(|a| { a.news = false; a.wake_notch() }); bar::keys(&[VK_LWIN, b'N' as u16]) }
        Hit::App(i) => {
            let Some(Some((it, active))) = with(|a| a.bar.as_ref().and_then(|b| Some((b.items.get(i)?.clone(), b.active)))) else { return };
            // o destaque da barra pode estar um instante atrasado; minimizar por engano parece "abrir por baixo"
            let front = unsafe { GetForegroundWindow() } as isize;
            let active = if front == 0 { active } else { front };
            match it.wins.iter().position(|&w| w == active && unsafe { IsIconic(w as HWND) } == 0) {
                _ if it.wins.is_empty() => { with(|a| { if let Some(b) = a.bar.as_mut() { b.hop(i); b.moving = true } a.kick() }); launch(&it.path) }
                Some(_) if it.wins.len() == 1 => { with(|a| a.newborn = None); bar::minimize(active as HWND) },
                // várias janelas: mostra as miniaturas para escolher, como no Windows
                None if it.wins.len() == 1 => focus_window(it.wins[0] as HWND),
                _ => { with(|a| a.show_preview(i)); }
            }
        }
    }
}

fn open_new(hit: Hit) {
    let Hit::App(i) = hit else { return };
    if let Some(Some(p)) = with(|a| a.bar.as_ref().and_then(|b| b.items.get(i).filter(|q| !q.uwp).map(|q| q.path.clone()))) { launch(&p) }
}

fn bar_menu(hit: Hit) {
    with(|a| if let Some(mut p) = a.preview.take() { p.close() });
    if hit == Hit::Start { return bar::keys(&[VK_LWIN, b'X' as u16]) }
    let Some(main) = with(|a| a.main) else { return };
    let Hit::App(i) = hit else {
        match popup(main, &[(5, "Wi-Fi, som e bateria\tWin+A".into(), false), (6, "Notificações e calendário\tWin+N".into(), false), (3, "Ícones ocultos".into(), false), (0, String::new(), false),
            (4, "Mostrar área de trabalho\tWin+D".into(), false), (7, "Gerenciador de Tarefas\tCtrl+Shift+Esc".into(), false), (0, String::new(), false),
            (1, "Personalizar...".into(), false), (2, "Voltar para a barra do Windows".into(), false)]) { 1 => open_panel(), 3 => bar_click(Hit::Tray), 4 => bar_click(Hit::Desk), 5 => bar_click(Hit::Quick), 6 => bar_click(Hit::Bell), 7 => bar::keys(&[VK_CONTROL, VK_SHIFT, VK_ESCAPE]), 2 => { with(|a| a.command(320)); } _ => {} }
        return;
    };
    let Some(Some(it)) = with(|a| a.bar.as_ref().and_then(|b| b.items.get(i).cloned())) else { return };
    let mut v = vec![];
    if !it.uwp { v.push((1, if it.wins.is_empty() { "Abrir" } else { "Abrir outra janela" }.to_string(), false)) }
    if it.pin.is_some() { v.push((2, "Desafixar da barra".into(), false)) } else if !it.uwp { v.push((3, "Fixar na barra".into(), false)) }
    if !it.wins.is_empty() { v.push((4, if it.wins.len() == 1 { "Fechar janela" } else { "Fechar todas as janelas" }.into(), false)) }
    v.extend([(0, String::new(), false), (5, "Personalizar...".into(), false)]);
    match popup(main, &v) {
        1 => launch(&it.path),
        2 => { with(|a| { if let Some(p) = a.cfg.pins.as_mut() { p.retain(|p| p.path != it.path) } a.cfg.save(); a.update_bar(true); a.paint_panel() }); }
        3 => { with(|a| a.add_pin(config::Pin { path: it.path.clone(), exe: it.exe.clone(), name: it.name.clone() })); }
        4 => for w in &it.wins { bar::close(*w as HWND) },
        5 => open_panel(),
        _ => {}
    }
}

unsafe extern "system" fn bar_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let at = || { let mut p = POINT { x: 0, y: 0 }; GetCursorPos(&mut p); with(|a| a.bar.as_ref().and_then(|b| b.hit(p.x))).flatten() };
    match m {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
            let q = at();
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            with(|a| {
                if a.press.is_some() { a.drag_pin(p.x) } else { a.hover_bar(q) }
                if a.preview.is_none() { SetTimer(a.main, PEEK, 100, None); }
            });
            0
        }
        WM_MOUSELEAVE => { with(|a| a.hover_bar(None)); 0 }
        WM_LBUTTONDOWN => {
            if let Some(q) = at() { let mut p = POINT { x: 0, y: 0 }; GetCursorPos(&mut p); SetCapture(h); with(|a| a.press = Some((q, p.x, false))); }
            0
        }
        WM_LBUTTONUP => {
            let p = with(|a| a.press.take()).flatten();
            ReleaseCapture();
            match p {
                Some((_, _, true)) => { with(|a| { a.cfg.save(); a.paint_panel() }); }
                Some((q, _, _)) if at() == Some(q) => if w & MK_SHIFT as usize != 0 { open_new(q) } else {
                    with(|a| if let Some(mut p) = a.preview.take() { p.close(); a.wait = 0; KillTimer(a.main, PEEK); });
                    bar_click(q)
                },
                _ => {}
            }
            0
        }
        WM_CAPTURECHANGED => { with(|a| a.press = None); 0 }
        WM_MBUTTONUP => { if let Some(q) = at() { open_new(q) } 0 }
        WM_MOUSEWHEEL if at() == Some(Hit::Quick) => {
            let n = wheel(w, 0);
            if n == 0 { return 0 }
            if let Some((v, _)) = sys::volume() { sys::set_volume(v + n * 4); }
            with(|a| { let v = sys::volume(); if let Some(b) = a.bar.as_mut() { b.vol = v } a.draw_bar(); let dpi = a.dpi(); let k = a.look; if let Some(b) = &mut a.bar { b.tooltip(&k, dpi) } });
            0
        }
        WM_RBUTTONUP => { bar_menu(at().unwrap_or(Hit::Clock)); 0 }
        _ => DefWindowProcW(h, m, w, l),
    }
}

unsafe extern "system" fn notch_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let cur = || { let mut p = POINT { x: 0, y: 0 }; GetCursorPos(&mut p); p };
    match m {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_MOUSEMOVE => {
            let p = cur();
            // puxar um arquivo da prateleira para fora
            let out = with(|a| {
                let n = a.notch.as_mut()?;
                let (q, x, y) = n.press?;
                if (x - p.x).abs() + (y - p.y).abs() <= 6 { return None }
                let f = match q { Hot::Shot(i) => a.shots.get(i).map(|s| s.path.clone()), Hot::Row(i) if n.tab == notch::FILES => a.cfg.shelf.get(i).cloned(), _ => None };
                if f.is_some() { n.press = None; a.used = true }
                f
            }).flatten();
            if let Some(f) = out { ReleaseCapture(); drop::carry(h, &f); return 0 }
            with(|a| {
                let Some(n) = &mut a.notch else { return };
                if n.press.is_some_and(|q| (q.1 - p.x).abs() + (q.2 - p.y).abs() > 6) { return }
                if let Some(q) = n.drag { return a.notch_drag(q, p.x) }
                let q = n.at(p.x, p.y).map(|q| q.0);
                if q != n.hover || !n.big { n.hover = q; a.wake_notch() }
            });
            0
        }
        WM_LBUTTONDOWN => {
            let p = cur();
            if let Some(Some((q, _))) = with(|a| a.notch.as_ref().and_then(|n| n.at(p.x, p.y))) {
                SetCapture(h);
                with(|a| if let Some(n) = &mut a.notch { n.press = Some((q, p.x, p.y)) });
                if matches!(q, Hot::Seek | Hot::Vol | Hot::Chan(_)) { with(|a| { if let Some(n) = &mut a.notch { n.drag = Some(q); n.press = None } a.notch_drag(q, p.x) }); }
            }
            0
        }
        WM_LBUTTONUP => {
            let p = cur();
            let (drag, hit, tab) = with(|a| a.notch.as_mut().map(|n| { let s = n.press.take().map(|q| q.0); (n.drag.take(), n.at(p.x, p.y).map(|q| q.0).filter(|q| s == Some(*q)), n.tab) })).flatten().unwrap_or((None, None, 0));
            ReleaseCapture();
            if let Some(q) = drag {
                with(|a| if q == Hot::Seek { let v = a.notch.as_ref().map_or(0.0, |n| n.along(q, p.x)); let len = a.media.as_ref().map_or(0.0, |m| m.len); let _ = a.player.send(media::Cmd::Seek(v as f64 * len)); } else { a.draw_bar() });
                return 0;
            }
            let send = |c| { with(|a| { let _ = a.player.send(c); }); };
            if hit.is_some() || drag.is_some() { with(|a| a.used = true); }
            match hit {
                Some(Hot::Play) => send(media::Cmd::Toggle),
                Some(Hot::Next) => send(media::Cmd::Next),
                Some(Hot::Prev) => send(media::Cmd::Prev),
                Some(Hot::Mute) => { if let Some((_, m)) = sys::volume() { sys::set_mute(!m) } with(|a| a.check_volume()); }
                Some(Hot::Net) => bar::keys(&[VK_LWIN, b'A' as u16]),
                Some(Hot::Bell) => { with(|a| a.news = false); bar::keys(&[VK_LWIN, b'N' as u16]) }
                Some(Hot::Rec) => { with(|a| a.record()); }
                Some(Hot::Gear) => { open_panel(); with(|a| if a.fresh.is_some() { a.act(Act::Page(7)) }); }
                // o som muda na hora; a lista confirma logo depois
                Some(Hot::Out(i)) => { with(|a| { if let Some(o) = a.outs.get(i).cloned() { if sys::set_output(&o) { for (j, q) in a.outs.iter_mut().enumerate() { q.on = i == j } } } a.ask_audio(true); a.wake_notch() }); }
                Some(Hot::Tab(i)) => { with(|a| a.set_tab(i)); }
                Some(Hot::Shot(i)) => { with(|a| if let Some(s) = a.shots.get(i) { shots::full(a.main as isize, WM_SHOTS, s.path.clone()) }); }
                Some(Hot::Pin(i)) => { with(|a| a.pin_clip(i)); }
                Some(Hot::Del(i)) => { with(|a| a.notch_del(i)); }
                Some(Hot::Quiet(i)) => { with(|a| { if let Some(c) = a.mix.get_mut(i) { c.mute ^= true; sys::set_session(&c.exe, None, Some(c.mute)) } a.wake_notch() }); }
                Some(Hot::Row(i)) => match tab {
                    1 => if let Some(Some(id)) = with(|a| a.notes.get(i).map(|n| n.aumid.clone())) { if !id.is_empty() { launch(&format!("shell:AppsFolder\\{id}")) } },
                    3 => if let Some(Some(f)) = with(|a| a.cfg.shelf.get(i).cloned()) { launch(&f) },
                    4 => if let Some(Some((s, m))) = with(|a| a.clips.get(i).cloned().map(|s| (s, a.main))) { s.put(m) },
                    _ => {}
                },
                Some(Hot::Btn(i)) => match (tab, i) {
                    (1, 0) if with(|a| !a.notes.is_empty()) == Some(true) => { with(|a| { a.notes.clear(); a.wake_notch() }); send(media::Cmd::Clear) }
                    (1, _) => bar::keys(&[VK_LWIN, b'N' as u16]),
                    (2, _) => launch("ms-settings:sound"),
                    (3, _) => { with(|a| { a.cfg.shelf.clear(); a.cfg.save(); a.wake_notch() }); }
                    (4, 0) if with(|a| !a.cfg.clip) == Some(true) => { with(|a| a.set_clip(true)); }
                    (4, 0) => open_finder(true),
                    // os fixados ficam
                    (4, 1) => { with(|a| { a.clips.retain(|c| c.pin); a.wake_notch() }); }
                    (5, i) => ask_dialog([5, 15, 30, 60, 120][i.min(4)]),
                    _ => {}
                },
                _ => {}
            }
            0
        }
        WM_CAPTURECHANGED => { with(|a| if let Some(n) = &mut a.notch { n.drag = None; n.press = None }); 0 }
        WM_MOUSEWHEEL if with(|a| a.notch.as_ref().is_some_and(|n| n.big && n.tab > 0)) == Some(true) => {
            let turn = wheel(w, 90);
            if turn == 0 { return 0 }
            with(|a| {
                let Some(n) = &mut a.notch else { return };
                let c = [0, a.notes.len(), a.mix.len(), a.cfg.shelf.len(), a.clips.len(), a.cfg.reminders.len()][n.tab];
                let up = turn > 0;
                let step = |v: usize, max: usize| if up { v.saturating_sub(1) } else { (v + 1).min(max) };
                if n.tab == 4 && matches!(n.hover, Some(Hot::Shot(_))) { n.shot0 = step(n.shot0, a.shots.len().saturating_sub(notch::SHOTS)) }
                else { n.top = step(n.top, c.saturating_sub(notch::rows(n.tab, !a.shots.is_empty()))) }
                a.wake_notch()
            });
            0
        }
        WM_MOUSEWHEEL => {
            let n = wheel(w, 0);
            if n == 0 { return 0 }
            if let Some((v, _)) = sys::volume() { sys::set_volume(v + n * 4); }
            with(|a| a.check_volume());
            0
        }
        WM_RBUTTONUP => { open_panel(); 0 }
        _ => DefWindowProcW(h, m, w, l),
    }
}

// ------------------------------------------------------------ janela da cidade
fn city_dialog() { let c = with(|a| a.cfg.city.clone()).unwrap_or_default(); open_ask(ask::Kind::City, &c, 0) }
fn ask_dialog(min: u64) { if min == 0 { open_ask(ask::Kind::Task, "", 0) } else { open_ask(ask::Kind::Remind, "", ask::TIMES.iter().position(|t| t.0 == min).unwrap_or(1)) } }

fn open_ask(kind: ask::Kind, text: &str, chip: usize) {
    unsafe {
        if let Some(h) = with(|a| a.ask.take().map(|q| q.hwnd)).flatten() { DestroyWindow(h); }
        let d = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, wide("MyWinAsk").as_ptr(), wide("MyWin").as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), hinst(), null());
        if d.is_null() { return }
        with(|a| {
            let Some(m) = a.mons.iter().find(|m| m.primary).or(a.mons.first()).copied() else { return };
            a.ask = Some(ask::Ask::new(d, kind, text, chip, m.dpi, m.rc));
            a.draw_ask(0.0);
            a.kick()
        });
        ShowWindow(d, SW_SHOW);
        bar::activate(d);
        SetTimer(d, 1, 530, None);
    }
}

/// Confirma o que foi digitado.
fn ask_submit() {
    let Some(Some((kind, s, chip, busy))) = with(|a| a.ask.as_ref().map(|q| (q.kind, q.value(), q.chip, q.busy || q.closing))) else { return };
    if busy { return }
    with(|a| {
        let empty = s.is_empty() && kind != ask::Kind::Remind;
        let Some(q) = &mut a.ask else { return };
        q.moving = true;
        if empty { q.note = "Escreva alguma coisa primeiro.".into(); return a.kick() }
        let (day, row) = (q.day, q.row);
        let event = (kind == ask::Kind::Event).then(|| { let (h, m, t) = daily::split_time(&s); (daily::to_unix(day, h, m), if t.is_empty() { "Compromisso".to_string() } else { t }) });
        if event.as_ref().is_some_and(|e| e.0 <= unix()) { q.note = "Esse horário já passou. Escreva outro, como 18:30.".into(); return a.kick() }
        if kind == ask::Kind::City { q.note = "Buscando...".into(); q.busy = true } else { q.closing = true }
        match kind {
            ask::Kind::City => {
                let main = a.main as isize;
                let s = s.clone();
                std::thread::spawn(move || { *CITY.lock().unwrap() = Some(weather::find_city(&s)); unsafe { PostMessageW(main as HWND, WM_CITY, 0, 0) }; });
            }
            ask::Kind::Task => { a.cfg.tasks.push((false, s.clone())); a.task_from = a.cfg.tasks.len().saturating_sub(widgets::TASKS); a.cfg.save(); a.draw_kind(5) }
            ask::Kind::Event => if let Some(e) = event { a.cfg.reminders.push(e); a.cfg.reminders.sort_by_key(|r| r.0); a.cfg.save(); a.draw_kind(7); a.wake_notch() },
            ask::Kind::Note => {
                match row.and_then(|r| a.cfg.stickies.get_mut(r)) { Some(q) => *q = s.clone(), None => { a.cfg.stickies.insert(0, s.clone()); a.daily.note_from = 0 } }
                a.cfg.save();
                a.draw_kind(9)
            }
            // só o nome repetido é trocado; o resto fica
            ask::Kind::Layout => {
                let slots = a.bar.as_ref().map(|b| arrange::capture(&b.items)).unwrap_or_default();
                a.cfg.layouts.retain(|l| l.name != s);
                a.cfg.layouts.push(arrange::Layout { name: s.clone(), slots });
                if a.cfg.layouts.len() > 6 { a.cfg.layouts.remove(0); }
                a.cfg.save();
                a.paint_panel()
            }
            ask::Kind::Remind => {
                a.cfg.reminders.push((unix() + ask::TIMES[chip.min(4)].0 * 60, if s.is_empty() { "Lembrete".into() } else { s.clone() }));
                a.cfg.reminders.sort_by_key(|r| r.0);
                a.cfg.save();
                a.draw_kind(7);
                a.wake_notch()
            }
        }
        a.kick()
    });
}

unsafe extern "system" fn ask_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let pt = || ((l & 0xFFFF) as i16 as i32, (l >> 16 & 0xFFFF) as i16 as i32);
    let edit = |f: &dyn Fn(&mut ask::Ask)| { with(|a| { if let Some(q) = &mut a.ask { f(q); q.moving = true } a.kick() }); };
    match m {
        WM_KEYDOWN => {
            let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
            match w as u16 {
                VK_ESCAPE => edit(&|q| q.closing = true),
                VK_RETURN => ask_submit(),
                VK_LEFT => edit(&|q| q.go(-1)),
                VK_RIGHT => edit(&|q| q.go(1)),
                VK_HOME => edit(&|q| q.go(-2)),
                VK_END => edit(&|q| q.go(2)),
                VK_DELETE => edit(&|q| q.erase(true)),
                VK_TAB => edit(&|q| q.chip = (q.chip + 1) % ask::TIMES.len()),
                0x41 if ctrl => edit(&|q| q.select()),
                0x56 if ctrl => if let Some(s) = clip::paste(h) { edit(&|q| q.insert(&s)) },
                _ => {}
            }
            0
        }
        WM_CHAR => {
            if w == 8 { edit(&|q| q.erase(false)) } else if w >= 32 && w != 127 { if let Some(c) = char::from_u32(w as u32) { edit(&|q| q.insert(&c.to_string())) } }
            0
        }
        // fora dos controles, a caixa pode ser arrastada
        WM_NCHITTEST => { let (x, y) = pt(); let mut r: RECT = std::mem::zeroed(); GetWindowRect(h, &mut r); if with(|a| a.ask.as_ref().and_then(|q| q.at(x - r.left, y - r.top))).flatten().is_some() { HTCLIENT as LRESULT } else { HTCAPTION as LRESULT } }
        WM_MOUSEMOVE => {
            let (x, y) = pt();
            let mut e = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut e);
            if with(|a| a.ask.as_ref().is_some_and(|q| q.at(x, y) != q.hover)) == Some(true) { edit(&|q| q.hover = q.at(x, y)) }
            0
        }
        WM_MOUSELEAVE => { edit(&|q| q.hover = None); 0 }
        WM_LBUTTONDOWN => {
            let (x, y) = pt();
            match with(|a| a.ask.as_ref().and_then(|q| q.at(x, y))).flatten() { Some(ask::Hit::Field) => edit(&|q| q.click(x)), Some(ask::Hit::Chip(i)) => edit(&|q| q.chip = i), _ => {} }
            0
        }
        WM_LBUTTONUP => {
            let (x, y) = pt();
            match with(|a| a.ask.as_ref().and_then(|q| q.at(x, y))).flatten() { Some(ask::Hit::Ok) => ask_submit(), Some(ask::Hit::Cancel) => edit(&|q| q.closing = true), _ => {} }
            0
        }
        WM_ENTERSIZEMOVE => { with(|a| if let Some(q) = &mut a.ask { q.held = true }); 0 }
        WM_EXITSIZEMOVE => { let mut r: RECT = std::mem::zeroed(); GetWindowRect(h, &mut r); edit(&|q| { q.held = false; q.x = r.left; q.y = r.top }); 0 }
        WM_TIMER => { edit(&|q| q.blink ^= true); 0 }
        WM_CLOSE => { edit(&|q| q.closing = true); 0 }
        _ => DefWindowProcW(h, m, w, l),
    }
}

unsafe extern "system" fn pet_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN => { with(|a| { if let Some(p) = &mut a.pet { p.poke() } SetTimer(a.main, PET, 15, None); }); 0 }
        WM_RBUTTONUP => { open_panel(); with(|a| a.act(Act::Page(6))); 0 }
        _ => DefWindowProcW(h, m, w, l),
    }
}

// ----------------------------------------------------------- lançador rápido
fn open_finder(clips: bool) {
    unsafe {
        // o mesmo atalho fecha
        if with(|a| a.finder.as_mut().is_some_and(|f| { let open = !f.closing; f.closing = true; f.moving = true; open })) == Some(true) { with(|a| a.kick()); return }
        if let Some(h) = with(|a| a.finder.take().map(|f| f.hwnd)).flatten() { DestroyWindow(h); }
        let d = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, wide("MyWinFind").as_ptr(), wide("MyWin").as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), hinst(), null());
        if d.is_null() { return }
        let (mut p, mut pick) = (POINT { x: 0, y: 0 }, None);
        GetCursorPos(&mut p);
        with(|a| {
            // abre no monitor em que a pessoa está
            pick = a.mons.iter().find(|m| p.x >= m.rc.left && p.x < m.rc.right && p.y >= m.rc.top && p.y < m.rc.bottom).or(a.mons.first()).copied();
            if let Some(m) = pick { a.finder = Some(finder::Finder::new(d, m.dpi, m.rc)); if let Some(f) = &mut a.finder { f.clips = clips; f.mouse = (p.x, p.y) } a.find(false) }
            if clips { return }
            if a.games.is_none() { games::scan(a.main as isize, WM_FEED, 3) }
            finder::scan(a.main as isize, WM_FIND);
        });
        ShowWindow(d, SW_SHOW);
        bar::activate(d);
        SetTimer(d, 1, 530, None);
    }
}
fn finder_go() {
    let Some(Some(f)) = with(|a| a.finder.as_ref().filter(|f| !f.closing).and_then(|f| f.list.get(f.sel).cloned())) else { return };
    with(|a| {
        if let finder::Do::Run(p, _) = &f.act {
            *a.cfg.uses.entry(p.clone()).or_insert(0) += 1;
            // guarda só o que mais se usa
            if a.cfg.uses.len() > 80 { if let Some(k) = a.cfg.uses.iter().filter(|q| q.0 != p).min_by_key(|q| *q.1).map(|q| q.0.clone()) { a.cfg.uses.remove(&k); } }
            a.cfg.save()
        }
        if let Some(q) = &mut a.finder { q.closing = true; q.moving = true }
        a.kick()
    });
    match f.act {
        finder::Do::Run(p, args) => launch_with(&p, &args),
        finder::Do::Copy(s) => if let Some(m) = with(|a| a.main) { clip::write(m, &s) },
        finder::Do::Web(q) => launch(&format!("https://www.google.com/search?q={}", q.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>())),
        finder::Do::Cmd(0) => open_panel(),
        finder::Do::Cmd(1) => ask_dialog(15),
        finder::Do::Cmd(2) => ask_dialog(0),
        finder::Do::Cmd(3) => { unsafe { windows_sys::Win32::System::Shutdown::LockWorkStation() }; }
        finder::Do::Cmd(4) => launch("ms-settings:"),
        finder::Do::Cmd(6) => { with(|a| a.record()); }
        finder::Do::Cmd(7) => open_ask(ask::Kind::Layout, "", 0),
        finder::Do::Cmd(8) => open_finder(true),
        finder::Do::Layout(n) => { with(|a| if let Some(i) = a.cfg.layouts.iter().position(|l| l.name == n) { a.arrange(i) }); }
        finder::Do::Cmd(_) => launch("shell:RecycleBinFolder"),
    }
}
unsafe extern "system" fn find_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // o texto mudou: procura de novo; o resto só redesenha
    let edit = |f: &dyn Fn(&mut finder::Finder)| { with(|a| { let Some(q) = &mut a.finder else { return }; if q.closing { return } let old = q.value(); f(q); q.moving = true; if q.value() != old { a.find(false) } a.kick() }); };
    match m {
        WM_KEYDOWN => {
            let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
            match w as u16 {
                VK_ESCAPE => edit(&|q| q.closing = true),
                VK_RETURN => finder_go(),
                VK_UP => edit(&|q| q.step(-1)),
                VK_DOWN | VK_TAB => edit(&|q| q.step(1)),
                VK_LEFT => edit(&|q| q.go(-1)),
                VK_RIGHT => edit(&|q| q.go(1)),
                VK_HOME => edit(&|q| q.go(-2)),
                VK_END => edit(&|q| q.go(2)),
                VK_DELETE => edit(&|q| q.erase(true)),
                0x41 if ctrl => edit(&|q| q.select()),
                0x56 if ctrl => if let Some(s) = clip::paste(h) { edit(&|q| q.insert(&s)) },
                _ => {}
            }
            0
        }
        WM_CHAR => {
            if w == 8 { edit(&|q| q.erase(false)) } else if w >= 32 && w != 127 { if let Some(c) = char::from_u32(w as u32) { edit(&|q| q.insert(&c.to_string())) } }
            0
        }
        WM_MOUSEMOVE => {
            // o Windows avisa "movimento" quando a janela se redesenha sob o mouse parado; isso não pode tirar a seleção das setas
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            if with(|a| a.finder.as_mut().is_some_and(|q| std::mem::replace(&mut q.mouse, (p.x, p.y)) != (p.x, p.y))) != Some(true) { return 0 }
            let y = (l >> 16 & 0xFFFF) as i16 as i32; if with(|a| a.finder.as_ref().and_then(|q| q.at(y).filter(|i| *i != q.sel))).flatten().is_some() { edit(&|q| if let Some(i) = q.at(y) { q.sel = i }) } 0 }
        WM_LBUTTONUP => { let y = (l >> 16 & 0xFFFF) as i16 as i32; if with(|a| a.finder.as_mut().is_some_and(|q| q.at(y).map(|i| q.sel = i).is_some())) == Some(true) { finder_go() } 0 }
        WM_MOUSEWHEEL => { let n = wheel(w, 60); if n != 0 { edit(&|q| q.step(-n)) } 0 }
        WM_TIMER => { edit(&|q| q.blink ^= true); 0 }
        // clicou fora: fecha
        WM_ACTIVATE if w & 0xFFFF == 0 => { edit(&|q| q.closing = true); 0 }
        WM_CLOSE => { edit(&|q| q.closing = true); 0 }
        _ => DefWindowProcW(h, m, w, l),
    }
}

// ------------------------------------------------------------------- janelas
unsafe extern "system" fn wall_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_ERASEBKGND => 1,
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            with(|a| if let Some(q) = a.walls.iter().find(|q| q.hwnd == h) { App::draw_wall(q, dc) });
            EndPaint(h, &ps);
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

/// Passos da rodinha: positivo sobe. O touchpad manda muitos movimentos pequenos; eles são somados até valer um passo inteiro.
/// `pause` é o tempo mínimo entre passos, em ms: o embalo do touchpad não atropela a lista.
fn wheel(w: WPARAM, pause: u64) -> i32 {
    thread_local!(static SUM: std::cell::Cell<(i32, u64, u64)> = const { std::cell::Cell::new((0, 0, 0)) });
    let d = (w >> 16) as u16 as i16 as i32;
    let t = unsafe { GetTickCount64() };
    let (mut sum, last, step) = SUM.get();
    // parou ou mudou de sentido: começa de novo
    if t - last > 300 || (sum ^ d) < 0 { sum = 0 }
    sum += d;
    let n = sum / WHEEL_DELTA as i32;
    if n == 0 { SUM.set((sum, t, step)); return 0 }
    if t - step < pause { SUM.set((0, t, step)); return 0 }
    SUM.set((sum % WHEEL_DELTA as i32, t, t));
    if pause > 0 { n.signum() } else { n }
}

unsafe extern "system" fn widget_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let cursor = || { let mut p = POINT { x: 0, y: 0 }; GetCursorPos(&mut p); p };
    match m {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_WINDOWPOSCHANGING => {
            // fica sempre abaixo das janelas normais
            let p = &mut *(l as *mut WINDOWPOS);
            if p.flags & SWP_NOZORDER == 0 { p.hwndInsertAfter = HWND_BOTTOM }
            0
        }
        WM_LBUTTONDOWN => {
            let p = cursor();
            SetCapture(h);
            with(|a| if let Some(i) = a.widgets.iter().position(|q| q.hwnd == h) { a.drag = Some((i, p.x - a.widgets[i].x, p.y - a.widgets[i].y, false)) });
            0
        }
        WM_MOUSEMOVE => {
            let p = cursor();
            let mut e = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut e);
            with(|a| if a.drag.is_none() { let s = a.spot_at(h, p.x, p.y); a.hover_widget(h, s) });
            with(|a| if let Some((i, dx, dy, moved)) = a.drag {
                let (x, y) = (p.x - dx, p.y - dy);
                if !a.cfg.lock && (moved || (x - a.widgets[i].x).abs() + (y - a.widgets[i].y).abs() > 4) { a.drag = Some((i, dx, dy, true)); a.drag_to(i, x, y) }
            });
            0
        }
        WM_LBUTTONUP => {
            let click = with(|a| {
                let (i, _, _, moved) = a.drag.take()?;
                let q = &a.widgets[i];
                if moved { a.cfg.pos[q.kind] = Some((q.x, q.y)); a.cfg.save(); return None }
                let p = cursor();
                Some((q.kind, a.spot_at(h, p.x, p.y)))
            }).flatten();
            ReleaseCapture();
            let no_city = with(|a| a.cfg.city.is_empty()) == Some(true);
            match click {
                Some((0, _)) => bar_click(Hit::Clock),
                Some((1, _)) if no_city => city_dialog(),
                Some((1, Some(widgets::Spot::Head))) => { with(|a| { let s = !a.cfg.wx_simple; a.set_wx(s); a.paint_panel() }); }
                Some((3, Some(widgets::Spot::Head))) => { with(|a| a.set_topic((a.cfg.topic + 1) % feeds::TOPICS.len() as u8)); }
                Some((3, Some(widgets::Spot::Item(i)))) => if let Some(Some(u)) = with(|a| a.heads.as_ref().and_then(|v| v.get(a.heads_from + i)).map(|n| n.link.clone())) { launch(&u) },
                Some((3, _)) if no_city && with(|a| a.cfg.topic == 1) == Some(true) => city_dialog(),
                Some((4, Some(widgets::Spot::Item(i)))) => { with(|a| { a.cfg.coins[i] = (a.cfg.coins[i] + 1) % feeds::COINS.len() as u8; a.cfg.save(); a.draw_kind(4) }); }
                Some((6, Some(widgets::Spot::Item(i)))) => {
                    let go = with(|a| {
                        if a.going.1 > 7 { return None } // clique repetido não abre duas vezes
                        let g = a.games.as_ref()?.get(a.games_from + i)?.clone();
                        a.going = (g.name.clone(), 10);
                        a.games_in = 30;
                        a.draw_kind(6);
                        Some(g)
                    }).flatten();
                    if let Some(g) = go { launch_with(&g.run, &g.args) }
                }
                Some((5, Some(widgets::Spot::Add))) => ask_dialog(0),
                Some((7, Some(widgets::Spot::Head))) => { with(|a| { a.daily.off = 0; a.draw_kind(7) }); }
                Some((7, Some(widgets::Spot::Item(i)))) => if let Some(Some(d)) = with(|a| daily::cell(daily::today(), a.daily.off, i)) {
                    if d >= daily::today() { open_ask(ask::Kind::Event, "", 0); with(|a| { if let Some(q) = &mut a.ask { q.day = d; q.head = format!("Dia {} de {}", d.2, widgets::MON[d.1 as usize - 1]) } a.draw_ask(0.0); a.kick() }); }
                },
                Some((8, Some(s))) => { with(|a| {
                    let (f, t) = (&mut a.daily.focus, unix());
                    match s { widgets::Spot::Item(0) => f.toggle(t), widgets::Spot::Item(_) => f.reset(), _ if !f.started(t) => { f.cycle(); a.cfg.focus_len = f.len; a.cfg.save() } _ => return }
                    a.draw_kind(8)
                }); }
                Some((9, Some(widgets::Spot::Add))) => open_ask(ask::Kind::Note, "", 0),
                Some((9, Some(widgets::Spot::Item(i)))) => if let Some(Some((r, s))) = with(|a| { let r = a.daily.note_from + i; a.cfg.stickies.get(r).map(|s| (r, s.clone())) }) { open_ask(ask::Kind::Note, &s, 0); with(|a| if let Some(q) = &mut a.ask { q.row = Some(r) }); },
                Some((9, Some(widgets::Spot::Del(i)))) => { with(|a| {
                    let r = a.daily.note_from + i;
                    if r < a.cfg.stickies.len() { a.cfg.stickies.remove(r); }
                    a.daily.note_from = a.daily.note_from.min(a.cfg.stickies.len().saturating_sub(widgets::NOTES));
                    a.cfg.save();
                    a.draw_kind(9)
                }); }
                Some((5, Some(s))) => { with(|a| {
                    match s {
                        widgets::Spot::Item(i) => if let Some(q) = a.cfg.tasks.get_mut(a.task_from + i) { q.0 ^= true },
                        widgets::Spot::Del(i) => { let i = a.task_from + i; if i < a.cfg.tasks.len() { a.cfg.tasks.remove(i); } a.task_from = a.task_from.min(a.cfg.tasks.len().saturating_sub(widgets::TASKS)) }
                        _ => {}
                    }
                    a.cfg.save();
                    a.draw_kind(5)
                }); }
                _ => {}
            }
            0
        }
        WM_MOUSELEAVE => { with(|a| a.hover_widget(h, None)); 0 }
        WM_MOUSEWHEEL => {
            let n = wheel(w, 140);
            if n == 0 { return 0 }
            let down = n < 0;
            let step = |v: usize, n: usize, show: usize| if down { (v + 1).min(n.saturating_sub(show)) } else { v.saturating_sub(1) };
            with(|a| match a.widgets.iter().find(|q| q.hwnd == h).map(|q| q.kind) {
                Some(3) => { let v = step(a.heads_from, a.heads.as_ref().map_or(0, |v| v.len()), widgets::NEWS); if v != a.heads_from { a.heads_from = v; a.draw_kind(3); a.fetch_photos() } }
                Some(5) => { let v = step(a.task_from, a.cfg.tasks.len(), widgets::TASKS); if v != a.task_from { a.task_from = v; a.draw_kind(5) } }
                Some(6) => { let v = step(a.games_from, a.games.as_ref().map_or(0, |v| v.len()), widgets::GAMES); if v != a.games_from { a.games_from = v; a.draw_kind(6) } }
                Some(7) => { let v = (a.daily.off - n).clamp(-12, 24); if v != a.daily.off { a.daily.off = v; a.draw_kind(7) } }
                Some(9) => { let v = step(a.daily.note_from, a.cfg.stickies.len(), widgets::NOTES); if v != a.daily.note_from { a.daily.note_from = v; a.draw_kind(9) } }
                _ => {}
            });
            0
        }
        WM_CAPTURECHANGED => { with(|a| a.drag = None); 0 }
        WM_RBUTTONUP => { if let Some(main) = with(|a| a.main) { menu(main) } 0 }
        _ => DefWindowProcW(h, m, w, l),
    }
}

unsafe extern "system" fn main_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    thread_local!(static TASKBAR: u32 = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) });
    thread_local!(static HOOK: u32 = unsafe { RegisterWindowMessageW(wide("SHELLHOOK").as_ptr()) });
    match m {
        WM_TIMER => { with(|a| match w { FRAME => a.frame(), PEEK => a.peek_tick(), TRAY => a.tray_tick(), HOT => a.hot_tick(), PET => a.pet_tick(), NOTCH => { a.notch_tick(); if a.probe > 0 { a.probe -= 1; a.check_volume() } } _ => a.tick() }); 0 }
        WM_ANIM => { anim::taken(); with(|a| if a.animating { a.animate() }); 0 }
        WM_SHOTS if w == 1 => {
            let Some((path, iw, ih, px)) = shots::FULL.lock().unwrap().take() else { return 0 };
            if clip::write_image(h, &path, iw, ih, &px) { with(|a| { if let (Some(i), Some(n)) = (a.shots.iter().position(|s| s.path == path), &mut a.notch) { n.flash = Some((i, 1.0)) } a.wake_notch() }); }
            0
        }
        WM_SHOTS => {
            if let Some((v, fresh)) = shots::NEW.lock().unwrap().take() { with(|a| { a.shots = v; if fresh { a.shot_at = unix(); let t = a.shot_at; a.clips.retain(|c| c.img.is_none() || t - c.at > 6); a.notch_event(Event::Shot) } else { a.wake_notch() } }); }
            0
        }
        WM_AUDIO => { with(|a| a.audio_in()); 0 }
        WM_HOTKEY => { if w == 2 { with(|a| a.record()); } else { open_finder(false) } 0 }
        WM_ROOM => { with(|a| { a.mons = desktop::monitors(); a.sync_rings(); a.update_cover() }); 0 }
        WM_REC => {
            with(|a| {
                a.show_rec(false);
                let Some(r) = rec::DONE.lock().unwrap().take() else { return };
                let m = match r {
                    // o vídeo fica na aba Arquivos, pronto para arrastar
                    Ok(p) => { let n = std::path::Path::new(&p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); a.cfg.shelf.insert(0, p); a.cfg.shelf.truncate(30); a.cfg.save(); ("Gravação salva".to_string(), n) }
                    Err(e) => ("Não deu para gravar".into(), e),
                };
                if let Some(n) = &mut a.notch { n.msg = m }
                a.notch_event(Event::Video)
            });
            0
        }
        WM_FIND if w == 2 => { let v = std::mem::take(&mut *OPEN.lock().unwrap()); for p in v { launch(&p) } 0 }
        WM_FIND => { with(|a| { if w == 1 { if let Some(f) = &mut a.finder { f.take_pics() } a.kick() } else { a.find(true) } }); 0 }
        WM_ICON => {
            let v = std::mem::take(&mut *bar::LATE.lock().unwrap());
            with(|a| {
                for (exe, art) in v {
                    // o app já fechou: não guarda
                    if exe.starts_with("win:") && !a.icons.contains_key(&exe) { continue }
                    if let Some(b) = &mut a.bar { b.greet(&exe) } a.icons.insert(exe, Some(art)); }
                a.draw_bar(); a.kick(); a.wake_notch();
                if a.panel.is_some() { a.paint_panel() }
            });
            0
        }
        WM_TRAY => { match l as u32 & 0xFFFF { WM_RBUTTONUP => menu(h), WM_LBUTTONUP => open_panel(), _ => {} } 0 }
        WM_PAGE => { open_panel(); 0 }
        WM_CMD => { with(|a| a.command(w)); 0 }
        // usado nos testes: simula um item arrastado no ponto (x, y) ou abre a miniatura
        WM_TEST if cfg!(feature = "dev") => {
            let (x, y) = ((l & 0xFFFF) as i16 as i32, (l >> 16 & 0xFFFF) as i16 as i32);
            if w == 3 { return with(|a| a.bar.as_ref().and_then(|b| b.items.iter().position(|q| q.wins.contains(&l)).map(|i| b.center(Hit::App(i))))).flatten().unwrap_or(-1) as LRESULT }
            // simula abrir um app: 0 pela barra, 1 com a barra do Windows em foco, como no Iniciar
            // simula o clique no ícone do app dono da janela l
            if w == 8 { if let Some(Some(i)) = with(|a| a.bar.as_ref().and_then(|b| b.items.iter().position(|q| q.wins.contains(&l)))) { bar_click(Hit::App(i)) } return 0 }
            if w == 7 && l == 2 { with(|a| a.launch_at = GetTickCount64()); ShellExecuteW(null_mut(), null(), wide("C:\\Windows\\System32\\charmap.exe").as_ptr(), null(), null(), SW_SHOWNORMAL); return 0 }
            if w == 7 { if l == 1 { bar::show_native(true); bar::activate(bar::native()) } launch("C:\\Windows\\System32\\charmap.exe"); return 0 }
            if w == 10 { with(|a| a.perf_dump()); return 0 }
            if w == 6 { with(|a| a.set_tab((l as usize).min(5))); return 0 }
            if w == 5 { with(|a| { if l == 0 { if let Some(n) = &mut a.notch { n.big = true; n.outside = 0 } a.wake_notch() } else { a.notch_event([Event::Volume, Event::Power, Event::Track][(l as usize - 1).min(2)]) } }); return 0 }
            if w == 4 { with(|a| a.open_tray()); return 0 }
            if w == 1 { with(|a| if let Some(Hit::App(i)) = a.bar_at(x, y) { a.show_preview(i) }); } else if w == 2 { drag_end() } else { drag_over(x, y, false) }
            0
        }
        WM_MEDIA if w == 1 => {
            with(|a| {
                a.notes = media::NOTES.lock().unwrap().clone();
                let top = a.notes.first().map_or(0, |n| n.id);
                let from = a.notes.first().map(|n| n.aumid.clone()).unwrap_or_default();
                let new = a.notes_seen.is_some_and(|s| top > s) && !smart::silent(&from);
                if new { a.note_app = from }
                a.notes_seen = Some(a.notes_seen.unwrap_or(0).max(top));
                // 5 = o Windows está aceitando avisos (sem jogo, apresentação ou silêncio)
                let mut q = 0;
                SHQueryUserNotificationState(&mut q);
                if new { a.noted_at = unix(); a.news = true; if a.gaming { a.missed += 1 } }
                if new && q == 5 {
                    let m = a.notes.first().map(|n| (n.app.clone(), if n.title.is_empty() { n.body.clone() } else { n.title.clone() })).unwrap_or_default();
                    if let Some(n) = &mut a.notch { n.msg = m }
                    a.notch_event(Event::Note)
                } else { a.wake_notch() }
            });
            0
        }
        WM_CLIPBOARDUPDATE => {
            if with(|a| a.cfg.clip) == Some(true) {
                let t = unix();
                // print já aparece na fileira de prints: não repete aqui
                let c = clip::read(h).map(|s| clip::Clip::text(s, false, t)).or_else(|| if with(|a| t - a.shot_at < 6) == Some(true) { None } else { clip::read_image(h, t) });
                if let Some(c) = c { with(|a| { clip::add(&mut a.clips, c); a.copied_at = t; a.wake_notch() }); }
            }
            0
        }
        WM_MEDIA => {
            with(|a| {
                let new = media::NOW.lock().unwrap().clone();
                // alguns apps trocam o título com a música parada por um instante: compara com a última anunciada
                let next = new.as_ref().is_some_and(|m| m.playing && a.announced != format!("{}|{}", m.title, m.artist));
                if next { a.announced = new.as_ref().map(|m| format!("{}|{}", m.title, m.artist)).unwrap_or_default() }
                a.media = new;
                if let Some(n) = &mut a.notch { n.live = a.media.as_ref().is_some_and(|m| m.playing) }
                if next { a.notch_event(Event::Track) } else { a.wake_notch() }
            });
            0
        }
        WM_STATS => { with(|a| { let s = *STATS.lock().unwrap(); if s != a.stats { a.stats = s; a.kick() } }); 0 }
        WM_FEED => {
            with(|a| if w == 5 {
                let Some(v) = daily::POWER.lock().unwrap().take() else { return };
                // avisa uma vez quando um aparelho fica com pouca carga
                let low = v.iter().find(|p| p.pct <= 15 && !a.low.contains(&p.name)).cloned();
                a.low.retain(|n| v.iter().any(|p| p.name == *n && p.pct <= 25));
                if let Some(p) = low { a.low.push(p.name.clone()); if let Some(n) = &mut a.notch { n.msg = (p.name, format!("bateria em {}%", p.pct)) } a.notch_event(Event::Note) }
                if v != a.daily.power { a.daily.power = v; a.draw_kind(10) }
            } else if w == 4 {
                a.fresh = update::FOUND.lock().unwrap().take();
                let Some(v) = a.fresh.clone() else { return };
                // avisa uma vez por versão; o botão na página Geral continua lá
                if a.cfg.told != v { a.cfg.told = v.clone(); a.cfg.save(); if let Some(n) = &mut a.notch { n.msg = (format!("MyWin {v} saiu"), "veja na engrenagem".into()) } a.notch_event(Event::Update) }
                a.paint_panel()
            } else if w == 3 {
                let v = games::FOUND.lock().unwrap().take();
                if v.is_some() && v != a.games { a.games = v; a.games_from = 0; a.draw_kind(6) }
            } else if w == 2 {
                let got: Vec<_> = PHOTOS.lock().unwrap().drain(..).collect();
                a.photos.extend(got);
                a.draw_kind(3)
            } else if w == 0 {
                match HEADS.lock().unwrap().take() {
                    // resposta de um tema que a pessoa já trocou não interessa mais
                    Some((t, r)) if t == a.cfg.topic => match r { Some(v) => if a.heads.as_ref() != Some(&v) { a.heads = Some(v); a.heads_from = 0; a.draw_kind(3); a.fetch_photos() }, None => a.news_in = 120 },
                    _ => {}
                }
            } else {
                match RATES.lock().unwrap().take() { Some(v) => if a.rates != v { a.rates = v; a.draw_kind(4) }, None => a.money_in = 120 }
            });
            0
        }
        WM_WEATHER => {
            with(|a| if let Some((at, r)) = WEATHER.lock().unwrap().take() {
                if at != (a.cfg.lat, a.cfg.lon) { return }
                match r { Some(v) => { a.weather = Some(v); a.draw_kind(1) } None => a.weather_in = 120 }
            });
            0
        }
        WM_CITY => {
            let r = CITY.lock().unwrap().take();
            match r {
                Some(Ok(Some((name, lat, lon)))) => {
                    with(|a| {
                        a.cfg.city = name; a.cfg.lat = lat; a.cfg.lon = lon;
                        a.weather = None;
                        a.cfg.save();
                        a.draw_kind(1);
                        if a.cfg.topic == 1 { a.heads = None; a.news_in = 1; a.draw_kind(3) }
                        a.fetch_weather();
                        a.paint_panel();
                    });
                    with(|a| { if let Some(q) = &mut a.ask { q.closing = true; q.moving = true } a.kick() });
                }
                Some(e) => { with(|a| { if let Some(q) = &mut a.ask { q.note = if e.is_ok() { "Cidade não encontrada. Confira o nome." } else { "Sem conexão. Tente de novo." }.into(); q.busy = false; q.moving = true } a.kick() }); }
                _ => {}
            }
            0
        }
        // espera um instante: o Windows manda várias mudanças seguidas
        WM_DISPLAYCHANGE => { with(|a| a.retry = true); 0 }
        WM_DESTROY => {
            tray(h, NIM_DELETE);
            rec::finish(); // fecha o vídeo direito antes de sair
            with(|a| { a.teardown(); if let Some(p) = a.pet.take() { DestroyWindow(p.hwnd); } });
            bar::ghost(false);
            bar::show_native(true);
            PostQuitMessage(0);
            0
        }
        _ if m == HOOK.with(|t| *t) => {
            // 1 criada, 2 fechada, 4 ativada; o bit alto indica app pedindo atenção
            // só vale para programa que acabou de abrir; aviso de programa antigo não rouba o foco
            if w == 0x8006 && bar::age(l as HWND) < 15 { with(|a| a.watch_newborn(l, 12000)); }
            if w == 0x8006 { with(|a| if let Some(b) = a.bar.as_mut() { if !b.flash.contains(&l) && b.active != l { b.flash.push(l); a.update_bar(true) } }); }
            // tecla de volume ou mídia: o valor novo aparece logo em seguida
            else if w == 12 { with(|a| { a.probe = 4; a.wake_notch() }); }
            else if matches!(w & 0x7FFF, 1 | 2 | 4 | 5) { with(|a| { a.update_bar(false); a.update_outline(); a.update_cover(); a.sync_timer(false) }); }
            0
        }
        _ if m == TASKBAR.with(|t| *t) => { tray(h, NIM_ADD); with(|a| a.retry = true); 0 }
        _ => DefWindowProcW(h, m, w, l),
    }
}

// ------------------------------------------- ferramenta de desenvolvimento
/// `mywin --preview PASTA`: desenha temas e widgets em BMP e mede o tempo por quadro.
fn preview(dir: &str) {
    let _ = std::fs::create_dir_all(dir);
    let mut log = String::new();
    let wx = [(0, true), (2, true), (61, true), (95, false)];
    for (ti, th) in THEMES.iter().enumerate() {
        let (w, h, s) = (456, 256, 3);
        let sc = Scene::new(ti, w, h);
        let mut im = Img::new(w, h);
        let t0 = std::time::Instant::now();
        for i in 0..120 { sc.render(i as f32 / 12.0, &mut im) }
        log += &format!("{}: {:.2} ms/quadro\n", th.name, t0.elapsed().as_secs_f64() * 1000.0 / 120.0);
        sc.render(4.3, &mut im);
        let mut big = canvas::Canvas::new(w * s, h * s);
        for y in 0..h * s { for x in 0..w * s { big.px[(y * big.w + x) as usize] = im.px[(y / s * w + x / s) as usize] | 0xFF00_0000 } }
        let we = Weather { temp: 24 + ti as i32, code: wx[ti % 4].0, day: wx[ti % 4].1, max: 31, min: 19, rise: "05:12".into(), set: "18:40".into(), ..Default::default() };
        let sample: Vec<feeds::News> = [("Prefeitura abre inscrições para cursos gratuitos de programação no centro", "Jornal de Exemplo", 25), ("Time da casa vence de virada e assume a liderança do campeonato estadual", "Esporte Exemplo", 130), ("Feira do livro começa amanhã", "Portal Exemplo", 1500)].iter().map(|s| feeds::News { title: s.0.into(), source: s.1.into(), link: String::new(), image: if s.2 == 25 { "a".into() } else { String::new() }, at: 100_000_000 - s.2 * 60 }).collect();
        let shots = HashMap::from([("a".to_string(), std::sync::Arc::new((0..photo::SIDE * photo::SIDE).map(|i| { let (x, y) = (i % photo::SIDE, i / photo::SIDE); im.px[((y * 2 + 60) * im.w + x * 2 + 200) as usize] }).collect::<Vec<u32>>()))]);
        let rates = [Some(feeds::Rate { value: 5.65, change: 0.06 }), Some(feeds::Rate { value: 6.06, change: 0.27 }), Some(feeds::Rate { value: 280750.0, change: -0.36 })];
        let play = games::sample();
        let tasks = [(true, "Pagar a internet".to_string()), (false, "Comprar café".to_string()), (false, "Responder o e-mail do curso de inglês".to_string())];
        for glass in [false, true] { for k in 0..widgets::COUNT {
            let (x, y) = if k < 3 { (if glass { 1104 } else { 24 }, 24 + k as i32 * 116) } else { (if glass { 740 } else { 290 }, [24, 244, 360, 560, 560, 560, 560, 560][k - 3]) };
            if k > 6 { continue } // estes têm amostra própria nos testes
            let d = Data { t: 0.3, news: Some(&sample), from: 0, photos: &shots, topic: 0, unix: 100_000_000, rates: &rates, coins: [0, 1, 2], tasks: &tasks, task_from: 0, games: Some(&play), games_from: 0, going: "", hover: (k >= 5).then_some(widgets::Spot::Item(1)), now: Now { hour: 21, min: 47, day: 27, month: 3, dow: 6 }, weather: Some(&we), city: "São Paulo", stats: stats::Stats { cpu: 34, ram: 92, gpu: Some(20) }, daily: &Default::default(), reminders: &[], stickies: &[], pc: Some(80) };
            let lk = Config { theme: ti, glass, ..Default::default() }.look();
            let c = widgets::render(k, 2, &lk, &d, Some((&im, x as f32, y as f32, s as f32)));
            for j in 0..c.h { for i in 0..c.w {
                let p = c.px[(j * c.w + i) as usize];
                let a = p >> 24;
                let q = &mut big.px[((y + j) * big.w + x + i) as usize];
                let f = |sh: u32| (((p >> sh & 255) + (*q >> sh & 255) * (255 - a) / 255).min(255)) << sh;
                *q = 0xFF00_0000 | f(16) | f(8) | f(0);
            } }
        } }
        let mut f = Vec::with_capacity(big.px.len() * 4 + 54);
        f.extend_from_slice(b"BM");
        for v in [big.px.len() as u32 * 4 + 54, 0, 54, 40, big.w as u32, (-big.h) as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend_from_slice(&v.to_le_bytes()) }
        for p in &big.px { f.extend_from_slice(&p.to_le_bytes()) }
        let _ = std::fs::write(format!("{dir}/tema{ti}.bmp"), f);
    }
    let _ = std::fs::write(format!("{dir}/tempo.txt"), log);
}

fn main() {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == "--preview" { return preview(&args[2]) }
    if args.len() == 3 && args[1] == "--guard" { return bar::guard(args[2].parse().unwrap_or(0)) }
    if args.len() == 2 && args[1] == "--quit" { unsafe { PostMessageW(FindWindowW(wide("MyWinMain").as_ptr(), null()), WM_CLOSE, 0, 0) }; return }
    unsafe {
        CreateMutexW(null(), 1, wide("MyWin.Desktop.Unico").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS { return }
        register("MyWinMain", Some(main_proc));
        register("MyWinWall", Some(wall_proc));
        register("MyWinWidget", Some(widget_proc));
        register("MyWinPanel", Some(panel_proc));
        register("MyWinBar", Some(bar_proc));
        register("MyWinIsle", Some(bar_proc));
        register("MyWinAsk", Some(ask_proc));
        register("MyWinPet", Some(pet_proc));
        register("MyWinFind", Some(find_proc));
        register("MyWinNotch", Some(notch_proc));
        register("MyWinPeek", Some(peek_proc));
        register("MyWinTip", Some(DefWindowProcW));
        OleInitialize(null()); // COM + arrastar e soltar
        if let Ok(exe) = std::env::current_exe() { let _ = std::process::Command::new(exe).args(["--guard", &std::process::id().to_string()]).spawn(); }
        let h = CreateWindowExW(WS_EX_TOOLWINDOW, wide("MyWinMain").as_ptr(), wide("MyWin").as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), hinst(), null());
        if h.is_null() { return }
        APP.with(|a| *a.borrow_mut() = Some(App {
            main: h, cfg: Config::load(), mons: vec![], walls: vec![], widgets: vec![], t: 0.0, wall_t: 1.0, shell_at: 0, launch_at: 0, newborn: None, start_wait: false, news: false, note_app: String::new(), by_note: false, running_fps: 0,
            on_battery: false, last_min: 99, weather: None, weather_in: 1, heads: None, heads_from: 0, perf: vec![], photos: HashMap::new(), asked: vec![], known: vec![], news_in: 1, rates: vec![], money_in: 1, task_from: 0, games: None, games_from: 0, games_in: 1, going: (String::new(), 0), whover: None, stats: Default::default(), drag: None, ask: None, retry: false,
            seating: vec![], rings: vec![], outlined: null_mut(), tray_step: 0, tray_again: false, tray_from: null_mut(), animating: false, last: 0.0, fresh_run: true, audio: None, look: Config::default().look(), look_from: Config::default().look(), look_t: 1.0, shown: [0.0; 3], seats: vec![],
            preview: None, wait: 0, press: None, hold: None, gaps: vec![], notes: vec![], notes_seen: None, mix: vec![], clips: vec![], daily: Default::default(), low: vec![], power_in: 3, shots: vec![], shot_at: 0, announced: String::new(), copied_at: 0, noted_at: 0, open_app: String::new(), used: false, nticks: 0, job: None, pet: None, pet_at: 0.0, finder: None, keys: 0, gaming: false, beats: 0, wx_beat: 0, slide_to: None, wx_h: 100.0, front: (0, false), idle: 0, missed: 0, outs: vec![], fresh: None, update_in: 60, pin_time: None, notch: None, media: None, player: media::start(h as isize, WM_MEDIA), probe: 0, bar: None, panel: None, icons: HashMap::new(),
        }));
        // a interface passa na frente do trabalho comum de outros apps; o uso continua baixo
        { use windows_sys::Win32::System::Threading::*; SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL); }
        anim::beat(h as isize, WM_ANIM);
        with(|a| a.audio = Some(audio_thread(h as isize)));
        shots::watch(h as isize, WM_SHOTS);
        tray(h, NIM_ADD);
        with(|a| { anim::ON.store(a.cfg.anim, Ordering::Relaxed); a.look = a.cfg.look(); a.daily.focus.len = a.cfg.focus_len; a.daily.focus.reset(); a.clips = a.cfg.pinned.iter().map(|s| clip::Clip::text(s.clone(), true, 0)).collect(); a.sync_keys(); a.build(); a.sync_pet() });
        SetTimer(h, TICK, 1000, None);
        RegisterShellHookWindow(h);
        autostart_fix();
        let main = h as isize;
        std::thread::spawn(move || {
            let mut s = stats::Sampler::new();
            loop {
                std::thread::sleep(Duration::from_secs(2));
                if !STATS_ON.load(Ordering::Relaxed) { continue }
                let v = s.sample();
                *STATS.lock().unwrap() = v;
                PostMessageW(main as HWND, WM_STATS, 0, 0);
            }
        });
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
