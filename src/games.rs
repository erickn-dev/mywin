//! Jogos recentes: junta o que a Steam, a Epic, o Prism Launcher e o próprio Windows já registram neste PC. Nada sai daqui.
use crate::canvas::wide;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::{Arc, Mutex};
use windows_sys::Win32::System::Registry::*;

/// Capa em pé (2:3) ou, na falta dela, o ícone do jogo com transparência.
pub struct Pic { pub cover: bool, pub px: Vec<u32> }
pub const CW: i32 = 114;
pub const CH: i32 = 171;
const KEEP: usize = 16;

#[derive(Clone)]
pub struct Game { pub name: String, /** segundos desde 1970; 0 = nunca jogado */ pub at: u64, pub run: String, pub args: String, pub pic: Option<Arc<Pic>>, art: String, dir: String }
impl Game {
    /// De onde o lançador tira um ícone quadrado.
    pub fn icon(&self) -> String { if self.art.starts_with("steam:") || self.art.starts_with("png:") { self.run.clone() } else { self.art.clone() } }
}
impl PartialEq for Game { fn eq(&self, o: &Self) -> bool { self.name == o.name && self.at == o.at && self.run == o.run && self.args == o.args && self.pic.is_some() == o.pic.is_some() } }

pub static FOUND: Mutex<Option<Vec<Game>>> = Mutex::new(None);

/// "há 2 h", "ontem"...
pub fn since(at: u64, now: u64) -> String {
    if at == 0 { return "ainda não jogado".into() }
    let m = now.saturating_sub(at) / 60;
    match m {
        0..=59 => "agora há pouco".into(),
        60..=1439 => format!("há {} h", m / 60),
        1440..=2879 => "ontem".into(),
        2880..=43199 => format!("há {} dias", m / 1440),
        43200..=86399 => "há 1 mês".into(),
        86400..=525599 => format!("há {} meses", m / 43200),
        _ => "há mais de um ano".into(),
    }
}

fn reg(root: HKEY, key: &str, name: &str) -> Option<String> {
    let (mut b, mut n) = ([0u16; 600], 1200u32);
    let ok = unsafe { RegGetValueW(root, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as _, &mut n) } == 0;
    ok.then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])).filter(|s| !s.is_empty())
}
fn env(k: &str) -> PathBuf { PathBuf::from(std::env::var_os(k).unwrap_or_default()) }
fn under(p: &str, dir: &str) -> bool { !dir.is_empty() && p.to_lowercase().replace('/', "\\").starts_with(&(dir.to_lowercase().replace('/', "\\").trim_end_matches('\\').to_string() + "\\")) }

/// Pares "chave" "valor" dos arquivos da Steam, uma por linha.
fn pairs(s: &str) -> impl Iterator<Item = (String, String)> + '_ {
    s.lines().filter_map(|l| { let v: Vec<&str> = l.split('"').collect(); (v.len() >= 5).then(|| (v[1].to_lowercase(), v[3].replace("\\\\", "\\"))) })
}
fn steam() -> Vec<Game> {
    let Some(root) = reg(HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath") else { return vec![] };
    let root = PathBuf::from(root);
    let mut libs = vec![root.clone()];
    if let Ok(s) = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
        for (k, v) in pairs(&s) { if k == "path" && !libs.iter().any(|l| l.to_string_lossy().replace('/', "\\").eq_ignore_ascii_case(&v)) { libs.push(v.into()) } }
    }
    let mut out = vec![];
    for l in libs {
        for f in std::fs::read_dir(l.join("steamapps")).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            let Some(id) = n.strip_prefix("appmanifest_").and_then(|n| n.strip_suffix(".acf")) else { continue };
            let Ok(s) = std::fs::read_to_string(f.path()) else { continue };
            let m: HashMap<String, String> = pairs(&s).fold(HashMap::new(), |mut m, (k, v)| { m.entry(k).or_insert(v); m });
            let get = |k: &str| m.get(k).cloned().unwrap_or_default();
            let (name, flags) = (get("name"), get("stateflags").parse::<u32>().unwrap_or(0));
            // 4 = instalado; ferramentas da Steam não são jogos
            if flags & 4 == 0 || id == "228980" || ["Proton ", "Steam Linux Runtime", "Steamworks "].iter().any(|p| name.starts_with(p)) { continue }
            out.push(Game { at: get("lastplayed").parse().unwrap_or(0), run: format!("steam://rungameid/{id}"), args: String::new(), pic: None, art: format!("steam:{}|{id}", root.display()),
                dir: l.join("steamapps/common").join(get("installdir")).to_string_lossy().into_owned(), name });
        }
    }
    out
}
fn epic() -> Vec<Game> {
    std::fs::read_dir(env("ProgramData").join("Epic\\EpicGamesLauncher\\Data\\Manifests")).into_iter().flatten().flatten().filter_map(|f| {
        if !f.path().extension()?.eq_ignore_ascii_case("item") { return None }
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(f.path()).ok()?).ok()?;
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        if !v["AppCategories"].as_array()?.iter().any(|c| c == "games") || s("AppName").is_empty() { return None }
        let exe = Path::new(&s("InstallLocation")).join(s("LaunchExecutable"));
        if !exe.is_file() { return None }
        Some(Game { name: s("DisplayName"), at: 0, run: format!("com.epicgames.launcher://apps/{}%3A{}%3A{}?action=launch&silent=true", s("CatalogNamespace"), s("CatalogItemId"), s("AppName")), args: String::new(), pic: None, art: exe.to_string_lossy().into_owned(), dir: s("InstallLocation") })
    }).collect()
}
/// Cada instância do Prism Launcher é um Minecraft à parte e abre direto no jogo.
fn prism() -> Vec<Game> {
    let home = env("APPDATA").join("PrismLauncher");
    let Some(exe) = [env("LOCALAPPDATA").join("Programs\\PrismLauncher\\prismlauncher.exe"), env("ProgramFiles").join("PrismLauncher\\prismlauncher.exe")].into_iter().find(|p| p.is_file()) else { return vec![] };
    std::fs::read_dir(home.join("instances")).into_iter().flatten().flatten().filter_map(|d| {
        let s = std::fs::read_to_string(d.path().join("instance.cfg")).ok()?;
        let get = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).unwrap_or("").trim().trim_matches('"').to_string();
        let id = d.file_name().to_string_lossy().into_owned();
        let icon = ["png", "jpg", "jpeg"].iter().map(|e| home.join("icons").join(format!("{}.{e}", get("iconKey")))).find(|p| p.is_file());
        let name = Some(get("name")).filter(|n| !n.is_empty()).unwrap_or(id.clone());
        Some(Game { name: format!("Minecraft: {name}"), at: get("lastLaunchTime").parse::<u64>().unwrap_or(0) / 1000, run: exe.to_string_lossy().into_owned(), args: format!("--launch \"{id}\""), pic: None,
            art: icon.map_or_else(|| exe.to_string_lossy().into_owned(), |p| format!("png:{}", p.display())), dir: String::new() })
    }).collect()
}

/// Descrição gravada no próprio executável.
fn described(exe: &str) -> Option<String> {
    use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    unsafe {
        let p = wide(exe);
        let n = GetFileVersionInfoSizeW(p.as_ptr(), null_mut());
        if n == 0 { return None }
        let mut b = vec![0u8; n as usize];
        if GetFileVersionInfoW(p.as_ptr(), 0, n, b.as_mut_ptr() as _) == 0 { return None }
        let (mut v, mut l) = (null_mut(), 0u32);
        if VerQueryValueW(b.as_ptr() as _, wide("\\VarFileInfo\\Translation").as_ptr(), &mut v, &mut l) == 0 || l < 4 { return None }
        let t = std::slice::from_raw_parts(v as *const u16, 2);
        let q = format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", t[0], t[1]);
        if VerQueryValueW(b.as_ptr() as _, wide(&q).as_ptr(), &mut v, &mut l) == 0 || l < 2 { return None }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(v as *const u16, l as usize));
        Some(s.trim_matches(['\0', ' ']).to_string()).filter(|s| !s.is_empty())
    }
}
/// Atalho do menu Iniciar cujo nome começa com o do jogo: costuma ser o jeito certo de entrar (com o login do launcher).
fn link(name: &str) -> Option<String> {
    fn walk(d: &Path, name: &str, depth: u8) -> Option<PathBuf> {
        for e in std::fs::read_dir(d).ok()?.flatten() {
            let p = e.path();
            if p.is_dir() { if depth > 0 { if let Some(r) = walk(&p, name, depth - 1) { return Some(r) } } }
            else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) && p.file_stem().is_some_and(|s| { let s = s.to_string_lossy().to_lowercase(); s.starts_with(name) && !s.contains("uninstall") && !s.contains("desinstalar") }) { return Some(p) }
        }
        None
    }
    let name = name.to_lowercase();
    if name.chars().count() < 4 { return None }
    ["APPDATA", "ProgramData"].iter().find_map(|v| walk(&env(v).join("Microsoft\\Windows\\Start Menu\\Programs"), &name, 3)).map(|p| p.to_string_lossy().into_owned())
}
/// (identidade, momento) de cada jogo que o Windows reconheceu: caminho do .exe ou "Família!App" da Store.
fn windows() -> Vec<(String, u64)> {
    const KEY: &str = "System\\GameConfigStore\\Children";
    let mut out = vec![];
    unsafe {
        let mut h: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, wide(KEY).as_ptr(), 0, KEY_READ, &mut h) != 0 { return out }
        for i in 0.. {
            let (mut b, mut n) = ([0u16; 80], 80u32);
            if RegEnumKeyExW(h, i, b.as_mut_ptr(), &mut n, null_mut(), null_mut(), null_mut(), null_mut()) != 0 { break }
            let k = format!("{KEY}\\{}", String::from_utf16_lossy(&b[..n as usize]));
            let (mut t, mut l) = (0u64, 8u32);
            if RegGetValueW(HKEY_CURRENT_USER, wide(&k).as_ptr(), wide("LastAccessed").as_ptr(), RRF_RT_REG_QWORD, null_mut(), &mut t as *mut _ as _, &mut l) != 0 { continue }
            let at = (t / 10_000_000).saturating_sub(11_644_473_600);
            let id = reg(HKEY_CURRENT_USER, &k, "MatchedExeFullPath").or_else(|| reg(HKEY_CURRENT_USER, &k, "UtmItemId")?.strip_prefix("P~").map(str::to_string));
            if let Some(id) = id { out.push((id, at)) }
        }
        RegCloseKey(h);
    }
    out
}
/// Programas que o Windows às vezes confunde com jogos: launchers, navegadores e apps feitos em Electron.
fn not_game(exe: &Path) -> bool {
    let n = exe.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let p = exe.to_string_lossy().to_lowercase();
    ["java.exe", "javaw.exe", "steam.exe", "epicgameslauncher.exe", "riotclientservices.exe", "prismlauncher.exe", "chrome.exe", "msedge.exe", "obs64.exe"].contains(&n.as_str())
        || p.contains("\\google\\play games\\") || exe.parent().is_some_and(|d| d.join("chrome_100_percent.pak").exists() || d.join("LICENSE.electron.txt").exists())
}

/// O programa é um jogo? Vale o que as lojas instalaram e o que o Windows já reconheceu como jogo.
pub fn is_game(exe: &str, title: &str, known: &[Game]) -> bool {
    let low = exe.to_lowercase().replace('/', "\\");
    // o Minecraft roda no Java, que também abre muitos programas comuns
    if low.ends_with("\\javaw.exe") { return title.to_lowercase().contains("minecraft") }
    if low.is_empty() || low.contains("\\wallpaper_engine\\") || not_game(Path::new(exe)) { return false }
    low.contains("\\steamapps\\common\\") || known.iter().any(|g| under(&low, &g.dir)) || windows().iter().any(|(id, _)| same_app(id, &low))
}
/// Compara com o registro do Windows: caminho do .exe ou "Nome_editor!App", que mora em WindowsApps\Nome_versão_editor.
fn same_app(id: &str, low: &str) -> bool {
    let id = id.to_lowercase();
    if id.contains('\\') { return id == low }
    id.split_once('_').is_some_and(|(n, _)| low.contains(&format!("\\windowsapps\\{n}_")))
}

fn list() -> Vec<Game> {
    let mut v = steam();
    v.extend(epic());
    v.extend(prism());
    let mut store: Vec<(String, u64)> = vec![];
    for (id, at) in windows() {
        if let Some(g) = v.iter_mut().find(|g| under(&id, &g.dir)) { g.at = g.at.max(at); continue }
        if !id.contains('\\') { store.push((id, at)); continue }
        // o Minecraft oficial roda num Java guardado dentro da pasta do launcher: quem abre é o launcher
        let low = id.to_lowercase();
        if let Some(f) = low.find("\\packages\\").and_then(|i| id[i + 10..].split('\\').next()) { store.push((format!("{f}!"), at)); continue }
        let exe = Path::new(&id);
        if low.contains("\\steamapps\\") || !exe.is_file() || not_game(exe) { continue }
        let stem = exe.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let mut name = described(&id).unwrap_or(stem);
        for s in ["-Win64-Shipping", " Client", " (64-bit)", " (32-bit)"] { if let Some(n) = name.strip_suffix(s) { name = n.trim().to_string() } }
        if name.is_empty() { continue }
        v.push(Game { at, run: link(&name).unwrap_or(id.clone()), args: String::new(), pic: None, art: id.clone(), dir: exe.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(), name });
    }
    // "Família!" sem o app vem do Java acima: vale para o app da mesma família
    let (loose, apps): (Vec<_>, Vec<_>) = store.into_iter().partition(|s| s.0.ends_with('!'));
    for (id, at) in apps {
        let at = loose.iter().filter(|l| id.starts_with(&l.0)).map(|l| l.1).fold(at, u64::max);
        let run = format!("shell:AppsFolder\\{id}");
        // desinstalado: o Windows não acha mais o nome
        let Some(name) = crate::bar::shell_name(&run) else { continue };
        v.push(Game { name, at, art: run.clone(), run, args: String::new(), pic: None, dir: String::new() });
    }
    v.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.name.cmp(&b.name)));
    v.truncate(KEEP);
    v
}

fn picture(art: &str) -> Option<Pic> {
    if let Some((root, id)) = art.strip_prefix("steam:").and_then(|s| s.rsplit_once('|')) {
        let base = Path::new(root).join("appcache/librarycache");
        let dir = base.join(id);
        let names = ["library_600x900.jpg", "library_capsule.jpg", "library_600x900_2x.jpg"];
        let mut all: Vec<PathBuf> = names.iter().map(|n| dir.join(n)).collect();
        // as versões novas da Steam guardam cada imagem numa subpasta
        for d in std::fs::read_dir(&dir).into_iter().flatten().flatten().filter(|d| d.path().is_dir()) { all.extend(names.iter().map(|n| d.path().join(n))) }
        all.push(base.join(format!("{id}_library_600x900.jpg")));
        all.push(dir.join("header.jpg"));
        return all.iter().find_map(|p| crate::photo::small(&p.to_string_lossy(), CW, CH)).map(|px| Pic { cover: true, px });
    }
    let i = crate::canvas::ICON;
    if let Some(p) = art.strip_prefix("png:") { return crate::photo::small(p, i, i).map(|px| Pic { cover: false, px }) }
    crate::bar::shell_picture(art).map(|px| Pic { cover: false, px })
}

/// Procura os jogos em segundo plano e avisa a janela principal.
pub fn scan(main: isize, msg: u32, w: usize) {
    static CACHE: Mutex<Option<HashMap<String, Arc<Pic>>>> = Mutex::new(None);
    std::thread::spawn(move || {
        unsafe { windows_sys::Win32::System::Ole::OleInitialize(std::ptr::null()) };
        let mut v = list();
        {
            let mut c = CACHE.lock().unwrap();
            let c = c.get_or_insert_with(HashMap::new);
            for g in &mut v {
                g.pic = c.get(&g.art).cloned();
                if g.pic.is_none() { if let Some(p) = picture(&g.art) { let p = Arc::new(p); c.insert(g.art.clone(), p.clone()); g.pic = Some(p) } }
            }
            c.retain(|k, _| v.iter().any(|g| g.art == *k));
        }
        *FOUND.lock().unwrap() = Some(v);
        unsafe {
            windows_sys::Win32::System::Ole::OleUninitialize();
            windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(main as _, msg, w, 0);
        }
    });
}

/// Jogos inventados para a prévia dos temas.
pub fn sample() -> Vec<Game> {
    [("Corrida no Cerrado", 0xE8703A_u32, 0x5A1E3Cu32), ("Ilha do Farol", 0x3AA0D8, 0x0E2A52), ("Reino de Barro", 0xD8B04A, 0x4A2A12), ("Estação Lunar", 0x9A7AE0, 0x1A1238)].iter().enumerate().map(|(i, s)| Game {
        name: s.0.into(), at: 100_000_000 - 7200 * (i as u64 * 9 + 1), run: String::new(), args: String::new(), art: String::new(), dir: String::new(),
        pic: Some(Arc::new(Pic { cover: true, px: (0..CW * CH).map(|p| { let (x, y) = (p % CW, p / CW); let sun = (x - 57).pow(2) + (y - 58).pow(2) < 900; if sun { 0xFFFFF0D0 } else if y > 100 + ((x + i as i32 * 23) % 40 - 20).abs() { 0xFF00_0000 | s.2 } else { 0xFF00_0000 | crate::scene::mix(s.1, s.2, y as f32 / 220.0) } }).collect() })) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arquivo_da_steam() {
        let v: Vec<_> = pairs("\"AppState\"\n{\n\t\"name\"\t\t\"Jogo Bom\"\n\t\"path\"\t\t\"D:\\\\Jogos\\\\Steam\"\n}").collect();
        assert_eq!(v, [("name".to_string(), "Jogo Bom".to_string()), ("path".to_string(), "D:\\Jogos\\Steam".to_string())]);
    }
    #[test]
    fn pasta_do_jogo() {
        assert!(under("C:\\Jogos\\Half-Life\\hl.exe", "c:/jogos/half-life"));
        assert!(!under("C:\\Jogos\\Half-Life 2\\hl2.exe", "c:/jogos/half-life"));
        assert!(!under("C:\\x.exe", ""));
    }
    #[test]
    fn reconhece_jogo() {
        assert!(is_game("D:\\SteamLibrary\\steamapps\\common\\Terraria\\Terraria.exe", "", &[]));
        assert!(is_game("C:\\java\\bin\\javaw.exe", "Minecraft 1.21", &[]));
        assert!(!is_game("C:\\java\\bin\\javaw.exe", "Imposto de Renda", &[]));
        assert!(!is_game("C:\\Windows\\explorer.exe", "", &[]));
        assert!(same_app("Microsoft.MinecraftUWP_8wekyb3d8bbwe!App", "c:\\program files\\windowsapps\\microsoft.minecraftuwp_1.21.0_x64__8wekyb3d8bbwe\\minecraft.windows.exe"));
    }
    #[test]
    fn quando() {
        let now = 1_000_000_000;
        for (s, t) in [(60, "agora há pouco"), (7300, "há 2 h"), (100_000, "ontem"), (300_000, "há 3 dias"), (3_000_000, "há 1 mês"), (90_000_000, "há mais de um ano")] { assert_eq!(since(now - s, now), t) }
    }
    /// Mostra o que foi achado neste PC: cargo test jogos_daqui -- --nocapture --ignored
    #[test]
    #[ignore]
    fn jogos_daqui() {
        unsafe { windows_sys::Win32::System::Ole::OleInitialize(std::ptr::null()) };
        let mut v = list();
        for g in &mut v { g.pic = picture(&g.art).map(Arc::new) }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        for from in [0usize, 4, 8] {
            let d = crate::widgets::Data { t: 0.0, news: None, from: 0, photos: &Default::default(), topic: 0, unix: now, rates: &[], coins: [0; 3], tasks: &[], task_from: 0, games: Some(&v), games_from: from, going: "", hover: None, now: crate::widgets::Now { hour: 1, min: 1, day: 1, month: 1, dow: 1 }, weather: None, city: "", stats: Default::default(), daily: &Default::default(), reminders: &[], stickies: &[], pc: None };
            let c = crate::widgets::render(6, 2, &crate::config::Config::default().look(), &d, None);
            let mut f = b"BM".to_vec();
            for q in [c.px.len() as u32 * 4 + 54, 0, 54, 40, c.w as u32, (-c.h) as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend_from_slice(&q.to_le_bytes()) }
            for p in &c.px { f.extend_from_slice(&(p | 0xFF00_0000).to_le_bytes()) }
            std::fs::write(std::env::temp_dir().join(format!("mywin-jogos{from}.bmp")), f).unwrap();
        }
        for g in v { let p = picture(&g.art); println!("{} | {} | {} {} | {}", g.name, g.at, g.run, g.args, p.map_or("SEM IMAGEM", |p| if p.cover { "capa" } else { "icone" })) }
    }
}
