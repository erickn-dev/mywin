//! Barra de tarefas própria. A do Windows é apenas ocultada; a área reservada por ela é reaproveitada.
use crate::anim::{ease, flag};
use crate::canvas::{area, dib, squircle, wide, Canvas, ICON};
use crate::config::{Config, Pin};
use crate::pix::{self, Pix};
use crate::scene::mix;
use crate::widgets::{first3, panel, Backdrop, Look, Now, DOW, MON};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Ícone sem margem, centralizado em ICON x ICON.
pub struct Art { px: Vec<u32>, full: bool, white: bool, pix: Pix }
pub type Icon = Option<Art>;
#[derive(Clone, PartialEq)]
pub struct Item { pub exe: String, pub path: String, pub name: String, pub wins: Vec<isize>, pub pin: Option<usize>, pub uwp: bool }
impl Item { pub fn key(&self) -> &String { if self.exe.is_empty() { &self.path } else { &self.exe } } }
#[derive(Clone, Copy, PartialEq)]
pub enum Hit { Start, App(usize), Tray, Quick, Clock, Bell, Desk }

/// Estado animado de um ícone.
struct Slot { x: f32, hot: f32, on: f32, dots: f32, born: f32, hop: f32 }

pub struct Bar {
    asked: std::collections::HashSet<String>, slots: HashMap<String, Slot>, glow: [f32; 6], span: f32, pub isle: HWND, pub slide: f32, pub hide: bool, side_slide: f32, pub reveal: bool, pub side_x: i32, pub moving: bool, tip_cv: Option<(Canvas, i32, i32)>, tip_a: f32, tip_on: bool,
    pub hwnd: HWND, pub tip: HWND, pub rc: RECT, pub items: Vec<Item>, pub hits: Vec<(i32, i32, Hit)>, pub hover: Option<Hit>,
    pub active: isize, pub peek: u32, pub flash: Vec<isize>, pub battery: Option<(u8, bool)>, pub vol: Option<(i32, bool)>, pub net: u8, exes: HashMap<isize, (String, bool)>, links: HashMap<String, Option<std::path::PathBuf>>, x: i32,
}

// -------------------------------------------------------------- barra nativa
pub fn native() -> HWND { unsafe { FindWindowW(wide("Shell_TrayWnd").as_ptr(), null()) } }
pub fn show_native(on: bool) {
    let h = native();
    if !h.is_null() && (unsafe { IsWindowVisible(h) } != 0) != on { unsafe { ShowWindow(h, if on { SW_SHOWNA } else { SW_HIDE }) }; }
}
/// Reserva `size` pixels numa borda do monitor (ABE_LEFT, ABE_TOP, ABE_RIGHT, ABE_BOTTOM). O Explorer
/// desfaz a reserva sozinho quando a janela `hwnd` deixa de existir, mesmo se o app travar.
pub fn reserve(hwnd: HWND, mon: RECT, edge: u32, size: i32) {
    unsafe {
        let mut a: APPBARDATA = std::mem::zeroed();
        a.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
        a.hWnd = hwnd;
        if size <= 0 { SHAppBarMessage(ABM_REMOVE, &mut a); return }
        a.uCallbackMessage = WM_USER + 1;
        SHAppBarMessage(ABM_NEW, &mut a);
        a.uEdge = edge;
        let fit = |r: &mut RECT| match edge { ABE_LEFT => r.right = r.left + size, ABE_TOP => r.bottom = r.top + size, ABE_RIGHT => r.left = r.right - size, _ => r.top = r.bottom - size };
        a.rc = mon;
        fit(&mut a.rc);
        SHAppBarMessage(ABM_QUERYPOS, &mut a);
        fit(&mut a.rc);
        SHAppBarMessage(ABM_SETPOS, &mut a);
    }
}
/// Reservas feitas fora da linha principal: o Windows reposiciona todas as janelas maximizadas a cada uma, e a interface
/// não pode esperar por isso. Uma fila só, para manter a ordem.
type Room = (isize, [i32; 4], u32, i32);
enum Order { Set(Vec<Room>, isize, u32), Mark(std::sync::mpsc::Sender<()>) }
static LINE: std::sync::OnceLock<std::sync::Mutex<std::sync::mpsc::Sender<Order>>> = std::sync::OnceLock::new();
fn order(o: Order) {
    let q = LINE.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Order>();
        std::thread::spawn(move || while let Ok(o) = rx.recv() {
            match o {
                Order::Set(v, main, msg) => { for (h, r, edge, size) in v { reserve(h as HWND, RECT { left: r[0], top: r[1], right: r[2], bottom: r[3] }, edge, size) } unsafe { PostMessageW(main as HWND, msg, 0, 0) }; }
                Order::Mark(t) => { let _ = t.send(()); }
            }
        });
        std::sync::Mutex::new(tx)
    });
    if let Ok(q) = q.lock() { let _ = q.send(o); }
}
/// Avisa com `msg` quando todas estiverem no lugar.
pub fn reserve_later(v: Vec<Room>, main: isize, msg: u32) { order(Order::Set(v, main, msg)) }
/// Espera a fila esvaziar antes de mexer nas reservas direto.
pub fn settle() { if LINE.get().is_some() { let (tx, rx) = std::sync::mpsc::channel(); order(Order::Mark(tx)); let _ = rx.recv_timeout(std::time::Duration::from_millis(1500)); } }

/// Deixa a barra nativa invisível, mas ativa: é ela quem abre a caixinha de ícones ocultos.
pub fn ghost(on: bool) {
    let h = native();
    if h.is_null() { return }
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        if on {
            SetWindowLongPtrW(h, GWL_EXSTYLE, ex | WS_EX_LAYERED as isize);
            SetLayeredWindowAttributes(h, 0, 0, LWA_ALPHA);
        } else if ex & WS_EX_LAYERED as isize != 0 {
            SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
        }
    }
}
pub fn class_of(h: HWND) -> String {
    let mut c = [0u16; 64];
    let n = unsafe { GetClassNameW(h, c.as_mut_ptr(), 64) };
    String::from_utf16_lossy(&c[..n.max(0) as usize])
}
/// Caixinha de ícones ocultos, se estiver aberta.
pub fn overflow() -> HWND {
    let h = unsafe { FindWindowW(wide("TopLevelWindowForOverflowXamlIsland").as_ptr(), null()) };
    if !h.is_null() && unsafe { IsWindowVisible(h) } != 0 { h } else { null_mut() }
}
/// Aciona a setinha dos ícones ocultos da barra nativa sem simular teclado, que deixaria o primeiro ícone contornado.
/// 0 = parado, 1 = procurando, 2 = acionada, 3 = não achou.
pub static ARROW: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub fn press_arrow() {
    use std::sync::atomic::Ordering::SeqCst;
    ARROW.store(1, SeqCst);
    std::thread::spawn(|| {
        for _ in 0..8 {
            if ARROW.load(SeqCst) != 1 { return }
            // só aciona se quem pediu ainda estiver esperando
            if unsafe { arrow(|| ARROW.compare_exchange(1, 2, SeqCst, SeqCst).is_ok()) } { return }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        let _ = ARROW.compare_exchange(1, 3, SeqCst, SeqCst);
    });
}
/// Acha o botão pela automação de interface do Windows; verdadeiro se chegou a ele.
unsafe fn arrow(go: impl Fn() -> bool) -> bool {
    use windows_sys::core::GUID;
    use windows_sys::Win32::{Foundation::{SysAllocString, SysFreeString}, System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED}};
    type P = *mut c_void;
    // método de índice n da tabela do objeto COM
    unsafe fn at(o: P, n: usize) -> P { *(*(o as *const *const P)).add(n) }
    unsafe fn free(o: P) { if !o.is_null() { let f: unsafe extern "system" fn(P) -> u32 = std::mem::transmute(at(o, 2)); f(o); } }
    #[repr(C)]
    struct Text { vt: u16, pad: [u16; 3], s: *const u16, x: usize }

    let bridge = FindWindowExW(native(), null_mut(), wide("Windows.UI.Composition.DesktopWindowContentBridge").as_ptr(), null());
    let site = FindWindowExW(bridge, null_mut(), wide("Windows.UI.Input.InputSite.WindowClass").as_ptr(), null());
    if bridge.is_null() || site.is_null() { return false }
    let ok = CoInitializeEx(null(), COINIT_MULTITHREADED as u32) >= 0;
    let (mut ui, mut root, mut cond, mut btn, mut pat): (P, P, P, P, P) = (null_mut(), null_mut(), null_mut(), null_mut(), null_mut());
    let class = GUID::from_u128(0xff48dba4_60ef_4201_aa87_54103eef594e);
    let iid = GUID::from_u128(0x30cbe57d_d9d0_452a_ab13_7ac5ac4825ee);
    let mut done = false;
    if CoCreateInstance(&class, null_mut(), CLSCTX_INPROC_SERVER, &iid, &mut ui) >= 0 && !ui.is_null() {
        let id = SysAllocString(wide("SystemTrayIcon").as_ptr());
        let v = Text { vt: 8, pad: [0; 3], s: id, x: 0 };
        let from: unsafe extern "system" fn(P, HWND, *mut P) -> i32 = std::mem::transmute(at(ui, 6));
        let prop: unsafe extern "system" fn(P, i32, *const Text, *mut P) -> i32 = std::mem::transmute(at(ui, 23));
        from(ui, site, &mut root);
        prop(ui, 30011, &v, &mut cond);
        if !root.is_null() && !cond.is_null() {
            // a setinha é o primeiro botão do sistema, à esquerda de rede, som e relógio
            let find: unsafe extern "system" fn(P, i32, P, *mut P) -> i32 = std::mem::transmute(at(root, 5));
            find(root, 4, cond, &mut btn);
        }
        if !btn.is_null() {
            let get: unsafe extern "system" fn(P, i32, *mut P) -> i32 = std::mem::transmute(at(btn, 16));
            get(btn, 10000, &mut pat);
        }
        if !pat.is_null() {
            done = true;
            if go() { let press: unsafe extern "system" fn(P) -> i32 = std::mem::transmute(at(pat, 3)); press(pat); }
        }
        SysFreeString(id);
    }
    for o in [pat, btn, cond, root, ui] { free(o) }
    if ok { CoUninitialize() }
    done
}
/// Processo vigia: se o app cair, devolve a barra do Windows.
pub fn guard(pid: u32) {
    unsafe {
        let p = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !p.is_null() { WaitForSingleObject(p, INFINITE); CloseHandle(p); }
    }
    ghost(false);
    show_native(true);
}

// ---------------------------------------------------------- janelas e atalhos
pub fn exe_of(pid: u32) -> String {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() { return String::new() }
        let (mut b, mut n) = ([0u16; 520], 520u32);
        let ok = QueryFullProcessImageNameW(p, 0, b.as_mut_ptr(), &mut n);
        CloseHandle(p);
        if ok != 0 { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() }
    }
}
/// Apps instalados pelo navegador (PWA) rodam no executável dele; a identidade fica numa propriedade da janela.
fn pwa_of(h: HWND, exe: &str) -> Option<String> {
    let e = exe.to_lowercase();
    if !["chrome.exe", "msedge.exe", "brave.exe", "vivaldi.exe"].iter().any(|b| e.ends_with(b)) { return None }
    crx(&app_id(h)?)
}
/// Programas que só hospedam outros (jogos em Java, scripts...): cada processo é um app diferente e o ícone certo é o da janela.
fn host(exe: &str) -> bool {
    let e = exe.rsplit('\\').next().unwrap_or("").to_ascii_lowercase();
    ["java.exe", "javaw.exe", "python.exe", "pythonw.exe", "py.exe", "pyw.exe", "mmc.exe", "electron.exe", "nw.exe", "love.exe", "node.exe", "dotnet.exe", "wscript.exe", "mshta.exe", "rundll32.exe", "msrdc.exe", "autohotkey.exe", "autohotkey64.exe", "autohotkey32.exe", "autohotkeyu64.exe"].contains(&e.as_str())
}
/// Identidade que o app declarou para a janela.
fn app_id(h: HWND) -> Option<String> {
    type P = *mut std::ffi::c_void;
    #[repr(C)] struct Key { id: windows_sys::core::GUID, pid: u32 }
    const STORE: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x886D8EEB_8CF2_4446_8D02_CDBA1DBDCF99);
    let key = Key { id: windows_sys::core::GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };
    unsafe {
        let mut s: P = null_mut();
        if windows_sys::Win32::UI::Shell::PropertiesSystem::SHGetPropertyStoreForWindow(h, &STORE, &mut s) < 0 || s.is_null() { return None }
        let vt = *(s as *const *const P);
        let get: unsafe extern "system" fn(P, *const Key, *mut [u64; 3]) -> i32 = std::mem::transmute(*vt.add(5));
        let free: unsafe extern "system" fn(P) -> u32 = std::mem::transmute(*vt.add(2));
        let mut v = [0u64; 3];
        let mut r = None;
        if get(s, &key, &mut v) >= 0 && v[0] as u16 == 31 && v[1] != 0 {
            let p = v[1] as *const u16;
            let n = (0..512).take_while(|&i| *p.add(i) != 0).count();
            r = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)));
            windows_sys::Win32::System::Com::CoTaskMemFree(p as _);
        }
        free(s);
        r
    }
}
/// "Chrome._crx_abc.Perfil" -> "pwa:abc"
fn crx(s: &str) -> Option<String> {
    let id: String = s.split("_crx_").nth(1)?.chars().take_while(|c| c.is_ascii_lowercase()).collect();
    (id.len() >= 8).then(|| format!("pwa:{id}"))
}
/// Textos UTF-16 de um atalho, nos dois alinhamentos possíveis.
fn lnk_text(p: &std::path::Path) -> [String; 2] {
    let d = std::fs::read(p).unwrap_or_default();
    [0, 1].map(|o| String::from_utf16_lossy(&d.get(o..).unwrap_or(&[]).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()))
}
fn lnk_pwa(p: &std::path::Path) -> Option<String> {
    let t = lnk_text(p);
    if !t.iter().any(|s| s.contains("--app-id=")) { return None }
    // o nome da identidade no atalho é o mesmo que o navegador põe na janela
    t.iter().find_map(|s| s.match_indices("._crx_").find_map(|(i, _)| crx(&s[i..])))
        .or_else(|| t.iter().find_map(|s| { let id: String = s.split("--app-id=").nth(1)?.chars().take_while(|c| c.is_ascii_lowercase()).collect(); (!id.is_empty()).then(|| format!("pwa:{id}")) }))
}
fn lnk_ico(p: &std::path::Path) -> Option<String> {
    lnk_text(p).iter().find_map(|s| {
        let e = s.find(".ico")? + 4;
        let b = s[..e].rfind(":\\")?;
        let st = s[..b].char_indices().last()?.0;
        Some(s[st..e].to_string()).filter(|f| std::path::Path::new(f).exists())
    })
}
/// Atalho do PWA no menu Iniciar, usado para abrir, fixar e pegar o ícone.
fn pwa_link(id: &str) -> Option<std::path::PathBuf> {
    fn walk(d: &std::path::Path, id: &str, depth: u8) -> Option<std::path::PathBuf> {
        for e in std::fs::read_dir(d).ok()?.flatten() {
            let p = e.path();
            if p.is_dir() { if depth > 0 { if let Some(r) = walk(&p, id, depth - 1) { return Some(r) } } }
            else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) && lnk_pwa(&p).as_deref() == Some(id) { return Some(p) }
        }
        None
    }
    walk(&std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("Microsoft\\Windows\\Start Menu\\Programs"), id, 3)
}
fn window_exe(h: HWND) -> (String, bool) {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let e = exe_of(pid);
        if let Some(p) = pwa_of(h, &e) { return (p, false) }
        // sem acesso ao programa, ou um que hospeda outros: vale o processo, "win:123|C:\\...\\javaw.exe"
        if e.is_empty() || host(&e) { return (format!("win:{pid}|{e}"), true) }
        if !e.to_lowercase().ends_with("applicationframehost.exe") { return (e, false) }
        // apps da loja vivem dentro de uma moldura de outro processo
        let c = FindWindowExW(h, null_mut(), wide("Windows.UI.Core.CoreWindow").as_ptr(), null());
        if c.is_null() { return (app_id(h).map_or_else(|| format!("win:h{}|", h as isize), |a| format!("app:{a}")), true) }
        GetWindowThreadProcessId(c, &mut pid);
        (exe_of(pid), true)
    }
}
fn title(h: HWND) -> String {
    let mut b = [0u16; 200];
    let n = unsafe { GetWindowTextW(h, b.as_mut_ptr(), 200) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
fn task_windows() -> Vec<HWND> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> i32 {
        if IsWindowVisible(h) == 0 { return 1 }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        if ex & WS_EX_APPWINDOW == 0 && (ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0 || !GetWindow(h, GW_OWNER).is_null()) { return 1 }
        let mut cloak = 0u32;
        DwmGetWindowAttribute(h, 14, &mut cloak as *mut _ as _, 4);
        if cloak != 0 || GetWindowTextLengthW(h) == 0 { return 1 }
        let mut c = [0u16; 16];
        let n = GetClassNameW(h, c.as_mut_ptr(), 16);
        if String::from_utf16_lossy(&c[..n.max(0) as usize]) == "Progman" { return 1 }
        (*(l as *mut Vec<HWND>)).push(h);
        1
    }
    let mut v: Vec<HWND> = vec![];
    unsafe { EnumWindows(Some(cb), &mut v as *mut _ as LPARAM) };
    v.reverse(); // mais antigas primeiro, para a ordem não pular
    v
}

/// Destino de um atalho .lnk, lido direto do arquivo.
fn lnk_target(p: &std::path::Path) -> Option<String> {
    let d = std::fs::read(p).ok()?;
    let u32at = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let flags = u32at(0x14)?;
    let mut o = 0x4C;
    if flags & 1 != 0 { o += 2 + *d.get(o)? as usize + (*d.get(o + 1)? as usize) * 256 }
    if flags & 2 == 0 || u32at(o + 8)? & 1 == 0 { return None }
    if u32at(o + 4)? >= 0x24 {
        let s = d.get(o + u32at(o + 28)?..)?;
        let w: Vec<u16> = s.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
        return Some(String::from_utf16_lossy(&w));
    }
    let s = d.get(o + u32at(o + 16)?..)?;
    let s = &s[..s.iter().position(|&c| c == 0)?];
    std::str::from_utf8(s).ok().map(str::to_string)
}

pub fn make_pin(p: &std::path::Path) -> Pin {
    let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let path = p.to_string_lossy().into_owned();
    let lnk = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
    let exe = if !lnk { path.clone() } else if let Some(id) = lnk_pwa(p) { id } else {
        lnk_target(p).unwrap_or_else(|| if name.contains("Explorer") || name.contains("Explorador") { "C:\\Windows\\explorer.exe".into() } else { String::new() })
    };
    Pin { path, exe, name }
}
/// Pasta onde o Windows guarda os apps fixados na barra dele.
pub fn pin_dir() -> std::path::PathBuf { std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar") }
/// Primeira vez: começa com os apps que a pessoa já tinha fixado no Windows.
pub fn import_pins() -> Vec<Pin> {
    let mut v: Vec<_> = std::fs::read_dir(pin_dir()).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))).collect();
    v.sort();
    v.iter().map(|p| make_pin(p)).collect()
}

const BIG: i32 = 128;

/// Corta a margem vazia e centraliza, para todos os ícones terem o mesmo peso visual.
fn normalize(v: &[u32]) -> Icon {
    let (mut l, mut t, mut r, mut b) = (BIG, BIG, -1, -1);
    for y in 0..BIG { for x in 0..BIG { if v[(y * BIG + x) as usize] >> 24 > 40 { l = l.min(x); r = r.max(x); t = t.min(y); b = b.max(y) } } }
    if r < 0 { return None }
    let side = (r - l + 1).max(b - t + 1) as f32;
    let (x0, y0) = ((l + r + 1) as f32 / 2.0 - side / 2.0, (t + b + 1) as f32 / 2.0 - side / 2.0);
    let k = side / ICON as f32;
    let mut px = Vec::with_capacity((ICON * ICON) as usize);
    let (mut lum, mut sat, mut sum) = (0f32, 0f32, 0f32);
    for j in 0..ICON { for i in 0..ICON {
        let a = area(v, BIG, x0 + i as f32 * k, y0 + j as f32 * k, x0 + (i + 1) as f32 * k, y0 + (j + 1) as f32 * k);
        lum += a[1] * 0.3 + a[2] * 0.59 + a[3] * 0.11;
        sat += a[1].max(a[2]).max(a[3]) - a[1].min(a[2]).min(a[3]);
        sum += a[0];
        px.push(a.iter().fold(0u32, |p, c| p << 8 | c.round().min(255.0) as u32));
    } }
    let n = ICON;
    let full = [(3, 3), (n - 4, 3), (3, n - 4), (n - 4, n - 4)].iter().all(|(x, y)| px[(y * n + x) as usize] >> 24 > 200);
    let pix = pix::from_icon(&px);
    Some(Art { pix, px, full, white: lum / sum > 0.86 && sat / sum < 0.10 })
}

pub fn load_icon(exe: &str, path: &str, win: isize) -> Icon {
    let mut a = load_art(exe, path, win)?;
    if let Some(p) = pix::known(exe) { a.pix = p }
    Some(a)
}

/// Identidade "Familia!Id" de um app da Store ou do Xbox, lida do AppxManifest.xml que fica junto dele, seja qual for a pasta (WindowsApps, XboxGames...).
fn store_id(exe: &str) -> Option<String> {
    let exe = std::path::Path::new(exe);
    let (dir, xml) = exe.ancestors().skip(1).take(5).find_map(|d| Some((d, std::fs::read_to_string(d.join("AppxManifest.xml")).ok()?)))?;
    let tags = |n: &str| -> Vec<&str> { xml.match_indices(n).filter_map(|(i, _)| Some(&xml[i..i + xml[i..].find('>')?])).collect() };
    let attr = |t: &str, k: &str| {
        let i = t.find(&format!(" {k}="))? + k.len() + 2;
        let q = t[i..].chars().next()?;
        let v = &t[i + 1..];
        Some(v[..v.find(q)?].replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"))
    };
    let own = *tags("<Identity ").first()?;
    let family = family(&attr(own, "Name")?, &attr(own, "Publisher")?)?;
    let inside = exe.strip_prefix(dir).ok()?.to_string_lossy().into_owned();
    let apps = tags("<Application ");
    let mine = apps.iter().find(|t| attr(t, "Executable").is_some_and(|e| e.replace('/', "\\").eq_ignore_ascii_case(&inside))).or(apps.first())?;
    Some(format!("{family}!{}", attr(mine, "Id")?))
}
/// Nome de família do pacote, a partir do nome e do editor.
fn family(name: &str, publisher: &str) -> Option<String> {
    #[repr(C)] struct Id { reserved: u32, arch: u32, version: u64, name: *const u16, publisher: *const u16, resource: *const u16, publisher_id: *const u16 }
    #[link(name = "kernel32")] extern "system" { fn PackageFamilyNameFromId(id: *const Id, n: *mut u32, out: *mut u16) -> u32; }
    let (a, b) = (wide(name), wide(publisher));
    let id = Id { reserved: 0, arch: 0, version: 0, name: a.as_ptr(), publisher: b.as_ptr(), resource: null(), publisher_id: null() };
    let (mut o, mut n) = ([0u16; 128], 128u32);
    (unsafe { PackageFamilyNameFromId(&id, &mut n, o.as_mut_ptr()) } == 0 && n > 1).then(|| String::from_utf16_lossy(&o[..n as usize - 1]))
}
/// O ícone que o menu Iniciar mostra para um app da Store; o .exe deles muitas vezes não tem nenhum.
fn store_art(exe: &str) -> Result<Art, i32> {
    let id = match exe.strip_prefix("app:") { Some(a) => a.to_string(), None => store_id(exe).ok_or(1)? };
    shell_art(&format!("shell:AppsFolder\\{id}"))
}
/// Ícone grande que o Explorer mostraria para um arquivo, pasta, atalho ou app.
fn shell_art(name: &str) -> Result<Art, i32> {
    type P = *mut core::ffi::c_void;
    const FACTORY: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0xBCC18B79_BA16_442F_80C4_8A59C30C463B);
    let name = wide(name);
    unsafe {
        let mut f: P = null_mut();
        let e = SHCreateItemFromParsingName(name.as_ptr(), null_mut(), &FACTORY, &mut f);
        if e < 0 || f.is_null() { return Err(e) }
        let vt = *(f as *const *const P);
        let image: unsafe extern "system" fn(P, SIZE, i32, *mut HBITMAP) -> i32 = std::mem::transmute(*vt.add(3));
        let release: unsafe extern "system" fn(P) -> u32 = std::mem::transmute(*vt.add(2));
        let mut bmp: HBITMAP = null_mut();
        let ok = image(f, SIZE { cx: BIG, cy: BIG }, 0x104, &mut bmp); // só o ícone, sem miniatura; ampliado em vez de emoldurado
        release(f);
        if ok < 0 || bmp.is_null() { return Err(ok) }
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: BIG, biHeight: -BIG, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut v = vec![0u32; (BIG * BIG) as usize];
        let dc = CreateCompatibleDC(null_mut());
        let n = GetDIBits(dc, bmp, 0, BIG as u32, v.as_mut_ptr() as _, &mut bi, DIB_RGB_COLORS);
        DeleteDC(dc);
        DeleteObject(bmp as _);
        if n == 0 { return Err(2) }
        if v.iter().all(|p| p >> 24 == 0) { for p in &mut v { if *p != 0 { *p |= 0xFF00_0000 } } }
        // ícone pequeno vem no meio de uma moldura: fica só ele, para depois ser ampliado
        let edge = |i: usize| { let (x, y) = (i as i32 % BIG, i as i32 / BIG); x.min(y).min(BIG - 1 - x).min(BIG - 1 - y) };
        if (0..v.len()).all(|i| !(4..20).contains(&edge(i)) || v[i] >> 24 < 8) {
            let mut c = v.clone();
            for (i, p) in c.iter_mut().enumerate() { if edge(i) < 4 { *p = 0 } }
            if c.iter().any(|p| p >> 24 > 40) { v = c }
        }
        normalize(&v).ok_or(3)
    }
}
/// Ícone que a própria janela usa. Um jogo carregando demora a responder: com `strict`, isso é "ainda não sei", porque o da classe costuma ser o do Java.
fn window_art(h: HWND, strict: bool) -> Icon {
    unsafe {
        if h.is_null() || IsWindow(h) == 0 { return None }
        let blank = LoadIconW(null_mut(), IDI_APPLICATION) as usize;
        let good = |i: &usize| *i != 0 && *i != blank;
        let mut ic = None;
        for k in [1, 2, 0] {
            let mut r = 0usize;
            if SendMessageTimeoutW(h, WM_GETICON, k, 0, SMTO_NORMAL, 3000, &mut r) == 0 { if strict { return None } else { break } }
            if good(&r) { ic = Some(r); break }
        }
        let ic = ic.or_else(|| [GCLP_HICON, GCLP_HICONSM].into_iter().map(|k| GetClassLongPtrW(h, k)).find(good))?;
        icon_art(ic as HICON)
    }
}
/// Atalho do menu Iniciar que abre este programa: às vezes só ele tem o ícone.
fn start_link(exe: &str) -> Option<std::path::PathBuf> {
    fn walk(d: &std::path::Path, exe: &str, depth: u8) -> Option<std::path::PathBuf> {
        for e in std::fs::read_dir(d).ok()?.flatten() {
            let p = e.path();
            if p.is_dir() { if depth > 0 { if let Some(r) = walk(&p, exe, depth - 1) { return Some(r) } } }
            else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) && lnk_target(&p).is_some_and(|t| t.eq_ignore_ascii_case(exe)) { return Some(p) }
        }
        None
    }
    ["APPDATA", "ProgramData"].iter().find_map(|v| walk(&std::path::PathBuf::from(std::env::var_os(v)?).join("Microsoft\\Windows\\Start Menu\\Programs"), exe, 3))
}
pub fn shell_picture(name: &str) -> Option<Vec<u32>> { shell_art(name).ok().map(|a| a.px) }
/// Nome que o Explorer mostra para um item; nada se ele não existir mais.
pub fn shell_name(name: &str) -> Option<String> {
    type P = *mut c_void;
    const ITEM: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(0x43826D1E_E718_42EE_BC55_A1E261C37BFE);
    unsafe {
        let mut f: P = null_mut();
        if SHCreateItemFromParsingName(wide(name).as_ptr(), null_mut(), &ITEM, &mut f) < 0 || f.is_null() { return None }
        let vt = *(f as *const *const P);
        let get: unsafe extern "system" fn(P, i32, *mut *mut u16) -> i32 = std::mem::transmute(*vt.add(5));
        let release: unsafe extern "system" fn(P) -> u32 = std::mem::transmute(*vt.add(2));
        let mut s: *mut u16 = null_mut();
        let ok = get(f, 0, &mut s) >= 0 && !s.is_null();
        let r = ok.then(|| String::from_utf16_lossy(std::slice::from_raw_parts(s, (0..).take_while(|&i| *s.add(i) != 0).count())));
        windows_sys::Win32::System::Com::CoTaskMemFree(s as _);
        release(f);
        r.filter(|s| !s.is_empty())
    }
}
/// Procura o ícone em todos os lugares possíveis, do melhor para o pior.
fn find_art(exe: &str, path: &str, win: isize) -> Icon {
    if exe.starts_with("win:") { return window_art(win as HWND, true) }
    let real = |p: &str| p.to_ascii_lowercase().ends_with(".exe"); // o Explorer daria só o desenho genérico
    store_art(exe).ok()
        .or_else(|| window_art(win as HWND, false))
        .or_else(|| if path.is_empty() || real(path) { None } else { shell_art(path).ok() })
        .or_else(|| if real(exe) { shell_art(&start_link(exe)?.to_string_lossy()).ok() } else { None })
}
/// Ícones que chegaram e ainda não foram para a tela.
pub static LATE: std::sync::Mutex<Vec<(String, Art)>> = std::sync::Mutex::new(vec![]);
/// Busca o ícone fora do desenho da barra, porque pode demorar. A janela principal recebe `WM_ICON`.
fn find_later(exe: &str, path: &str, win: isize) {
    let (exe, path) = (exe.to_string(), path.to_string());
    std::thread::spawn(move || unsafe {
        windows_sys::Win32::System::Ole::OleInitialize(null());
        // alguns jogos só definem o ícone da janela depois de abrir
        // (ou trocam o padrão pelo definitivo), então os hospedados são conferidos até o fim
        let hosted = exe.starts_with("win:");
        let mut last = vec![];
        for wait in [0, 1, 1, 2, 2, 3, 3, 5, 5, 10, 10, 20, 30, 60, 120] {
            std::thread::sleep(std::time::Duration::from_secs(wait));
            let Some(mut a) = find_art(&exe, &path, win) else { continue };
            if a.px == last { continue }
            last.clone_from(&a.px);
            if !hosted { if let Some(p) = pix::known(&exe) { a.pix = p } }
            LATE.lock().unwrap().push((if exe.is_empty() { path.clone() } else { exe.clone() }, a));
            PostMessageW(FindWindowW(wide("MyWinMain").as_ptr(), null()), crate::WM_ICON, 0, 0);
            if !hosted { break }
        }
        windows_sys::Win32::System::Ole::OleUninitialize();
    });
}

fn load_art(exe: &str, path: &str, win: isize) -> Icon {
    if std::env::current_exe().is_ok_and(|e| e.to_string_lossy().eq_ignore_ascii_case(exe)) {
        let s = crate::logo();
        return normalize(&(0..BIG * BIG).map(|i| s[((i / BIG) / 4 * 32 + (i % BIG) / 4) as usize]).collect::<Vec<_>>());
    }
    let hosted = exe.starts_with("win:");
    let ico = if exe.starts_with("pwa:") { lnk_ico(std::path::Path::new(path)).unwrap_or_default() } else if hosted { exe.split_once('|').map_or("", |e| e.1).to_string() } else { exe.to_string() };
    let mut ic: HICON = null_mut();
    if !ico.is_empty() {
        let mut b = [0u16; 260];
        for (a, c) in b[..259].iter_mut().zip(ico.encode_utf16()) { *a = c }
        unsafe { PrivateExtractIconsW(b.as_ptr(), 0, BIG, BIG, &mut ic, null_mut(), 1, 0) };
    }
    let art = if ic.is_null() { None } else { let a = icon_art(ic); unsafe { DestroyIcon(ic) }; a };
    // o ícone do Java ou do Python serve só até chegar o da janela
    if art.is_none() || hosted { find_later(exe, path, win) }
    art
}
fn icon_art(ic: HICON) -> Icon {
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let (bmp, bits) = dib(dc, BIG, BIG);
        let mut r = None;
        if !bmp.is_null() {
            let old = SelectObject(dc, bmp as _);
            DrawIconEx(dc, 0, 0, ic, BIG, BIG, 0, null_mut(), DI_NORMAL);
            GdiFlush();
            let mut v = std::slice::from_raw_parts(bits, (BIG * BIG) as usize).to_vec();
            if v.iter().all(|p| p >> 24 == 0) { for p in &mut v { if *p != 0 { *p |= 0xFF00_0000 } } }
            r = normalize(&v);
            SelectObject(dc, old);
            DeleteObject(bmp as _);
        }
        DeleteDC(dc);
        r
    }
}

/// Desenha um app. `mode`: 0 ladrilho branco, 1 ladrilho escuro, 2 ladrilho na cor do tema, 3 original, 4 pixel art.
pub fn tile(cv: &mut Canvas, icon: &Icon, name: &str, x: i32, y: i32, size: i32, mode: u8, k: &Look, hot: f32) {
    let Some(art) = icon else {
        // sem ícone acessível: ladrilho com a inicial
        let c = name.chars().next().unwrap_or('?').to_uppercase().to_string();
        let hue = name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
        let bg = [0x5B8DEF, 0xE5735C, 0x4FB286, 0xB57BE0, 0xE0A33E][(hue % 5) as usize];
        if mode == 4 {
            pix::draw(cv, &pix::letter(&c, bg), x, y, size, hot);
        } else {
            cv.plate(x, y, size, mix(bg, 0xFFFFFF, 0.15), bg);
            let f = size * 11 / 20;
            cv.text(&c, x + (size - Canvas::measure(&c, f, 600)) / 2, y + (size - f * 4 / 3) / 2, f, 600, 0xFFFFFF, 1.0, 0);
        }
        return;
    };
    let s = size as f32;
    match mode {
        4 => pix::draw(cv, &art.pix, x, y, size, hot),
        3 => { let g = if art.full { size * 9 / 10 } else { size }; cv.icon(&art.px, x + (size - g) / 2, y + (size - g) / 2, g, false, |_, _| 1.0) }
        _ => {
            let (a, b) = match mode { 0 if art.white => (0x3A3A42, 0x26262C), 0 => (0xFFFFFF, 0xECECF1), 1 => (0x3A3A42, 0x222228), _ => (mix(k.accent, 0xFFFFFF, 0.25), k.accent) };
            cv.plate(x, y, size, a, b);
            // ícone que já preenche o quadrado só recebe a máscara; os demais ficam centralizados no ladrilho
            if art.full { cv.icon(&art.px, x, y, size, false, |a, b| squircle(a, b, s)) }
            else { let g = (size * 70 / 100) & !1 | (size & 1); cv.icon(&art.px, x + (size - g) / 2, y + (size - g) / 2, g, false, |_, _| 1.0) }
        }
    }
}

pub fn keys(k: &[u16]) {
    let ev = |vk: u16, up: bool| {
        let mut i: INPUT = unsafe { std::mem::zeroed() };
        i.r#type = INPUT_KEYBOARD;
        i.Anonymous.ki = KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 };
        i
    };
    let v: Vec<INPUT> = k.iter().map(|&c| ev(c, false)).chain(k.iter().rev().map(|&c| ev(c, true))).collect();
    unsafe { SendInput(v.len() as u32, v.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
}

/// O que está na frente: 2 = Iniciar, pesquisa ou a barra do Windows; 1 = Explorer; 0 = outro.
pub fn shell_front() -> u8 {
    thread_local!(static LAST: std::cell::Cell<(isize, u8)> = const { std::cell::Cell::new((0, 0)) });
    let h = unsafe { GetForegroundWindow() };
    if h.is_null() { return 0 }
    let l = LAST.with(|c| c.get());
    if l.0 == h as isize { return l.1 }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, &mut pid) };
    let exe = exe_of(pid).to_lowercase();
    let exe = exe.rsplit('\\').next().unwrap_or("");
    let k = if h == native() || ["startmenuexperiencehost.exe", "searchhost.exe", "searchapp.exe", "shellexperiencehost.exe"].contains(&exe) { 2 } else if exe == "explorer.exe" { 1 } else { 0 };
    LAST.with(|c| c.set((h as isize, k)));
    k
}

/// O menu Iniciar (ou a pesquisa) está aberto na frente?
pub fn start_open() -> bool {
    let h = unsafe { GetForegroundWindow() };
    if h.is_null() || shell_front() != 2 || h == native() { return false }
    let exe = exe_of(pid_of(h)).to_lowercase();
    ["startmenuexperiencehost.exe", "searchhost.exe", "searchapp.exe"].iter().any(|e| exe.ends_with(e))
}
/// Fecha o Iniciar, se estiver aberto. Com ele na frente o Windows não deixa nenhum outro app assumir o foco.
pub fn close_start() -> bool {
    let on = start_open();
    if on { keys(&[VK_LWIN]) }
    on
}

/// Esconde a barra do Windows sem mudar quem está em foco.
pub fn hide_native() {
    unsafe {
        if native().is_null() || IsWindowVisible(native()) == 0 { return }
        let f = GetForegroundWindow();
        show_native(false);
        let n = GetForegroundWindow();
        if !f.is_null() && f != native() && n != f { trace("esconder a barra tirou o foco de", f); activate(f) }
    }
}
pub fn pid_of(h: HWND) -> u32 { let mut p = 0; unsafe { GetWindowThreadProcessId(h, &mut p) }; p }
/// Registro local das trocas de foco, para achar janelas que abrem por trás. Só existe compilando com --features dev.
pub fn trace(what: &str, h: HWND) {
    if !cfg!(feature = "dev") { return }
    use std::io::Write;
    let p = std::env::temp_dir().join("mywin-foco.txt");
    let big = std::fs::metadata(&p).is_ok_and(|m| m.len() > 60_000);
    let exe = exe_of(pid_of(h));
    let Ok(mut f) = std::fs::OpenOptions::new().create(true).write(true).append(!big).truncate(big).open(p) else { return };
    let _ = writeln!(f, "{} {what} {}", unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() } / 100, exe.rsplit('\\').next().unwrap_or(""));
}

/// Há quantos segundos o programa da janela foi aberto.
pub fn age(h: HWND) -> u64 {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() { return u64::MAX }
        let mut t: [windows_sys::Win32::Foundation::FILETIME; 5] = std::mem::zeroed();
        let [a, b, c, d, now] = &mut t;
        let ok = windows_sys::Win32::System::Threading::GetProcessTimes(p, a, b, c, d);
        CloseHandle(p);
        windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime(now);
        let v = |f: &windows_sys::Win32::Foundation::FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        if ok == 0 { u64::MAX } else { v(now).saturating_sub(v(a)) / 10_000_000 }
    }
}

/// Assume a vez de mudar o foco e a passa a quem for aberto em seguida.
pub fn claim() {
    unsafe {
        let i: INPUT = std::mem::zeroed();
        SendInput(1, &i, std::mem::size_of::<INPUT>() as i32);
        AllowSetForegroundWindow(ASFW_ANY);
    }
}

/// Janela grande de outro programa marcada como "sempre no topo". As pequenas (vídeo flutuante) ficam como estão.
fn stuck_top(w: HWND) -> bool {
    unsafe {
        if GetWindowLongPtrW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST == 0 || IsWindowVisible(w) == 0 || IsIconic(w) != 0 || pid_of(w) == GetCurrentProcessId() { return false }
        let mut cloak = 0u32;
        DwmGetWindowAttribute(w, 14, &mut cloak as *mut _ as _, 4);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTOPRIMARY), &mut mi);
        let (mut r, m) = (std::mem::zeroed::<RECT>(), mi.rcMonitor);
        GetWindowRect(w, &mut r);
        // sem moldura só conta se for um jogo ou vídeo em tela cheia; o resto são menus, avisos e capturas do sistema
        if GetWindowLongPtrW(w, GWL_STYLE) as u32 & WS_SYSMENU == 0 && IsZoomed(w) == 0 {
            let covers = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
            if !covers || GetWindowLongPtrW(w, GWL_EXSTYLE) as u32 & (WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0 { return false }
            let exe = exe_of(pid_of(w)).to_lowercase();
            if ["explorer.exe", "snippingtool.exe", "screenclippinghost.exe", "textinputhost.exe", "shellexperiencehost.exe", "startmenuexperiencehost.exe", "searchhost.exe", "searchapp.exe", "lockapp.exe"].iter().any(|e| exe.ends_with(e)) { return false }
        }
        let area = |r: RECT| (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
        cloak == 0 && (IsZoomed(w) != 0 || area(r) * 10 >= area(m) * 6)
    }
}
/// Ter o foco não basta: uma janela "sempre no topo" continua desenhada por cima. Tira a marca das que cobrem `h`.
pub fn uncover(h: HWND) {
    unsafe {
        if h.is_null() || GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 { return }
        let mut w = GetTopWindow(null_mut());
        let mut over = vec![];
        while !w.is_null() && w != h { if stuck_top(w) { over.push(w) } w = GetWindow(w, GW_HWNDNEXT); }
        if over.is_empty() { return }
        // vai para trás de `h`: isso já tira a marca. Só tirá-la (HWND_NOTOPMOST) deixaria a janela na frente das comuns
        SetWindowPos(h, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        for w in over { trace("tirou o sempre-no-topo de", w); SetWindowPos(w, h, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); }
    }
}
/// Anota quando a janela da frente ganha a marca, para descobrir de onde ela vem.
pub fn watch_top() {
    thread_local!(static LAST: std::cell::Cell<isize> = const { std::cell::Cell::new(0) });
    let f = unsafe { GetForegroundWindow() };
    if f.is_null() || !stuck_top(f) { if LAST.get() == f as isize { LAST.set(0) } return }
    if LAST.replace(f as isize) != f as isize { trace("esta sempre-no-topo:", f) }
}

/// Traz uma janela para a frente, inclusive durante um arrastar, quando o Windows nega o pedido simples.
pub fn activate(h: HWND) {
    raise(h);
    uncover(h);
}
/// Fecha como o X da janela. Programa de administrador recusa o WM_CLOSE, mas aceita o comando do próprio botão.
pub fn close(h: HWND) { unsafe { if PostMessageW(h, WM_CLOSE, 0, 0) == 0 { PostMessageW(h, WM_SYSCOMMAND, SC_CLOSE as usize, 0); } } }
/// Minimiza; se a janela for de administrador e recusar tudo, passa a vez para a que está logo atrás dela.
pub fn minimize(h: HWND) {
    unsafe {
        if ShowWindowAsync(h, SW_MINIMIZE) != 0 || PostMessageW(h, WM_SYSCOMMAND, SC_MINIMIZE as usize, 0) != 0 { return }
        if let Some(w) = task_windows().into_iter().rev().find(|&w| w != h && IsIconic(w) == 0) { raise(w) }
    }
}
fn raise(h: HWND) {
    unsafe {
        let min = IsIconic(h) != 0;
        // janela de administrador (como o Gerenciador de Tarefas) recusa o pedido comum; a troca do Alt+Tab ela aceita
        if min && ShowWindowAsync(h, SW_RESTORE) == 0 { claim(); SwitchToThisWindow(h, 1); return }
        if !min && SetForegroundWindow(h) != 0 && GetForegroundWindow() == h { return }
        // um evento de mouse vazio nos torna o último processo com entrada, condição para mudar o foco
        claim();
        if SetForegroundWindow(h) != 0 && GetForegroundWindow() == h { return }
        keys(&[0xE8]);
        let me = GetCurrentThreadId();
        let fg = GetWindowThreadProcessId(GetForegroundWindow(), null_mut());
        let joined = fg != 0 && fg != me && AttachThreadInput(me, fg, 1) != 0;
        BringWindowToTop(h);
        SetForegroundWindow(h);
        if joined { AttachThreadInput(me, fg, 0); }
    }
}

// --------------------------------------------------------------- miniaturas
pub struct Preview { pub hwnd: HWND, pub app: usize, pub wins: Vec<isize>, thumbs: Vec<isize>, pub pos: (f32, f32), to: (f32, f32), pub hover: Option<(usize, bool)>, dpi: u32, pub cv: Canvas }

impl Preview {
    pub fn new(hwnd: HWND, app: usize, wins: Vec<isize>, dpi: u32) -> Self { Preview { hwnd, app, wins, thumbs: vec![], pos: (0.0, 0.0), to: (0.0, 0.0), hover: None, dpi, cv: Canvas::new(1, 1) } }
    fn d(&self, v: i32) -> i32 { v * self.dpi as i32 / 96 }
    fn cell_w(&self, room: i32) -> i32 { self.d(216).min((room - self.d(16)) / self.wins.len().max(1) as i32) }
    pub fn close(&mut self) { for t in self.thumbs.drain(..) { unsafe { DwmUnregisterThumbnail(t) }; } unsafe { DestroyWindow(self.hwnd) }; }
    /// (janela, está no X) sob um ponto da miniatura.
    pub fn at(&self, x: i32, y: i32) -> Option<(usize, bool)> {
        let c = (self.cv.w - self.d(16)) / self.wins.len().max(1) as i32;
        let i = (x - self.d(8)).div_euclid(c.max(1));
        if i < 0 || i as usize >= self.wins.len() || y < 0 || y >= self.cv.h { return None }
        Some((i as usize, y < self.d(34) && x > self.d(8) + (i + 1) * c - self.d(30)))
    }
    /// Move em direção ao lugar final; true enquanto se move.
    pub fn step(&mut self, dt: f32) -> bool {
        let m = ease(&mut self.pos.0, self.to.0, dt, 18.0, 0.5) | ease(&mut self.pos.1, self.to.1, dt, 18.0, 0.5);
        unsafe { SetWindowPos(self.hwnd, null_mut(), self.pos.0.round() as i32, self.pos.1.round() as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
        m
    }
    pub fn show(&mut self, center: i32, bottom: i32, area: RECT, k: &Look, from: Option<(f32, f32)>) {
        let c = self.cell_w(area.right - area.left - self.d(16));
        let (w, h) = (c * self.wins.len() as i32 + self.d(16), self.d(168));
        self.cv = Canvas::new(w, h);
        self.paint(k);
        let x = (center - w / 2).clamp(area.left + self.d(4), (area.right - w - self.d(4)).max(area.left + self.d(4)));
        unsafe {
            let round = 2i32;
            DwmSetWindowAttribute(self.hwnd, 33, &round as *const _ as _, 4);
            self.to = (x as f32, (bottom - h) as f32);
            self.pos = from.unwrap_or((self.to.0, self.to.1 + self.d(18) as f32));
            SetWindowPos(self.hwnd, HWND_TOPMOST, self.pos.0 as i32, self.pos.1 as i32, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            for (i, &s) in self.wins.iter().enumerate() {
                let mut t = 0isize;
                if DwmRegisterThumbnail(self.hwnd, s as HWND, &mut t) != 0 { continue }
                let mut sz: SIZE = std::mem::zeroed();
                DwmQueryThumbnailSourceSize(t, &mut sz);
                let (bw, bh) = (c - self.d(20), h - self.d(50));
                let f = (bw as f32 / sz.cx.max(1) as f32).min(bh as f32 / sz.cy.max(1) as f32).min(1.0);
                let (tw, th) = ((sz.cx as f32 * f) as i32, (sz.cy as f32 * f) as i32);
                let (l, top) = (self.d(18) + i as i32 * c + (bw - tw) / 2, self.d(38) + (bh - th) / 2);
                let mut p: DWM_THUMBNAIL_PROPERTIES = std::mem::zeroed();
                p.dwFlags = DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE;
                p.rcDestination = RECT { left: l, top, right: l + tw, bottom: top + th };
                p.fVisible = 1;
                DwmUpdateThumbnailProperties(t, &p);
                self.thumbs.push(t);
            }
        }
    }
    pub fn paint(&mut self, k: &Look) {
        let c = (self.cv.w - self.d(16)) / self.wins.len().max(1) as i32;
        self.cv.px.fill(mix(k.panel, 0x0C0A12, 0.25));
        for (i, &w) in self.wins.clone().iter().enumerate() {
            let x = self.d(8) + i as i32 * c;
            let hot = self.hover.filter(|q| q.0 == i);
            if hot.is_some() { let (a, b) = (self.d(8), self.cv.h - self.d(12)); self.cv.round(x as f32, self.d(6) as f32, c as f32, b as f32, a as f32, |_, _| (k.text, 0.13)) }
            let f = self.d(12);
            let mut t: String = title(w as HWND);
            let room = c - self.d(46);
            while Canvas::measure(&t, f, 400) > room && t.pop().is_some() { while t.ends_with(' ') { t.pop(); } if Canvas::measure(&(t.clone() + "…"), f, 400) <= room { t.push('…'); break } }
            let (tx, ty) = (x + self.d(10), self.d(13));
            self.cv.text(&t, tx, ty, f, 400, k.text, 1.0, 0);
            if let Some((_, cross)) = hot {
                let (bx, by, s) = (x + c - self.d(28), self.d(11), self.d(20));
                if cross { let r = self.d(5) as f32; self.cv.round(bx as f32, by as f32, s as f32, s as f32, r, |_, _| (0xE5484D, 1.0)) }
                self.cv.glyph((bx + s / 2) as f32, (by + s / 2) as f32, s as f32, if cross { 0xFFFFFF } else { k.text }, 1.0, |a, b| (6.5..17.5).contains(&a) && (6.5..17.5).contains(&b) && ((a - b).abs() < 1.3 || (a + b - 24.0).abs() < 1.3));
            }
        }
    }
}

impl Bar {
    pub fn new(hwnd: HWND, isle: HWND, tip: HWND, rc: RECT) -> Self {
        Bar { asked: Default::default(), slots: HashMap::new(), glow: [0.0; 6], span: -1.0, isle, slide: 1.0, hide: false, side_slide: 1.0, reveal: false, side_x: rc.right, moving: true, tip_cv: None, tip_a: 0.0, tip_on: false, hwnd, tip, rc, items: vec![], hits: vec![], hover: None, active: 0, peek: 0, flash: vec![], battery: None, vol: None, net: 0, exes: HashMap::new(), links: HashMap::new(), x: rc.left }
    }

    /// Hora e status ficam numa janela própria (separada ou escondida no canto)?
    pub fn split(cfg: &Config) -> bool { cfg.side == 2 || (cfg.bar_float && cfg.side == 1) }
    pub fn show(&self, on: bool, cfg: &Config) {
        unsafe {
            ShowWindow(self.hwnd, if on { SW_SHOWNA } else { SW_HIDE });
            ShowWindow(self.isle, if on && Self::split(cfg) { SW_SHOWNA } else { SW_HIDE });
        }
    }

    /// Atualiza a lista de apps. Devolve true se algo visível mudou.
    pub fn update(&mut self, cfg: &Config) -> bool {
        let wins = task_windows();
        let old = std::mem::take(&mut self.exes);
        for &h in &wins { let v = old.get(&(h as isize)).filter(|o| pwa_of(h, &o.0).is_none()).cloned().unwrap_or_else(|| window_exe(h)); self.exes.insert(h as isize, v); }
        let mut items: Vec<Item> = cfg.pins.iter().flatten().enumerate()
            .map(|(i, p)| Item { exe: p.exe.clone(), path: p.path.clone(), name: p.name.clone(), wins: vec![], pin: Some(i), uwp: false }).collect();
        for &h in &wins {
            let (exe, uwp) = &self.exes[&(h as isize)];
            if exe.is_empty() { continue }
            // atalho fixado de um programa em Java/Python: a janela entra nele, se só houver um
            let real = exe.strip_prefix("win:").and_then(|e| e.split_once('|')).map(|e| e.1).filter(|e| !e.is_empty());
            let real = real.filter(|e| items.iter().filter(|i| i.pin.is_some() && i.exe.eq_ignore_ascii_case(e)).count() == 1).unwrap_or(exe);
            if let Some(i) = items.iter_mut().find(|i| i.exe.eq_ignore_ascii_case(real)) { i.wins.push(h as isize); continue }
            let stem = std::path::Path::new(exe).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let (path, stem) = if exe.starts_with("pwa:") {
                match self.links.entry(exe.clone()).or_insert_with(|| pwa_link(exe)) {
                    Some(l) => (l.to_string_lossy().into_owned(), l.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()),
                    None => (String::new(), title(h)),
                }
            } else { (exe.clone(), stem) };
            items.push(Item { exe: exe.clone(), path, name: if *uwp { title(h) } else { stem }, wins: vec![h as isize], pin: None, uwp: *uwp });
        }
        // posição estável: quem já estava na barra fica onde estava; apps e janelas novas entram no fim
        let seat = |e: &str| self.items.iter().position(|o| o.pin.is_none() && o.exe.eq_ignore_ascii_case(e)).unwrap_or(usize::MAX);
        let fixed = cfg.pins.as_ref().map_or(0, |p| p.len());
        items[fixed..].sort_by_key(|i| seat(&i.exe));
        for i in &mut items {
            if let Some(o) = self.items.iter().find(|o| o.exe.eq_ignore_ascii_case(&i.exe)) { i.wins.sort_by_key(|w| o.wins.iter().position(|x| x == w).unwrap_or(usize::MAX)) }
        }
        let active = unsafe { GetForegroundWindow() } as isize;
        self.flash.retain(|h| *h != active && self.exes.contains_key(h));
        // foco no próprio desktop/barra não muda o destaque dos apps
        let changed = items != self.items || active != self.active;
        self.items = items;
        self.active = active;
        changed
    }

    pub fn fullscreen(&self) -> bool { fullscreen(self.hwnd) }

    /// O mouse está na doca escondida do canto (ou no canto que a chama)?
    pub fn corner(&self, x: i32, y: i32) -> bool {
        if self.reveal { x >= self.side_x - 8 && y >= self.rc.top - 8 } else { x >= self.rc.right - 6 && y >= self.rc.bottom - 6 }
    }
    pub fn hit(&self, sx: i32) -> Option<Hit> {
        // a doca do canto pode ficar por cima da barra: ela tem prioridade quando visível
        if self.reveal && sx >= self.side_x { return self.hits.iter().rev().find(|h| sx >= h.0 && sx < h.1 && !matches!(h.2, Hit::App(_) | Hit::Desk | Hit::Start)).map(|h| h.2) }
        self.hits.iter().find(|h| sx >= h.0 && sx < h.1).map(|h| h.2) }
    pub fn center(&self, h: Hit) -> i32 { self.hits.iter().find(|q| q.2 == h).map_or(0, |q| (q.0 + q.1) / 2) }

    /// O ícone de verdade chegou depois: entra subindo, como um app novo.
    pub fn greet(&mut self, key: &str) { if let Some(s) = self.slots.get_mut(key) { s.born = 0.0; self.moving = true } }
    /// O ícone dá um pulinho ao abrir o app.
    pub fn hop(&mut self, i: usize) { if let Some(s) = self.items.get(i).and_then(|i| self.slots.get_mut(i.key())) { s.hop = 1.0 } }

    pub fn draw(&mut self, dt: f32, cfg: &Config, k: &Look, now: &Now, dpi: u32, icons: &mut HashMap<String, Icon>, wall: Option<(&crate::scene::Img, RECT, f32)>) {
        let d = |v: i32| v * dpi as i32 / 96;
        let u = d(2).max(1);
        let (full_w, slot_h) = (self.rc.right - self.rc.left, self.rc.bottom - self.rc.top);
        let float = cfg.bar_float;
        let h = if float { slot_h - d(if slot_h < d(44) { 3 } else { 8 }) } else { slot_h };
        let small = cfg.bar_size == 0;
        let pad = d(if small { 8 } else if h >= d(60) { 14 } else { 12 });
        let clock = format!("{:02}:{:02}", now.hour, now.min);
        let date = format!("{} {} {}", first3(DOW[now.dow as usize]), now.day, first3(MON[now.month as usize - 1]));
        // tudo num fundo só, no espírito da barra de menus do Mac: ícones de uma cor, separados por espaço
        let px = cfg.bar_icons == 4;
        let c = u; // célula do pixel art
        let (fh, fd) = (d(if small { 15 } else { 16 }), d(if small { 12 } else { 11 }));
        let date = if px { format!("{} {}", now.day, first3(MON[now.month as usize - 1])) } else { date.to_lowercase() };
        let (tw, dw) = if px { (crate::font::width(&clock) * c, crate::font::width(&date) * c) } else { (Canvas::measure(&clock, fh, 600), Canvas::measure(&date, fd, 400)) };
        let space = d(if small { 10 } else { 14 });
        let clock_w = if !cfg.bar_clock { 0 } else if small || px { tw + dw + d(10) } else { tw.max(dw) };
        let ico = if px { 11 * c } else { d(20) };
        let bat_w = if self.battery.is_none() { 0 } else if px { 15 * c } else { d(38) };
        let quick_w = if !cfg.bar_status { 0 } else { ico * 2 + space + if bat_w > 0 { space + bat_w } else { 0 } };
        let bell_w = if px { 9 * c } else { d(20) };
        let tray_w = if px { 7 * c } else { d(18) };
        let right_w = tray_w + if quick_w > 0 { space + quick_w } else { 0 } + if clock_w > 0 { space * 2 + clock_w + space + bell_w } else { 0 };
        let isle = Self::split(cfg);
        let side_w = right_w + pad * 2 + d(6);
        let split = if isle { 0 } else { d(20) };
        let inline_w = if isle { 0 } else { right_w };
        let (start_w, mut cell) = if small { (d(46), d(46)) } else if h >= d(60) { (d(64), d(64)) } else { (d(54), d(54)) };
        let n = self.items.len() as i32;
        let room = full_w - if isle { d(24) + cfg.gap.max(8) * 2 } else { 0 } - if cfg.side == 2 { 0 } else { right_w } - start_w - pad * 2 - d(30);
        if n > 0 && n * cell > room { cell = (room / n).max(d(20)) }
        self.moving = false;
        if self.span < 0.0 { self.span = (n * cell) as f32 }
        self.moving |= ease(&mut self.span, (n * cell) as f32, dt, 14.0, 0.4);
        self.moving |= ease(&mut self.slide, flag(self.hide), dt, 13.0, 0.004);
        self.moving |= ease(&mut self.side_slide, flag(cfg.side == 2 && !self.reveal), dt, 13.0, 0.004);
        for (g, h) in self.glow.iter_mut().zip([Hit::Start, Hit::Tray, Hit::Quick, Hit::Clock, Hit::Desk, Hit::Bell]) { self.moving |= ease(g, flag(self.hover == Some(h)), dt, 16.0, 0.01) }
        let glow = self.glow;
        let span = self.span.round() as i32;
        let w = if float { (start_w + span + inline_w + pad * 2 + split).min(full_w - d(8)) } else { full_w };
        let margin = cfg.gap.max(8) * dpi as i32 / 96;
        let side_x = self.rc.right - margin - side_w;
        // centraliza, mas sem encostar na doca da direita
        self.x = if !float { self.rc.left } else { let c = self.rc.left + (full_w - w) / 2; if isle && cfg.side == 1 { c.min(side_x - d(12) - w).max(self.rc.left + d(4)) } else { c } };
        let mut cv = Canvas::new(w, h);
        let mut look = *k;
        if !float { look.radius = 0 }
        look.radius = look.radius.min(h / u / 2);
        let bd: Backdrop = wall.map(|(img, r, s)| (img, (self.x - r.left) as f32, (self.rc.top - r.top) as f32, s));
        panel(&mut cv, u, &look, bd);
        self.hits.clear();
        let mut x = if float || cfg.bar_left { pad } else { ((w - start_w - span) / 2).min(w - inline_w - start_w - span - d(8)).max(pad) };
        let hl = |cv: &mut Canvas, x: i32, ww: i32, a: f32| {
            let r = if k.glass { d(7) } else { u } as f32;
            cv.round((x + d(2)) as f32, d(if small { 3 } else { 5 }) as f32, (ww - d(4)) as f32, (h - d(if small { 6 } else { 10 })) as f32, r, |_, _| (k.text, a));
        };
        // botão Iniciar: janelinha nas cores do tema
        if cfg.bar_icons != 4 { hl(&mut cv, x, start_w, 0.14 * glow[0]) }
        let big = h >= d(60);
        let isz = if cfg.bar_icons == 4 { if small { d(30) } else { u * pix::TILE } } else { d(if small { 28 } else if big { 42 } else { 34 }) }.min(cell - d(2));
        let lift = (d(5) as f32).min((h - isz) as f32 / 2.0 - 2.0).max(0.0); // quanto o ícone sobe com o mouse em cima
        let plate = cfg.bar_icons < 3;
        if plate {
            let (a, b) = if cfg.bar_icons == 0 { (0xFFFFFF, 0xECECF1) } else { (0x3A3A42, 0x222228) };
            cv.plate(x + (start_w - isz) / 2, (h - isz) / 2 - d(if small { 1 } else { 0 }) - (glow[0] * lift).round() as i32, isz, a, b);
        }
        let (s, gap) = (if plate { isz * 28 / 100 } else { d(9) }, d(2).max(1));
        let (ox, oy) = (x + (start_w - 2 * s - gap) / 2, (h - 2 * s - gap) / 2 - if plate && small { d(1) } else { 0 } - (glow[0] * lift).round() as i32);
        if cfg.bar_icons == 4 {
            pix::draw(&mut cv, &pix::start(k), x + (start_w - isz) / 2, (h - isz) / 2 - if small { d(1) } else { 0 } - (glow[0] * lift).round() as i32, isz, glow[0]);
        } else { for (i, c) in [k.accent, mix(k.accent, k.border, 0.45), mix(k.accent, k.text, 0.45), k.border].into_iter().enumerate() {
            let (a, b) = (ox + (i as i32 % 2) * (s + gap), oy + (i as i32 / 2) * (s + gap));
            cv.round(a as f32, b as f32, s as f32, s as f32, if k.glass || plate { d(2) as f32 } else { 0.0 }, |_, _| (c, 1.0));
        } }
        self.hits.push((self.x + x, self.x + x + start_w, Hit::Start));
        x += start_w;
        let x0 = x;
        self.slots.retain(|k, _| self.items.iter().any(|i| i.key() == k));
        self.asked.retain(|k| self.items.iter().any(|i| i.key() == k && !i.wins.is_empty()));
        icons.retain(|k, _| !k.starts_with("win:") || self.items.iter().any(|i| i.key() == k));
        let first = self.slots.is_empty();
        for (i, it) in self.items.iter().enumerate() {
            let on = it.wins.contains(&self.active);
            let to = (i as i32 * cell) as f32;
            let s = self.slots.entry(it.key().clone()).or_insert(Slot { x: to, hot: 0.0, on: 0.0, dots: 0.0, born: flag(first), hop: 0.0 });
            let hover = self.hover == Some(Hit::App(i));
            for m in [ease(&mut s.x, to, dt, 14.0, 0.4), ease(&mut s.hot, flag(hover), dt, 16.0, 0.01), ease(&mut s.on, flag(on), dt, 13.0, 0.01),
                ease(&mut s.dots, flag(!it.wins.is_empty()), dt, 13.0, 0.01), ease(&mut s.born, 1.0, dt, 11.0, 0.01), ease(&mut s.hop, 0.0, dt, 3.6, 0.02)] { self.moving |= m }
            let x = x0 + s.x.round() as i32;
            let hop = if s.hop > 0.0 { ((1.0 - s.hop) * 9.4).sin().abs() * s.hop } else { 0.0 };
            let up = (s.hot * lift + hop * lift * 1.8 - (1.0 - s.born) * (h - (h - isz) / 2) as f32).round() as i32;
            if cfg.bar_icons != 4 { hl(&mut cv, x, cell, (0.18 * s.on).max(0.11 * s.hot)) }
            let (path, win) = (if it.uwp { "" } else { &it.path }, it.wins.first().copied().unwrap_or(0));
            let known = icons.contains_key(it.key());
            let ic = icons.entry(it.key().clone()).or_insert_with(|| load_icon(&it.exe, path, win));
            // sem ícone enquanto estava fechado: agora há uma janela a quem perguntar
            if win != 0 && !self.asked.contains(it.key()) { self.asked.insert(it.key().clone()); if known && ic.is_none() { find_later(&it.exe, path, win) } }
            tile(&mut cv, ic, &it.name, x + (cell - isz) / 2, (h - isz) / 2 - d(if small { 1 } else { 0 }) - up, isz, cfg.bar_icons, k, s.hot.max(s.on * 0.8));
            if s.dots > 0.0 {
                let flash = it.wins.iter().any(|h| self.flash.contains(h));
                let t = d(if small { 3 } else { 4 });
                let len = t as f32 + (d(16) - t) as f32 * s.on;
                let c = mix(mix(k.text, k.panel, 0.35), k.accent, s.on);
                let sq = cfg.bar_icons == 4;
                let many = if it.wins.len() > 1 { d(3) as f32 * (1.0 - s.on) } else { 0.0 };
                for q in if many > 0.5 { vec![-many, many] } else { vec![0.0] } {
                    let l = if sq { len.round() } else { len };
                    let px = (x + cell / 2) as f32 - l / 2.0 + q;
                    cv.round(if sq { px.round() } else { px }, (h - t - d(if small { 1 } else if big { 5 } else { 3 })) as f32, l, t as f32, if sq { 0.0 } else { t as f32 / 2.0 }, |_, _| (c, s.dots));
                }
                if flash {
                    let (r, bx, by) = (d(5) as f32, (x + (cell + isz) / 2 - d(1)) as f32, ((h - isz) / 2 + d(1) - up) as f32);
                    cv.round(bx - r - 1.5, by - r - 1.5, r * 2.0 + 3.0, r * 2.0 + 3.0, if sq { 0.0 } else { r + 1.5 }, |_, _| (k.panel, 1.0));
                    cv.round(bx - r, by - r, r * 2.0, r * 2.0, if sq { 0.0 } else { r }, |_, _| (0xFF453A, 1.0));
                }
            }
            self.hits.push((self.x + x0 + i as i32 * cell, self.x + x0 + (i as i32 + 1) * cell, Hit::App(i)));
        }
        let down = (self.slide * (slot_h + d(4)) as f32) as i32;
        // lado direito: na própria barra ou numa doca separada no canto
        let (mut x, ox) = if isle {
            cv.present(self.hwnd, self.x, self.rc.top + down, 1.0);
            cv = Canvas::new(side_w, h);
            let bd: Backdrop = wall.map(|(img, r, s)| (img, (side_x - r.left) as f32, (self.rc.top - r.top) as f32, s));
            panel(&mut cv, u, &look, bd);
            self.side_x = side_x;
            (pad + d(3), side_x)
        } else { (w - right_w - pad, self.x) };
        let mid = h as f32 / 2.0;
        let ink = k.text;
        let m = mid as i32;
        if !isle { cv.rect(x - d(12), h / 4, d(1).max(1), h / 2, ink, 0.14) }
        // cada item clareia e sobe de leve com o mouse; nada tem fundo próprio
        let tone = |g: f32| 0.78 + 0.22 * g;
        let rise = |g: f32| -(g * d(2) as f32);
        let art = |cv: &mut Canvas, rows: &[&str], x: i32, g: f32, col: u32, a: f32| {
            let y = m - rows.len() as i32 * c / 2 + rise(g).round() as i32;
            for (j, r) in rows.iter().enumerate() { for (i, b) in r.bytes().enumerate() { if b == b'#' { cv.rect(x + i as i32 * c, y + j as i32 * c, c, c, col, a) } } }
        };
        let hits_pad = space / 2;
        // setinha dos ícones ocultos
        let g = glow[1];
        if px { art(&mut cv, &["...#...", "..###..", ".##.##.", "##...##"], x, g, ink, tone(g)) }
        else { cv.glyph((x + tray_w / 2) as f32, mid + rise(g), d(19) as f32, ink, tone(g), |a, b| (6.5..17.5).contains(&a) && (b - (9.0 + (a - 12.0).abs() * 0.9)).abs() < 1.6) }
        self.hits.push((ox + x - hits_pad, ox + x + tray_w + hits_pad, Hit::Tray));
        x += tray_w;
        if quick_w > 0 {
            x += space;
            let g = glow[2];
            let (lv, mute) = self.vol.unwrap_or((0, true));
            let y = mid + rise(g);
            if px {
                match self.net {
                    2 => art(&mut cv, &["###########", "#.........#", "#.........#", "#.........#", "###########", "....###....", "..#######.."], x, g, ink, tone(g)),
                    n => art(&mut cv, &["..#######..", ".#.......#.", "#..#####..#", "..#.....#..", "....###....", "...#...#...", "...........", ".....#....."], x, g, ink, if n == 1 { tone(g) } else { 0.3 }),
                }
                let v = x + ico + space;
                let rows: &[&str] = if mute { &["...#.......", "..##.......", "####.#...#.", "####..#.#..", "####...#...", "####..#.#..", "####.#...#.", "..##.......", "...#......."] }
                    else if lv > 50 { &["...#....#..", "..##.....#.", "####.#...#.", "####..#...#", "####..#...#", "####..#...#", "####.#...#.", "..##.....#.", "...#....#.."] }
                    else { &["...#.......", "..##.......", "####.#.....", "####..#....", "####..#....", "####..#....", "####.#.....", "..##.......", "...#......."] };
                art(&mut cv, rows, v, g, ink, if mute { 0.5 } else { tone(g) });
                if let Some((pct, ac)) = self.battery {
                    let bx = x + ico * 2 + space * 2;
                    art(&mut cv, &["#############..", "#...........#..", "#...........###", "#...........###", "#...........###", "#...........#..", "#############.."], bx, g, ink, tone(g));
                    let col = if ac { 0x5BE38A } else if pct <= 20 { 0xFF5A52 } else { ink };
                    let n = ((pct as i32 * 9 + 50) / 100).max(1);
                    cv.rect(bx + 2 * c, m - 7 * c / 2 + rise(g).round() as i32 + 2 * c, n * c, 3 * c, col, 1.0);
                }
            } else {
                let g19 = d(20) as f32;
                let c1 = (x + ico / 2) as f32;
                match self.net {
                    2 => cv.glyph(c1, y, g19, ink, tone(g), |a, b| {
                        let out = (3.0..21.0).contains(&a) && (4.0..16.0).contains(&b);
                        let inn = (4.9..19.1).contains(&a) && (5.9..14.1).contains(&b);
                        (out && !inn) || ((11.0..13.0).contains(&a) && (16.0..19.0).contains(&b)) || ((7.5..16.5).contains(&a) && (18.5..20.4).contains(&b))
                    }),
                    n => cv.glyph(c1, y, g19, ink, if n == 1 { tone(g) } else { 0.3 }, |a, b| {
                        let (dx, dy) = (a - 12.0, b - 19.0);
                        let r = dx.hypot(dy);
                        r < 2.1 || (-dy > dx.abs() * 0.95 && ((r - 6.3).abs() < 1.2 || (r - 10.7).abs() < 1.2 || (r - 15.0).abs() < 1.2))
                    }),
                }
                cv.glyph((x + ico + space + ico / 2) as f32, y, g19, ink, if mute { 0.5 } else { tone(g) }, |a, b| {
                    let dy = (b - 12.0).abs();
                    if (2.5..7.0).contains(&a) && dy < 3.2 { return true }
                    if (7.0..12.0).contains(&a) && dy < 3.2 + (a - 7.0) * 0.85 { return true }
                    if mute { let (p, q) = (a - 18.0, b - 12.0); return p.abs() < 3.2 && ((p - q).abs() < 1.4 || (p + q).abs() < 1.4) }
                    let (dx, r) = (a - 11.0, (a - 11.0).hypot(b - 12.0));
                    dx > dy * 0.8 && ((lv > 0 && (r - 5.0).abs() < 1.0) || (lv > 50 && (r - 8.6).abs() < 1.0))
                });
                if let Some((pct, ac)) = self.battery {
                    // contorno fino e nível; a porcentagem aparece na dica ao passar o mouse
                    let (bw, bh) = (d(27) as f32, d(14) as f32);
                    let (bx, by) = ((x + ico * 2 + space * 2) as f32, y - bh / 2.0);
                    let r = d(4) as f32;
                    cv.round(bx, by, bw, bh, r, |px, py| {
                        let e = (px as f32 + 0.5 - bx).min(bx + bw - px as f32 - 0.5).min((py as f32 + 0.5 - by).min(by + bh - py as f32 - 0.5));
                        (ink, 0.55 * (1.9 - e).clamp(0.0, 1.0))
                    });
                    cv.round(bx + bw + 1.0, y - d(2) as f32, d(2) as f32, d(5) as f32, 1.0, |_, _| (ink, 0.5));
                    let col = if ac { 0x34C759 } else if pct <= 20 { 0xFF453A } else { ink };
                    let o = d(3) as f32;
                    cv.round(bx + o, by + o, ((bw - 2.0 * o) * pct as f32 / 100.0).max(2.0), bh - 2.0 * o, r - 2.0, |_, _| (col, 1.0));
                }
            }
            self.hits.push((ox + x - hits_pad, ox + x + quick_w + hits_pad, Hit::Quick));
            x += quick_w;
        }
        if clock_w > 0 {
            x += space;
            if quick_w > 0 { cv.rect(x - d(1), h * 3 / 8, d(1).max(1), h / 4, ink, 0.16) }
            x += space;
            let g = glow[3];
            let r = rise(g).round() as i32;
            if px {
                cv.pixel_text(&clock, x, m - 7 * c / 2 + r, c, ink);
                cv.pixel_text(&date, x + tw + d(10), m - 7 * c / 2 + r, c, k.accent);
            } else if small {
                cv.text(&clock, x, m - fh * 2 / 3 + r, fh, 600, ink, 1.0, 0);
                cv.text(&date, x + tw + d(10), m - fd * 2 / 3 + r, fd, 400, ink, 0.75, 0);
            } else {
                cv.text(&clock, x + clock_w - tw, m - fh * 17 / 16 + r, fh, 600, ink, 1.0, 0);
                cv.text(&date, x + clock_w - dw, m + d(1) + r, fd, 400, ink, 0.75, 0);
            }
            self.hits.push((ox + x - hits_pad, ox + x + clock_w + hits_pad, Hit::Clock));
            x += clock_w + space;
            let g = glow[5];
            if px { art(&mut cv, &["....#....", "..#####..", ".#######.", ".#######.", ".#######.", ".#######.", "#########", ".........", "...###..."], x, g, ink, tone(g)) }
            else {
                cv.glyph((x + bell_w / 2) as f32, mid + rise(g), d(20) as f32, ink, tone(g), |a, b| {
                    let dx = (a - 12.0).abs();
                    let body = b > 4.5 && b < 16.5 && dx < if b < 10.0 { (36.0 - (b - 10.0).powi(2)).max(0.0).sqrt() } else { 6.0 + (b - 10.0) * 0.18 };
                    body || (dx < 1.3 && b > 2.5 && b < 5.5) || ((16.5..18.3).contains(&b) && dx < 8.8) || (b > 19.0 && b < 21.6 && dx.hypot(b - 19.0) < 2.6)
                });
            }
            self.hits.push((ox + x - hits_pad, ox + x + bell_w + hits_pad, Hit::Bell));
        }
        let down = if isle { down.max((self.side_slide * (slot_h + d(4)) as f32) as i32) } else { down };
        cv.present(if isle { self.isle } else { self.hwnd }, ox, self.rc.top + down, 1.0);
        if self.tip_on || self.tip_a > 0.0 {
            self.moving |= ease(&mut self.tip_a, flag(self.tip_on), dt, 16.0, 0.01);
            if let Some((c, x, y)) = &self.tip_cv { c.present(self.tip, *x, *y + ((1.0 - self.tip_a) * d(6) as f32) as i32, self.tip_a) }
            if self.tip_a == 0.0 { unsafe { ShowWindow(self.tip, SW_HIDE) }; }
        }
    }

    pub fn tooltip(&mut self, k: &Look, dpi: u32) {
        let text = match self.hover {
            Some(Hit::Desk) => "Mostrar área de trabalho".into(),
            // apps abertos mostram miniaturas no lugar do nome
            Some(Hit::App(i)) => self.items.get(i).filter(|i| i.wins.is_empty()).map(|i| match i.wins[..] { [w] => { let t = title(w as HWND); if t.is_empty() { i.name.clone() } else { t } } _ => i.name.clone() }).unwrap_or_default(),
            Some(Hit::Tray) => "Mostrar ícones ocultos".into(),
            Some(Hit::Quick) => match self.vol { Some((v, m)) => format!("{}Volume {v}%{} (role para ajustar)", self.battery.map(|(p, a)| format!("Bateria {p}%{}, ", if a { " carregando" } else { "" })).unwrap_or_default(), if m { " mudo" } else { "" }), None => "Wi-Fi, som e bateria".into() },
            Some(Hit::Bell) => "Notificações".into(),
            Some(Hit::Clock) => "Calendário e notificações".into(),
            _ => String::new(),
        };
        unsafe {
            if text.is_empty() || self.peek > 0 { self.tip_on = false; return }
            let d = |v: i32| v * dpi as i32 / 96;
            let mut t: String = text.chars().take(48).collect();
            if t.len() < text.len() { t += "..." }
            let mut cv = Canvas::new(Canvas::measure(&t, d(12), 400) + d(20), d(28));
            let r = if k.glass { d(8) } else { 0 } as f32;
            let (w, h) = (cv.w as f32, cv.h as f32);
            cv.round(0.0, 0.0, w, h, r, |_, _| (k.border, 1.0));
            cv.round(1.0, 1.0, w - 2.0, h - 2.0, (r - 1.0).max(0.0), |_, _| (k.panel, 1.0));
            cv.text(&t, d(10), d(5), d(12), 400, k.text, 1.0, 0);
            let x = (self.center(self.hover.unwrap()) - cv.w / 2).clamp(self.rc.left + 4, (self.rc.right - cv.w - 4).max(self.rc.left + 4));
            let y = self.rc.top - cv.h - d(6);
            cv.present(self.tip, x, y, self.tip_a);
            self.tip_cv = Some((cv, x, y));
            self.tip_on = true;
            SetWindowPos(self.tip, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }
}

/// Há um app em tela cheia no monitor desta janela? Olha a primeira janela comum de cima para baixo, e não só a que
/// está em foco: a captura de tela e outros avisos passam por cima sem que o vídeo deixe de estar em tela cheia.
pub fn fullscreen(me: HWND) -> bool {
    if shell_front() == 2 { return false }
    unsafe {
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let mon = MonitorFromWindow(me, MONITOR_DEFAULTTOPRIMARY);
        GetMonitorInfoW(mon, &mut mi);
        let m = mi.rcMonitor;
        let own = GetCurrentProcessId();
        let mut h = GetTopWindow(null_mut());
        while !h.is_null() {
            let w = h;
            h = GetWindow(h, GW_HWNDNEXT);
            if IsWindowVisible(w) == 0 || IsIconic(w) != 0 || pid_of(w) == own { continue }
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(w, &mut r);
            if r.right - r.left < 120 || r.bottom - r.top < 80 || r.right <= m.left || r.left >= m.right || r.bottom <= m.top || r.top >= m.bottom { continue }
            let covers = r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
            let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
            if ex & WS_EX_TRANSPARENT != 0 || ex & WS_EX_TOOLWINDOW != 0 || (ex & WS_EX_TOPMOST != 0 && w != GetForegroundWindow()) { continue }
            let mut cloak = 0u32;
            DwmGetWindowAttribute(w, 14, &mut cloak as *mut _ as _, 4);
            if cloak != 0 { continue }
            let mut c = [0u16; 40];
            let n = GetClassNameW(w, c.as_mut_ptr(), 40);
            let c = String::from_utf16_lossy(&c[..n.max(0) as usize]);
            if ["Progman", "WorkerW", "Shell_TrayWnd"].contains(&c.as_str()) { return false }
            let exe = exe_of(pid_of(w)).to_lowercase();
            if ["snippingtool.exe", "screenclippinghost.exe", "textinputhost.exe", "shellexperiencehost.exe"].iter().any(|e| exe.ends_with(e)) { continue }
            // o Chrome continua "maximizado" em tela cheia; o que muda é que ele perde a moldura e o título
            let st = GetWindowLongPtrW(w, GWL_STYLE) as u32;
            return covers && (IsZoomed(w) == 0 || (st & WS_THICKFRAME == 0 && st & WS_CAPTION != WS_CAPTION));
        }
        false
    }
}

#[cfg(test)]
mod tests {
    /// LOJA=caminho.exe grava o ícone encontrado em %TEMP%\mywin-icone.raw (64x64, BGRA).
    /// ICONES=lista.txt (um .exe ou .lnk por linha) mostra quais ficariam sem ícone.
    #[test]
    fn todos_os_icones() {
        let Ok(list) = std::env::var("ICONES") else { return };
        unsafe { windows_sys::Win32::System::Ole::OleInitialize(std::ptr::null()) };
        let (mut n, mut bad, mut arts, mut seen) = (0, vec![], vec![], std::collections::HashSet::new());
        for l in std::fs::read_to_string(list).unwrap().lines().map(str::trim).filter(|l| !l.is_empty()) {
            let p = super::make_pin(std::path::Path::new(l));
            n += 1;
            if !seen.insert(if p.exe.is_empty() { p.path.to_lowercase() } else { p.exe.to_lowercase() }) { continue }
            match super::load_art(&p.exe, &p.path, 0).or_else(|| super::find_art(&p.exe, &p.path, 0)) {
                Some(mut a) => { if let Some(x) = crate::pix::known(&p.exe) { a.pix = x } println!("{} {}", arts.len(), p.name); arts.push((p.name, a)) }
                None => bad.push(format!("{l} -> {}", p.exe)),
            }
        }
        println!("{n} testados, {} sem icone\n{}", bad.len(), bad.join("\n"));
        // folha com o original e a versão em pixel art de cada um, em %TEMP%\mywin-icones.bmp
        let (cols, cw, ch) = (10, 132, 72);
        let rows = (arts.len() as i32 + cols - 1) / cols;
        let mut cv = super::Canvas::new(cols * cw, rows * ch);
        cv.rect(0, 0, cols * cw, rows * ch, 0x3A3A48, 1.0);
        let k = super::Config::default().look();
        for (i, (name, a)) in arts.into_iter().enumerate() {
            let (x, y, ic) = (i as i32 % cols * cw, i as i32 / cols * ch, Some(a));
            super::tile(&mut cv, &ic, &name, x + 4, y + 4, 56, 3, &k, 0.0);
            super::tile(&mut cv, &ic, &name, x + 66, y + 4, 60, 4, &k, 0.0);
        }
        let (w, h) = (cols * cw, rows * ch);
        let mut f = b"BM".to_vec();
        for v in [54 + w * h * 4, 0, 54, 40, w, -h, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend(v.to_le_bytes()) }
        f.extend(cv.px.iter().flat_map(|p| (p | 0xFF00_0000).to_le_bytes()));
        std::fs::write(std::env::temp_dir().join("mywin-icones.bmp"), f).unwrap();
    }
    #[test]
    fn familia_do_pacote() {
        assert_eq!(super::family("Microsoft.4297127D64EC6", "CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US").as_deref(), Some("Microsoft.4297127D64EC6_8wekyb3d8bbwe"));
    }
    #[test]
    fn icone_da_loja() {
        let Ok(exe) = std::env::var("LOJA") else { return };
        unsafe { windows_sys::Win32::System::Ole::OleInitialize(std::ptr::null()) };
        println!("{:?}", super::store_id(&exe));
        let a = super::store_art(&exe).unwrap_or_else(|e| panic!("sem icone: {e:08x}"));
        std::fs::write(std::env::temp_dir().join("mywin-icone.raw"), a.px.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
    }
}
