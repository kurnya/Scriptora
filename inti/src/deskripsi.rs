//! Deskripsi video: ringkasan dari model teks Gemini, disusun dengan teks tetap milik proyek.
use crate::gemini::{self, Gagal, Sesi};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Setelan {
    pub desk_intro: String,
    pub desk_catatan: String,
    pub desk_tagar: String,
    /// Kosong = lima tagar pertama dari `desk_tagar`.
    pub desk_tagar_tiktok: String,
    /// Kosong = tagar video panjang. `#fyp` dan `#animasi` selalu ditambahkan.
    pub desk_tagar_short: String,
    pub desk_link: String,
    pub desk_sertakan_link: bool,
    /// Kosong = Flash terbaru.
    pub desk_model: String,
    /// Model teks berurutan menurut prioritas; kosong = `desk_model` lama, lalu otomatis.
    pub desk_urutan: Vec<String>,
    // templat; kosong = bawaan
    pub desk_judul: String,
    pub desk_label_isi: String,
    pub desk_label_novel: String,
    pub desk_ajakan: String,
    /// Singkatan judul novel untuk nama playlist YouTube, mis. LOTM. Kosong = playlist tidak dipilihkan.
    pub desk_singkatan: String,
}

const TAGAR_LAMA: &str = "#lordofthemysteries #lotm #novel #audiobook #donghua #anime #fyp #fantasy #horror #mystery #manhua";

pub fn bawaan(nama: &str, penulis: &str) -> Setelan {
    let tagar: String = nama.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    let penulis = if penulis.is_empty() { "author aslinya".into() } else { format!("author aslinya, {penulis},") };
    Setelan {
        desk_intro: format!("Versi audio bahasa Indonesia dari {nama}, lengkap dengan teksnya."),
        desk_catatan: format!("Ini hanya fan translation tidak resmi yang dikerjakan secara mandiri, jadi mungkin \
                               terjemahannya tidak sempurna.\n\nYuk dukung {penulis} dengan membeli novel aslinya."),
        desk_tagar: format!("#{tagar} #novelterjemahan #audiobookindonesia #novelaudio #webnovel #fantranslation"),
        ..Default::default()
    }
}

/// Isian dari pengaturan aplikasi lama menimpa bawaan.
pub fn dari_lama(mut s: Setelan, lama: &serde_json::Value) -> Setelan {
    let ambil = |k: &str| lama[k].as_str().filter(|v| !v.is_empty()).map(String::from);
    for (k, v) in [("desk_intro", &mut s.desk_intro), ("desk_catatan", &mut s.desk_catatan), ("desk_tagar", &mut s.desk_tagar),
                   ("desk_link", &mut s.desk_link), ("desk_model", &mut s.desk_model)] {
        if let Some(x) = ambil(k).filter(|x| x != TAGAR_LAMA) {
            *v = x;
        }
    }
    s.desk_sertakan_link = lama["desk_sertakan_link"].as_bool().unwrap_or(false);
    s
}

/// bab: (judul, teks).
pub fn susun_prompt(bab: &[(String, String)]) -> String {
    let poin = if bab.len() == 1 { "3 sampai 4 poin" } else { "1 sampai 2 poin untuk tiap bab, diawali baris judul babnya" };
    let isi = bab.iter().map(|(j, t)| format!("### {j}\n{t}")).collect::<Vec<_>>().join("\n\n");
    format!("Ringkas isi novel berikut dalam bahasa Indonesia untuk deskripsi video: {poin}. \
             Tiap poin satu atau dua kalimat, diawali tanda \u{2022}. Pertahankan nama tokoh dan istilah seperti di teks, \
             jangan menambah hal yang tidak ada, tanpa pembuka, penutup, atau format markdown.\n\n{isi}")
}

pub fn susun(ringkasan: &str, s: &Setelan) -> String {
    let atau = |isi: &str, bawaan: &'static str| if isi.trim().is_empty() { bawaan.to_string() } else { isi.trim().to_string() };
    let label_isi = atau(&s.desk_label_isi, "Isi Bab:");
    let label_novel = atau(&s.desk_label_novel, "Novel Audio,");
    let ajakan = atau(&s.desk_ajakan, "Dukung saya di sini:");
    let mut bagian = vec![label_isi.as_str(), ringkasan.trim(), label_novel.as_str(), s.desk_intro.trim(), s.desk_catatan.trim()];
    if s.desk_sertakan_link && !s.desk_link.trim().is_empty() {
        bagian.extend([ajakan.as_str(), s.desk_link.trim()]);
    }
    bagian.push(s.desk_tagar.trim());
    bagian.retain(|b| !b.is_empty());
    bagian.join("\n\n")
}

const TAGAR_JUDUL: &str = "#animation #youtubeshort #short";

/// Baris pertama = judul YouTube: dipangkas di batas kata supaya bersama tagarnya muat 100 karakter.
fn judul_bertagar(teks: &str) -> String {
    let (judul, sisa) = teks.split_once('\n').map_or((teks, ""), |(j, s)| (j, s));
    let maks = 100 - TAGAR_JUDUL.len() - 1;
    let mut pendek = String::new();
    for kata in judul.split_whitespace() {
        if pendek.chars().count() + kata.chars().count() + usize::from(!pendek.is_empty()) > maks {
            break;
        }
        if !pendek.is_empty() {
            pendek.push(' ');
        }
        pendek.push_str(kata);
    }
    let pendek = pendek.trim_end_matches([' ', '|', '-', ':', ',']);
    format!("{pendek} {TAGAR_JUDUL}\n{sisa}")
}

/// YouTube: tagar hanya di judul, deskripsinya cerita saja. TikTok: tagar di akhir, maksimal 5.
pub fn tambah_tagar(caption: &mut serde_json::Value, s: &Setelan) {
    const WAJIB: [&str; 2] = ["#fyp", "#animasi"];
    let youtube = judul_bertagar(caption["youtube"].as_str().unwrap_or_default()).trim_end().to_string();
    caption["youtube"] = youtube.into();

    let sumber = [&s.desk_tagar_short, &s.desk_tagar_tiktok, &s.desk_tagar].into_iter().find(|t| !t.trim().is_empty());
    let mut tagar: Vec<&str> = sumber.map_or("", |t| t.as_str())
        .split_whitespace()
        .filter(|t| t.starts_with('#') && !WAJIB.into_iter().chain(["#shorts"]).any(|w| t.eq_ignore_ascii_case(w)))
        .take(5 - WAJIB.len())
        .collect();
    tagar.extend(WAJIB);
    let tiktok = format!("{}\n\n{}", caption["tiktok"].as_str().unwrap_or_default(), tagar.join(" "));
    caption["tiktok"] = tiktok.into();
}

/// Model teks yang punya kuota gratis, untuk dipilih sendiri.
pub fn semua_model_teks(kunci: &str) -> Result<Vec<String>, String> {
    let data = gemini::panggil(kunci, "/models?pageSize=1000", None).map_err(|e| format!("Gagal mengambil daftar model: {e:?}"))?;
    Ok(saring_teks(&data))
}

fn saring_teks(data: &serde_json::Value) -> Vec<String> {
    const BUKAN_TEKS: [&str; 9] = ["tts", "image", "live", "audio", "embedding", "transcribe", "translate", "robotics", "computer-use"];
    let mut hasil: Vec<String> = data["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["supportedGenerationMethods"].as_array().map_or(true, |a| a.iter().any(|x| x == "generateContent")))
        .filter_map(|m| m["name"].as_str()?.strip_prefix("models/"))
        .filter(|n| n.starts_with("gemini-") && !BUKAN_TEKS.iter().any(|b| n.contains(b)))
        // Google tidak memberi tahu mana yang gratis. Daftar ini mengikuti halaman harga (Des 2026):
        // semua Flash, ditambah dua nama sandi. Model berbayar baru otomatis tersembunyi.
        .filter(|n| n.contains("flash") || ["gemini-helium", "gemini-4-hydrogen"].contains(n))
        .map(String::from)
        .collect();
    hasil.sort_by(|a, b| b.cmp(a));
    hasil
}

/// Model teks Flash yang tersedia bagi key ini, terbaru dulu (yang biasa sebelum lite).
pub fn model_teks(kunci: &str) -> Result<Vec<String>, String> {
    let data = gemini::panggil(kunci, "/models?pageSize=1000", None).map_err(|e| format!("Gagal mengambil daftar model: {e:?}"))?;
    let re = regex::Regex::new(r"^models/(gemini-([\d.]+)-flash(-lite)?)$").unwrap();
    let mut cocok: Vec<(bool, f64, String)> = data["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["supportedGenerationMethods"].as_array().map_or(true, |a| a.iter().any(|x| x == "generateContent")))
        .filter_map(|m| {
            let c = re.captures(m["name"].as_str()?)?;
            Some((c.get(3).is_none(), c[2].parse().ok()?, c[1].to_string()))
        })
        .collect();
    cocok.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    Ok(cocok.into_iter().map(|c| c.2).collect())
}

/// Urutan model pilihan pengguna; kosong berarti otomatis.
pub fn urutan_teks(s: &Setelan) -> Vec<String> {
    if s.desk_urutan.is_empty() && !s.desk_model.is_empty() {
        return vec![s.desk_model.clone()];
    }
    s.desk_urutan.clone()
}

/// Key bergantian; batas harian dicatat seperti pada suara.
pub fn ringkas(sesi: &mut Sesi, prompt: &str) -> Result<String, String> {
    if sesi.kunci.is_empty() {
        return Err("API key Gemini belum diisi (tab Suara).".into());
    }
    let badan = serde_json::json!({"contents": [{"parts": [{"text": prompt}]}]});
    let mut dipakai = String::new();
    let hasil = sesi.bergantian(&mut |kunci, model| {
        let data = gemini::panggil(kunci, &format!("/models/{model}:generateContent"), Some(&badan))?;
        let teks: String = data["candidates"][0]["content"]["parts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["thought"] != true)
            .filter_map(|p| p["text"].as_str())
            .collect();
        if teks.trim().is_empty() {
            return Err(Gagal::Model(format!("{model} tidak mengirim teks.")));
        }
        dipakai = model.to_string();
        Ok(teks.trim().as_bytes().to_vec())
    })?;
    (sesi.log)(format!("Teks dibuat dengan {dipakai}."));
    String::from_utf8(hasil).map_err(|e| e.to_string())
}

#[cfg(test)]
mod uji {
    #[test]
    fn judul_youtube_muat_100() {
        let hasil = super::judul_bertagar(&format!("{} | ujung\nisi", "kata ".repeat(30)));
        let (judul, sisa) = hasil.split_once('\n').unwrap();
        assert!(judul.chars().count() <= 100 && judul.ends_with("kata #animation #youtubeshort #short"), "{judul}");
        assert_eq!(sisa, "isi");
    }

    #[test]
    fn tagar_short() {
        let mut s = super::Setelan { desk_tagar: "#a #b #c #d #FYP".into(), ..Default::default() };
        let buat = |s: &super::Setelan| {
            let mut c = serde_json::json!({"youtube": "Y\n\ncerita", "tiktok": "T"});
            super::tambah_tagar(&mut c, s);
            c
        };
        assert_eq!(buat(&s)["youtube"], "Y #animation #youtubeshort #short\n\ncerita");
        assert_eq!(buat(&s)["tiktok"], "T\n\n#a #b #c #fyp #animasi");
        s.desk_tagar_tiktok = "#t".into();
        assert_eq!(buat(&s)["tiktok"], "T\n\n#t #fyp #animasi");
        s.desk_tagar_short = "#x".into();
        assert_eq!(buat(&s)["tiktok"], "T\n\n#x #fyp #animasi");
    }

    use super::*;

    #[test]
    fn daftar_model_teks_gratis() {
        let m = |n: &str| serde_json::json!({ "name": format!("models/{n}"), "supportedGenerationMethods": ["generateContent"] });
        let data = serde_json::json!({ "models": [m("gemini-3.5-flash-lite"), m("gemini-4-hydrogen"), m("gemini-3.8-flash-tts"), m("gemma-4-31b-it"), m("gemini-3.8-flash"), m("gemini-helium"), m("gemini-4-neon"), m("gemini-3.1-pro-preview")] });
        assert_eq!(saring_teks(&data), ["gemini-helium", "gemini-4-hydrogen", "gemini-3.8-flash", "gemini-3.5-flash-lite"]);
    }

    #[test]
    fn urutan_model_teks() {
        let mut s = Setelan { desk_model: "lama".into(), ..Default::default() };
        assert_eq!(urutan_teks(&s), ["lama"]);
        s.desk_urutan = vec!["b".into(), "a".into()];
        assert_eq!(urutan_teks(&s), ["b", "a"]);
        assert!(urutan_teks(&Setelan::default()).is_empty());
    }

    #[test]
    fn susunan_dan_setelan_lama() {
        let mut s = bawaan("Lord of the Mysteries", "");
        s = dari_lama(s, &serde_json::json!({"desk_intro": "intro saya", "desk_tagar": TAGAR_LAMA}));
        assert_eq!(s.desk_intro, "intro saya");
        assert!(s.desk_tagar.starts_with("#lordofthemysteries #novelterjemahan"), "tagar lama diabaikan");
        let d = susun("• satu", &s);
        assert!(d.starts_with("Isi Bab:\n\n• satu\n\nNovel Audio,") && !d.contains("support"));
        s.desk_label_isi = "Ringkasan:".into();
        assert!(susun("• satu", &s).starts_with("Ringkasan:\n\n• satu\n\nNovel Audio,"));
    }
}
