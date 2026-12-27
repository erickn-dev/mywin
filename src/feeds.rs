//! Notícias (RSS do g1, ge, BBC Brasil e Google Notícias) e cotações (AwesomeAPI). Só acessa a internet com o widget ligado.
use crate::weather::bytes;

#[derive(Clone, PartialEq, Debug)]
pub struct News { pub title: String, pub source: String, pub link: String, pub at: u64, pub image: String }
/// Valor em reais e variação do dia, em %.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rate { pub value: f64, pub change: f64 }

pub const TOPICS: [&str; 7] = ["Geral", "Cidade", "Tecnologia", "Esportes", "Economia", "Cultura", "Saúde"];
pub const COINS: [(&str, &str); 7] = [("USD", "Dólar"), ("EUR", "Euro"), ("BTC", "Bitcoin"), ("GBP", "Libra"), ("ETH", "Ethereum"), ("ARS", "Peso arg."), ("JPY", "Iene")];
const REGION: &str = "hl=pt-BR&gl=BR&ceid=BR:pt-419";

pub fn news(topic: usize, city: &str) -> Option<Vec<News>> {
    let get = |host: &str, path: &str, name: &str| -> Option<Vec<News>> {
        let b = bytes(host, path)?;
        let s = String::from_utf8_lossy(&b);
        s.contains("<rss").then(|| parse(&s, name)).filter(|v| !v.is_empty())
    };
    // estas fontes mandam foto; a busca por cidade é do Google Notícias, que não manda
    match topic {
        0 => {
            let (a, b) = (get("g1.globo.com", "/rss/g1/", "g1"), get("feeds.bbci.co.uk", "/portuguese/rss.xml", "BBC Brasil"));
            if let (Some(a), Some(b)) = (&a, &b) {
                let (mut a, mut b) = (a.iter(), b.iter());
                let v: Vec<News> = (0..15).filter_map(|i| if i % 3 == 2 { b.next() } else { a.next() }).cloned().collect();
                return Some(v);
            }
            a.or(b).map(|v| v.into_iter().take(15).collect()).or_else(|| get("news.google.com", &format!("/rss?{REGION}"), ""))
        }
        1 => {
            let q: String = city.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
            let b = bytes("news.google.com", &format!("/rss/search?q=%22{q}%22%20when%3A7d&{REGION}"))?;
            let s = String::from_utf8_lossy(&b);
            // a previsão do tempo repetida só ocupa lugar: já existe o widget de clima
            s.contains("<rss").then(|| { let mut v = parse(&s, ""); v.retain(|n| !n.title.to_lowercase().starts_with("previsão do tempo")); v.truncate(15); v })
        }
        _ => {
            let i = (topic - 2).min(4);
            let r = if i == 1 { get("ge.globo.com", "/rss/ge/", "ge") } else { get("g1.globo.com", &format!("/rss/g1/{}/", ["tecnologia", "", "economia", "pop-arte", "saude"][i]), "g1") };
            r.or_else(|| get("news.google.com", &format!("/rss/headlines/section/topic/{}?{REGION}", ["TECHNOLOGY", "SPORTS", "BUSINESS", "ENTERTAINMENT", "HEALTH"][i]), ""))
        }
    }
}

fn parse(s: &str, name: &str) -> Vec<News> {
    let mut v: Vec<News> = vec![];
    for it in s.split("<item>").skip(1) {
        let tag = |t: &str| -> Option<String> {
            let a = it.find(&format!("<{t}"))?;
            let a = a + it[a..].find('>')? + 1;
            let b = a + it[a..].find(&format!("</{t}>"))?;
            Some(plain(&it[a..b]))
        };
        let (Some(title), Some(link)) = (tag("title"), tag("link")) else { continue };
        if !link.starts_with("https://") { continue }
        let source = tag("source").unwrap_or_else(|| name.into());
        let image = ["<media:thumbnail", "<media:content"].iter().find_map(|t| {
            let a = &it[it.find(t)?..];
            let a = &a[..a.find('>')?];
            let a = &a[a.find("url=\"")? + 5..];
            Some(plain(&a[..a.find('"')?]))
        }).filter(|u| u.starts_with("https://")).unwrap_or_default();
        // o título vem com " - Fonte" no fim
        let title = title.strip_suffix(&format!(" - {source}")).unwrap_or(&title).to_string();
        v.push(News { title, source, link, image, at: tag("pubDate").and_then(|d| date(&d)).unwrap_or(0) });
        if v.len() == 40 { break }
    }
    v
}

fn plain(s: &str) -> String {
    let s = s.trim().trim_start_matches("<![CDATA[").trim_end_matches("]]>");
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&apos;", "'").replace("&nbsp;", " ").replace("&amp;", "&")
}

/// "Sat, 26 Dec 2026 22:47:11 GMT" em segundos desde 1970.
fn date(s: &str) -> Option<u64> {
    let p: Vec<&str> = s.split_whitespace().collect();
    let d: i64 = p.get(1)?.parse().ok()?;
    let m = 1 + ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| m == p.get(2).unwrap_or(&""))? as i64;
    let y: i64 = p.get(3)?.parse().ok()?;
    let t: Vec<i64> = p.get(4)?.split(':').filter_map(|x| x.parse().ok()).collect();
    if t.len() != 3 { return None }
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let days = y2 * 365 + y2.div_euclid(4) - y2.div_euclid(100) + y2.div_euclid(400) + (m2 * 153 + 2) / 5 + d - 1 - 719468;
    u64::try_from(days * 86400 + t[0] * 3600 + t[1] * 60 + t[2]).ok()
}

pub fn ago(at: u64, now: u64) -> String {
    let m = now.saturating_sub(at) / 60;
    if at == 0 { String::new() } else if m < 1 { "agora".into() } else if m < 60 { format!("há {m} min") } else if m < 1440 { format!("há {} h", m / 60) } else { format!("há {} d", m / 1440) }
}

pub fn rates() -> Option<Vec<Option<Rate>>> {
    let list: Vec<String> = COINS.iter().map(|c| format!("{}-BRL", c.0)).collect();
    let v: serde_json::Value = serde_json::from_slice(&bytes("economia.awesomeapi.com.br", &format!("/json/last/{}", list.join(",")))?).ok()?;
    let r: Vec<Option<Rate>> = COINS.iter().map(|c| {
        let q = &v[format!("{}BRL", c.0)];
        let f = |k: &str| q[k].as_str().and_then(|s| s.parse::<f64>().ok()).filter(|x| x.is_finite());
        Some(Rate { value: f("bid")?, change: f("pctChange").unwrap_or(0.0) })
    }).collect();
    r.iter().any(|x| x.is_some()).then_some(r)
}

/// Número no formato brasileiro.
pub fn reais(v: f64) -> String {
    let dec = if v >= 1000.0 { 0 } else if v >= 0.1 { 2 } else { 4 };
    let s = format!("{v:.dec$}");
    let (i, f) = s.split_once('.').unwrap_or((&s, ""));
    let mut o = String::new();
    for (n, c) in i.chars().enumerate() { if n > 0 && (i.len() - n) % 3 == 0 { o.push('.') } o.push(c) }
    if f.is_empty() { o } else { format!("{o},{f}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn datas() { assert_eq!(date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0)); assert_eq!(date("Sat, 26 Dec 2026 22:47:11 GMT"), Some(1798325231)); }
    #[test]
    fn numeros() { assert_eq!(reais(5.6487), "5,65"); assert_eq!(reais(280750.0), "280.750"); assert_eq!(reais(0.0039), "0,0039"); }
    #[test]
    fn rss() {
        let v = parse("<rss><item><title>A &amp;amp; B - Fonte</title><link>https://x/1</link><pubDate>Sat, 26 Dec 2026 22:47:11 GMT</pubDate><source url=\"https://x\">Fonte</source><media:content url=\"https://x/f.jpg?a=1&amp;amp;b=2\" medium=\"image\"/></item><item><title>ruim</title><link>file://c</link></item></rss>", "");
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].title.as_str(), v[0].source.as_str()), ("A &amp; B", "Fonte"));
        assert!(v[0].image.starts_with("https://x/f.jpg"));
    }
}
