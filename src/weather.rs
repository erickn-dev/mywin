//! Clima via Open-Meteo. Só acessa a internet depois que a pessoa informa a cidade.
use crate::canvas::wide;
use serde_json::Value;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::*;

#[derive(Clone, Default, PartialEq)]
pub struct Weather { pub temp: i32, pub code: i32, pub day: bool, pub max: i32, pub min: i32, pub rise: String, pub set: String }

fn get(host: &str, path: &str) -> Option<Value> { serde_json::from_slice(&bytes(host, path)?).ok() }
/// Baixa uma página por HTTPS, até 3 MB.
pub fn bytes(host: &str, path: &str) -> Option<Vec<u8>> {
    unsafe {
        let (agent, host, path, verb) = (wide("MyWin/0.1"), wide(host), wide(path), wide("GET"));
        let s = WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0);
        if s.is_null() { return None }
        WinHttpSetTimeouts(s, 8000, 8000, 8000, 8000);
        let c = WinHttpConnect(s, host.as_ptr(), 443, 0);
        let r = if c.is_null() { null_mut() } else {
            WinHttpOpenRequest(c, verb.as_ptr(), path.as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE)
        };
        let mut body = Vec::new();
        let mut ok = false;
        if !r.is_null() && WinHttpSendRequest(r, null(), 0, null(), 0, 0, 0) != 0 && WinHttpReceiveResponse(r, null_mut()) != 0 {
            let mut buf = [0u8; 8192];
            loop {
                let mut n = 0u32;
                if WinHttpReadData(r, buf.as_mut_ptr() as _, buf.len() as u32, &mut n) == 0 { break }
                if n == 0 { ok = true; break }
                body.extend_from_slice(&buf[..n as usize]);
                if body.len() > 3 << 20 { break }
            }
        }
        for h in [r, c, s] { if !h.is_null() { WinHttpCloseHandle(h); } }
        ok.then_some(body)
    }
}

/// Ok(None) = a busca funcionou, mas a cidade não existe.
pub fn find_city(name: &str) -> Result<Option<(String, f64, f64)>, ()> {
    let q: String = name.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let v = get("geocoding-api.open-meteo.com", &format!("/v1/search?name={q}&count=1&language=pt&format=json")).ok_or(())?;
    let r = &v["results"][0];
    Ok((|| Some((r["name"].as_str()?.to_string(), r["latitude"].as_f64()?, r["longitude"].as_f64()?)))())
}

pub fn fetch(lat: f64, lon: f64) -> Option<Weather> {
    let v = get("api.open-meteo.com", &format!("/v1/forecast?latitude={lat:.2}&longitude={lon:.2}&current=temperature_2m,weather_code,is_day&daily=sunrise,sunset,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=1"))?;
    let (c, d) = (&v["current"], &v["daily"]);
    let r = |x: &Value| x.as_f64().map(|f| f.round() as i32);
    let hm = |x: &Value| x.as_str().and_then(|s| s.split('T').nth(1)).unwrap_or("--:--").to_string();
    Some(Weather {
        temp: r(&c["temperature_2m"])?, code: c["weather_code"].as_i64()? as i32, day: c["is_day"].as_i64() == Some(1),
        max: r(&d["temperature_2m_max"][0])?, min: r(&d["temperature_2m_min"][0])?,
        rise: hm(&d["sunrise"][0]), set: hm(&d["sunset"][0]),
    })
}

pub fn describe(code: i32) -> &'static str {
    match code { 0 => "Céu limpo", 1 | 2 => "Poucas nuvens", 3 => "Nublado", 45 | 48 => "Neblina", 51..=57 => "Garoa",
        61..=67 | 80..=82 => "Chuva", 71..=77 | 85 | 86 => "Neve", 95..=99 => "Tempestade", _ => "" }
}
