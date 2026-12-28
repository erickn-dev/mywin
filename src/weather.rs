//! Clima via Open-Meteo. Só acessa a internet depois que a pessoa informa a cidade.
use crate::canvas::wide;
use serde_json::Value;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::*;

#[derive(Clone, Default, PartialEq)]
pub struct Weather { pub temp: i32, pub code: i32, pub day: bool, pub max: i32, pub min: i32, pub rise: String, pub set: String, pub feels: i32, pub humid: i32, pub wind: i32, /** começo da primeira hora da lista */ pub from: u64, pub hours: Vec<Hour> }
/// Uma hora da previsão; `rain` é a chance de chuva em %.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Hour { pub h: u32, pub temp: i32, pub code: i32, pub rain: i32, pub day: bool }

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
    let v = get("api.open-meteo.com", &format!("/v1/forecast?latitude={lat:.2}&longitude={lon:.2}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability,is_day&daily=sunrise,sunset,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=2"))?;
    parse(&v, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs())
}
fn parse(v: &Value, now: u64) -> Option<Weather> {
    let (c, d) = (&v["current"], &v["daily"]);
    let r = |x: &Value| x.as_f64().map(|f| f.round() as i32);
    let hm = |x: &Value| x.as_str().and_then(|s| s.split('T').nth(1)).unwrap_or("--:--").to_string();
    // a hora que vale é a da cidade, não a do PC
    let local = (now as i64 + v["utc_offset_seconds"].as_i64().unwrap_or(0)).max(0) as u64;
    let hl = &v["hourly"];
    let hours = (local / 3600 % 24..48).map_while(|i| { let i = i as usize; Some(Hour { h: i as u32 % 24, temp: r(&hl["temperature_2m"][i])?, code: hl["weather_code"][i].as_i64()? as i32, rain: r(&hl["precipitation_probability"][i]).unwrap_or(0), day: hl["is_day"][i].as_i64() == Some(1) }) }).collect();
    Some(Weather {
        feels: r(&c["apparent_temperature"])?, humid: r(&c["relative_humidity_2m"])?, wind: r(&c["wind_speed_10m"])?, from: now - local % 3600, hours,
        temp: r(&c["temperature_2m"])?, code: c["weather_code"].as_i64()? as i32, day: c["is_day"].as_i64() == Some(1),
        max: r(&d["temperature_2m_max"][0])?, min: r(&d["temperature_2m_min"][0])?,
        rise: hm(&d["sunrise"][0]), set: hm(&d["sunset"][0]),
    })
}

pub fn describe(code: i32) -> &'static str {
    match code { 0 => "Céu limpo", 1 | 2 => "Poucas nuvens", 3 => "Nublado", 45 | 48 => "Neblina", 51..=57 => "Garoa",
        61 | 66 => "Chuva fraca", 62..=64 => "Chuva", 65 | 67 => "Chuva forte", 80 | 81 => "Pancadas de chuva", 82 => "Temporal", 71..=77 | 85 | 86 => "Neve", 95..=99 => "Tempestade", _ => "" }
}

pub fn wet(code: i32) -> bool { matches!(code, 51..=67 | 71..=77 | 80..=86 | 95..=99) }
impl Weather {
    /// As horas de agora em diante, mesmo que a última busca tenha sido há algum tempo.
    pub fn ahead(&self, unix: u64) -> &[Hour] { self.hours.get((unix.saturating_sub(self.from) / 3600) as usize..).unwrap_or(&[]) }
    /// As próximas 12 horas de duas em duas; cada par mostra a hora com mais chance de chuva.
    pub fn steps(&self, unix: u64) -> Vec<Hour> { self.ahead(unix).chunks_exact(2).take(6).map(|p| { let w = if p[1].rain > p[0].rain { p[1] } else { p[0] }; Hour { h: p[0].h, temp: p[0].temp, day: p[0].day, ..w } }).collect() }
    /// O que vem por aí, em uma frase, e se é chuva.
    pub fn outlook(&self, unix: u64) -> (String, bool) {
        let v = self.ahead(unix);
        let v = &v[..v.len().min(12)];
        let likely = |q: &Hour| q.rain >= 50 || (wet(q.code) && q.rain >= 35);
        if v.is_empty() { return (String::new(), wet(self.code)) }
        if wet(self.code) { return (v.iter().skip(1).find(|q| !likely(q)).map_or("Continua nas próximas horas".into(), |q| format!("Deve parar lá pelas {}h", q.h)), true) }
        if let Some(i) = v.iter().position(likely) {
            let top = v[i..].iter().take_while(|q| likely(q)).map(|q| q.rain).max().unwrap_or(0);
            return (if i == 0 { format!("Pode chover a qualquer hora ({top}%)") } else { format!("Pode chover às {}h (até {top}%)", v[i].h) }, true);
        }
        let top = v.iter().map(|q| q.rain).max().unwrap_or(0);
        (if top >= 20 { format!("Pouca chance de chuva ({top}%)") } else { "Sem chuva nas próximas horas".into() }, false)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    /// Dia inventado: (chance de chuva, código) por hora a partir das 9h.
    pub fn day(code: i32, list: &[(i32, i32)]) -> Weather {
        Weather { temp: 29, code, day: true, max: 31, min: 24, rise: "05:03".into(), set: "17:28".into(), feels: 33, humid: 72, wind: 9, from: 7200, hours: list.iter().enumerate().map(|(i, q)| Hour { h: (9 + i as u32) % 24, temp: 29 + (i as i32 % 5) - i as i32 / 3, code: q.1, rain: q.0, day: i < 9 }).collect() }
    }
    #[test]
    fn frase_do_tempo() {
        let w = day(1, &[(5, 1), (10, 1), (25, 2), (60, 51), (75, 63), (40, 51), (20, 2), (5, 1)]);
        assert_eq!(w.outlook(7300).0, "Pode chover às 12h (até 75%)");
        assert_eq!(w.outlook(7200 + 3 * 3600).0, "Pode chover a qualquer hora (75%)"); // três horas depois, sem buscar de novo
        assert_eq!(w.steps(7300)[1], Hour { h: 11, temp: w.hours[2].temp, code: 51, rain: 60, day: true });
        assert_eq!(day(63, &[(80, 63), (70, 61), (10, 2)]).outlook(7300).0, "Deve parar lá pelas 11h");
        assert_eq!(day(0, &[(5, 0); 12]).outlook(7300), ("Sem chuva nas próximas horas".into(), false));
        assert_eq!(day(0, &[(5, 0); 2]).outlook(7200 + 90000).0, "");
    }
    #[test]
    fn hora_da_cidade() {
        let h: Vec<i32> = (0..48).collect();
        let v = serde_json::json!({"utc_offset_seconds": -10800, "current": {"temperature_2m": 26.7, "apparent_temperature": 29.9, "relative_humidity_2m": 72, "wind_speed_10m": 8.9, "weather_code": 1, "is_day": 0},
            "hourly": {"temperature_2m": h, "weather_code": h, "precipitation_probability": h, "is_day": h}, "daily": {"sunrise": ["2026-12-28T05:03"], "sunset": ["2026-12-28T17:28"], "temperature_2m_max": [31.4], "temperature_2m_min": [26.3]}});
        let w = parse(&v, 86400 * 20000 + 6 * 3600 + 600).unwrap(); // 06:10 UTC = 03:10 na cidade
        assert_eq!((w.hours[0].h, w.hours[0].rain, w.hours.len(), w.from, w.feels), (3, 3, 45, 86400 * 20000 + 6 * 3600, 30));
    }
}
