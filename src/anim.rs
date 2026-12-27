//! Suavização exponencial: rápida no começo, macia no fim, independente da taxa de quadros.
use std::sync::atomic::{AtomicBool, Ordering};
pub static ON: AtomicBool = AtomicBool::new(true);

/// Aproxima `v` de `to`. Devolve true enquanto ainda há movimento.
pub fn ease(v: &mut f32, to: f32, dt: f32, rate: f32, eps: f32) -> bool {
    if !ON.load(Ordering::Relaxed) || (to - *v).abs() <= eps { *v = to; return false }
    *v += (to - *v) * (1.0 - (-rate * dt).exp());
    true
}
pub fn flag(b: bool) -> f32 { if b { 1.0 } else { 0.0 } }

static LIVE: AtomicBool = AtomicBool::new(false);
static SENT: AtomicBool = AtomicBool::new(false);
static BEAT: std::sync::OnceLock<std::thread::Thread> = std::sync::OnceLock::new();
/// Uma linha de execução espera cada atualização da tela (DwmFlush) e pede um quadro. O WM_TIMER é sempre o último
/// da fila e falha justamente quando o PC está ocupado. Parada, ela não consome nada.
pub fn beat(main: isize, msg: u32) {
    use windows_sys::Win32::{Graphics::Dwm::DwmFlush, System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST}, UI::WindowsAndMessaging::PostMessageW};
    let t = std::thread::spawn(move || {
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
        loop {
            if !LIVE.load(Ordering::Acquire) { std::thread::park(); continue }
            let t = clock();
            unsafe { DwmFlush() };
            if clock() - t < 0.003 { std::thread::sleep(std::time::Duration::from_millis(12)) }
            if LIVE.load(Ordering::Acquire) && !SENT.swap(true, Ordering::AcqRel) && unsafe { PostMessageW(main as _, msg, 0, 0) } == 0 { SENT.store(false, Ordering::Release) }
        }
    });
    let _ = BEAT.set(t.thread().clone());
}
pub fn live(on: bool) { LIVE.store(on, Ordering::Release); if on { if let Some(t) = BEAT.get() { t.unpark() } } }
pub fn taken() { SENT.store(false, Ordering::Release) }

/// Relógio preciso, em segundos. O GetTickCount anda de 15 em 15 ms e faria a animação tremer.
pub fn clock() -> f64 {
    use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
    let (mut c, mut f) = (0i64, 1i64);
    unsafe { QueryPerformanceCounter(&mut c); QueryPerformanceFrequency(&mut f) };
    c as f64 / f as f64
}
