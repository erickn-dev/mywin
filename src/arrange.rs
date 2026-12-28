//! Arranjos: guarda quais programas estão abertos e onde fica cada janela, e refaz tudo com um clique.
use crate::bar::Item;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, PartialEq, Debug)]
pub struct Slot { pub key: String, pub path: String, pub rect: [i32; 4], pub max: bool }
#[derive(Clone, PartialEq, Debug)]
pub struct Layout { pub name: String, pub slots: Vec<Slot> }

fn placement(h: HWND) -> WINDOWPLACEMENT { unsafe { let mut p: WINDOWPLACEMENT = std::mem::zeroed(); p.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32; GetWindowPlacement(h, &mut p); p } }
/// Janelas abertas agora, menos as minimizadas.
pub fn capture(items: &[Item]) -> Vec<Slot> {
    let mut v = vec![];
    for it in items { for &w in &it.wins {
        let h = w as HWND;
        if unsafe { IsIconic(h) } != 0 { continue }
        let p = placement(h);
        let mut r = p.rcNormalPosition;
        let max = p.showCmd == SW_SHOWMAXIMIZED as u32;
        // janela encaixada num lado (Win+seta): vale o lugar em que ela está de fato
        if !max { let mut q: RECT = unsafe { std::mem::zeroed() }; if unsafe { GetWindowRect(h, &mut q) } != 0 { r = q } }
        v.push(Slot { key: it.key().clone(), path: it.path.clone(), rect: [r.left, r.top, r.right, r.bottom], max })
    } }
    v
}
fn place(h: HWND, s: &Slot) {
    unsafe {
        let [l, t, r, b] = s.rect;
        if IsIconic(h) != 0 || IsZoomed(h) != 0 { ShowWindowAsync(h, SW_SHOWNOACTIVATE); }
        // maximizada: primeiro vai para o monitor certo
        SetWindowPos(h, std::ptr::null_mut(), l, t, r - l, b - t, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        if s.max { ShowWindowAsync(h, SW_SHOWMAXIMIZED); }
    }
}

/// Arranjo sendo refeito: os programas que faltavam levam um tempo para abrir.
pub struct Job { left: Vec<Slot>, used: Vec<isize>, seen: Vec<(isize, u8)>, fresh: bool, ticks: u32 }
impl Job {
    pub fn new(l: &Layout) -> Self { Job { left: l.slots.clone(), used: vec![], seen: vec![], fresh: true, ticks: 0 } }
    /// Arruma o que já existe. Na primeira vez devolve o que precisa ser aberto; `None` quando acabou.
    pub fn step(&mut self, items: &[Item]) -> Option<Vec<String>> {
        self.ticks += 1;
        let (fresh, used, seen) = (std::mem::take(&mut self.fresh), &mut self.used, &mut self.seen);
        self.left.retain(|s| {
            let Some(it) = items.iter().find(|i| i.key().eq_ignore_ascii_case(&s.key)) else { return true };
            let Some(&w) = it.wins.iter().find(|w| !used.contains(w)) else { return true };
            // janela que acabou de nascer pode ser só a de carregamento: espera ela se firmar
            if !fresh {
                let i = seen.iter().position(|q| q.0 == w).unwrap_or_else(|| { seen.push((w, 0)); seen.len() - 1 });
                seen[i].1 += 1;
                if seen[i].1 < 3 { return true }
            }
            place(w as HWND, s);
            used.push(w);
            false
        });
        if self.left.is_empty() || self.ticks > 40 { return None }
        let mut open: Vec<String> = vec![];
        if fresh { for s in &self.left { let running = items.iter().any(|i| i.key().eq_ignore_ascii_case(&s.key) && !i.wins.is_empty()); if !running && !s.path.is_empty() && !open.contains(&s.path) { open.push(s.path.clone()) } } }
        Some(open)
    }
}
