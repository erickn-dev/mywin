//! Escolhe em qual aba a notch abre: soma o que acabou de acontecer com o costume da pessoa em cada app.
//! Tudo local: só uma contagem por app na configuração.
use std::collections::HashMap;

pub const N: usize = 6;
pub type Habits = HashMap<String, [f32; N]>;

#[derive(Default)]
pub struct Now { pub app: String, pub event: Option<usize>, pub copied: Option<u64>, pub shot: Option<u64>, pub noted: Option<u64>, pub from: String, pub playing: bool, pub remind: Option<u64>, pub count: [usize; N] }

pub fn pick(h: &Habits, n: &Now) -> usize {
    let mut s = [0f32; N];
    s[0] = 0.3 + if n.playing { 1.2 } else { 0.0 };
    // costume neste app pesa mais que o costume geral
    for (key, w) in [(n.app.as_str(), 2.2), ("*", 1.0)] {
        let Some(c) = h.get(key) else { continue };
        let t: f32 = c.iter().sum();
        if t < 1.0 { continue }
        for i in 0..N { s[i] += w * (t / 4.0).min(1.0) * c[i] / t }
    }
    if n.copied.is_some_and(|t| t < 30) { s[4] += 3.0 }
    // acabou de tirar um print: quer enviá-lo
    if n.shot.is_some_and(|t| t < 120) { s[4] += 4.0 }
    if n.noted.is_some_and(|t| t < 600) { s[1] += 2.4 * trust(h, &n.from) }
    if n.remind.is_some_and(|t| t < 300) { s[5] += 2.0 }
    // aba vazia raramente é o que se procura
    for i in 1..N { if n.count[i] == 0 { s[i] -= 1.5 } }
    if let Some(e) = n.event { s[e] += 6.0 }
    (0..N).fold(0, |b, i| if s[i] > s[b] { i } else { b })
}

/// Avisos que ninguém procura na notch: a pessoa acabou de fazer aquilo, como tirar um print.
pub fn silent(aumid: &str) -> bool { let a = aumid.to_lowercase(); ["screensketch", "snippingtool", "screenclip"].iter().any(|s| a.contains(s)) }

/// Quanto vale um aviso deste app: cai quando a pessoa sai da aba, volta quando ela usa.
fn trust(h: &Habits, app: &str) -> f32 { h.get(&format!("aviso:{app}")).map_or(1.0, |c| (c[1] + 1.0) / (c[1] + c[0] * 1.5 + 1.0)) }
pub fn judge(h: &mut Habits, app: &str, useful: bool) {
    if app.is_empty() { return }
    let c = h.entry(format!("aviso:{app}")).or_default();
    for v in c.iter_mut() { *v *= 0.93 }
    c[useful as usize] += 1.0;
}

pub fn learn(h: &mut Habits, app: &str, tab: usize) {
    for k in [app, "*"] {
        if k.is_empty() { continue }
        let c = h.entry(k.to_string()).or_default();
        for v in c.iter_mut() { *v *= 0.93 } // hábitos antigos perdem força
        c[tab] += 1.0;
    }
    if h.len() > 60 { if let Some(k) = h.iter().filter(|q| q.0 != "*" && q.0 != app).min_by(|a, b| a.1.iter().sum::<f32>().total_cmp(&b.1.iter().sum::<f32>())).map(|q| q.0.clone()) { h.remove(&k); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn now() -> Now { Now { app: "code".into(), count: [0, 3, 2, 1, 4, 0], ..Default::default() } }
    #[test] fn contexto() {
        let h = Habits::new();
        assert_eq!(pick(&h, &now()), 0);
        assert_eq!(pick(&h, &Now { copied: Some(5), playing: true, ..now() }), 4);
        assert_eq!(pick(&h, &Now { noted: Some(60), playing: true, ..now() }), 1);
        assert_eq!(pick(&h, &Now { event: Some(2), copied: Some(1), ..now() }), 2);
    }
    #[test] fn print_abre_copiados() {
        let h = Habits::new();
        assert_eq!(pick(&h, &Now { shot: Some(20), noted: Some(5), playing: true, ..now() }), 4);
        assert_eq!(pick(&h, &Now { shot: Some(900), playing: true, ..now() }), 0);
    }
    #[test] fn avisos_ignorados() {
        let mut h = Habits::new();
        let n = || Now { noted: Some(60), playing: true, from: "loja".into(), ..now() };
        assert_eq!(pick(&h, &n()), 1);
        judge(&mut h, "loja", false);
        judge(&mut h, "loja", false);
        assert_eq!(pick(&h, &n()), 0);
        assert_eq!(pick(&h, &Now { from: "outro".into(), ..n() }), 1);
        for _ in 0..4 { judge(&mut h, "loja", true) }
        assert_eq!(pick(&h, &n()), 1);
        assert!(silent("Microsoft.ScreenSketch_8wekyb3d8bbwe!App"));
    }
    #[test] fn aprende_por_app() {
        let mut h = Habits::new();
        for _ in 0..5 { learn(&mut h, "code", 4) }
        for _ in 0..5 { learn(&mut h, "discord", 2) }
        assert_eq!(pick(&h, &Now { playing: true, ..now() }), 4);
        assert_eq!(pick(&h, &Now { app: "discord".into(), playing: true, ..now() }), 2);
    }
    #[test] fn muda_de_ideia() {
        let mut h = Habits::new();
        for _ in 0..20 { learn(&mut h, "code", 4) }
        for _ in 0..14 { learn(&mut h, "code", 3) }
        assert_eq!(pick(&h, &now()), 3);
    }
}
