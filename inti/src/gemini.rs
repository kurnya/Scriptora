//! Suara Gemini: banyak key, prioritas model, batas harian diingat antar proses.
use crate::suara::{tunggu, DIBATALKAN};
use base64::Engine;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const URL: &str = "https://generativelanguage.googleapis.com/v1beta";
pub const MODEL: [&str; 4] =
    ["gemini-3.8-flash-tts", "gemini-3.8-flash-lite-tts", "gemini-3.1-flash-tts-preview", "gemini-2.5-flash-preview-tts"];
const PAS_KARAKTER: usize = 7800; // potongan yang sudah sepanjang ini tidak ditambah paragraf lagi
const MAKS_KARAKTER: usize = 8000; // paragraf yang melewati PAS masih ikut selama tidak melewati ini
const JEDA_429: f64 = 65.0;

#[derive(Debug, Clone)]
pub enum Gagal {
    Kuota(String),
    Kunci(String),
    Model(String),
    /// Teksnya sendiri ditolak filter konten Google: key atau model lain tidak dicoba.
    Isi(String),
    /// Server sibuk atau jaringan putus: model lain masih layak dicoba.
    Sibuk(String),
    Batal,
}

pub fn urutan_model(simpanan: &[String]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for m in simpanan.iter().filter_map(|s| MODEL.iter().find(|m| **m == s)).chain(MODEL.iter()) {
        if !out.contains(m) {
            out.push(m);
        }
    }
    out
}

pub fn sidik_kunci(kunci: &str) -> String {
    Sha256::digest(kunci.as_bytes()).iter().take(6).map(|b| format!("{b:02x}")).collect()
}

pub fn kini() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

/// {"sidik|model": waktu pulih}; bentuk berkasnya sama dengan aplikasi lama.
pub fn baca_kuota(p: &Path) -> HashMap<String, f64> {
    let isi: serde_json::Value = fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    isi["data"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v["sampai"].as_f64()?))).collect()
}

fn catat_kuota(p: &Path, kunci: &str, sampai: f64) {
    let mut data = baca_kuota(p);
    data.insert(kunci.to_string(), sampai);
    let data: serde_json::Map<_, _> = data.into_iter().map(|(k, v)| (k, serde_json::json!({ "sampai": v }))).collect();
    let tmp = p.with_extension("json.tmp");
    // catatan saja; suara tetap dibuat bila gagal ditulis
    if fs::write(&tmp, serde_json::json!({ "data": data }).to_string()).is_ok() {
        let _ = fs::rename(&tmp, p);
    }
}

/// Kuota harian direset tengah malam waktu Pasifik.
fn detik_ke_reset() -> f64 {
    let kini = chrono::Utc::now().with_timezone(&chrono_tz::America::Los_Angeles);
    let besok = (kini.date_naive() + chrono::Days::new(1)).and_hms_opt(0, 0, 0).unwrap();
    besok.and_local_timezone(chrono_tz::America::Los_Angeles).earliest().map_or(86400.0, |b| (b - kini).num_seconds() as f64)
}

/// Detik tunggu bila 429 ini batas harian; None bila hanya batas sesaat.
pub fn limit_harian(pesan: &str) -> Option<f64> {
    let kecil = pesan.to_lowercase();
    let mut tunggu = 0.0;
    if let Some(i) = kecil.find("retry in ") {
        let re = regex::Regex::new(r"^(?:(\d+)h)?(?:(\d+)m)?(?:([\d.]+)s)?").unwrap();
        if let Some(c) = re.captures(&kecil[i + 9..]) {
            let n = |i| c.get(i).and_then(|m| m.as_str().parse::<f64>().ok()).unwrap_or(0.0);
            tunggu = n(1) * 3600.0 + n(2) * 60.0 + n(3);
        }
    }
    if tunggu > 600.0 {
        Some(tunggu)
    } else if kecil.contains("per day") {
        Some(detik_ke_reset())
    } else {
        None
    }
}

/// Memotong di batas paragraf; hanya paragraf yang sendirian melebihi `maks` yang dipotong di spasi.
pub fn potong_teks(teks: &str, pas: usize, maks: usize) -> Vec<String> {
    let (mut out, mut kini) = (Vec::new(), String::new());
    let panjang = |s: &str| s.chars().count();
    for p in teks.split("\n\n") {
        let mut p = p.to_string();
        while panjang(&p) > maks {
            let batas = p.char_indices().nth(maks).map_or(p.len(), |x| x.0);
            let i = p[..batas].rfind(' ').filter(|i| *i > 0).unwrap_or(batas);
            if !kini.is_empty() {
                out.push(std::mem::take(&mut kini));
            }
            out.push(p[..i].to_string());
            p = p[i..].trim().to_string();
        }
        if !kini.is_empty() && (panjang(&kini) >= pas || panjang(&kini) + panjang(&p) + 2 > maks) {
            out.push(std::mem::replace(&mut kini, p));
        } else if kini.is_empty() {
            kini = p;
        } else {
            kini.push_str("\n\n");
            kini.push_str(&p);
        }
    }
    if !kini.is_empty() {
        out.push(kini);
    }
    out
}

fn pesan_http(status: u16, isi: &serde_json::Value) -> String {
    let e = if isi.is_array() { &isi[0] } else { isi };
    // batas harian sering hanya disebut di rincian (quotaId "...PerDay..."), bukan di pesannya
    let harian = if status == 429 && e["error"]["details"].to_string().contains("PerDay") { " (per day)" } else { "" };
    format!("HTTP {status}: {}{harian}", e["error"]["message"].as_str().unwrap_or("tanpa keterangan"))
}

pub fn golongkan(status: u16, pesan: String) -> Gagal {
    match status {
        429 => Gagal::Kuota(pesan),
        401 | 403 => Gagal::Kunci(pesan),
        400 if pesan.to_lowercase().contains("api key") => Gagal::Kunci(pesan),
        400 if ["input blocked", "prohibited use", "sensitive words"].iter().any(|x| pesan.to_lowercase().contains(x)) => Gagal::Isi(pesan),
        400 | 404 => Gagal::Model(pesan),
        _ => Gagal::Sibuk(pesan),
    }
}

// Dikirim sama persis di setiap permintaan supaya tempo antar bagian dan antar bab tidak berubah-ubah.
const GAYA: &str = "Bacakan dalam Bahasa Indonesia dengan pelafalan jelas, hangat seperti bercerita kepada teman, tempo sedang dan stabil, tidak seperti iklan.";

fn badan_suara(model: &str, suara: &str, teks: &str) -> serde_json::Value {
    let mut isi = serde_json::json!({"type": "text", "text": teks});
    // Hanya 3.8 yang punya kolom gaya; model lama bisa membacakan arahan yang ditaruh di teks.
    if model.starts_with("gemini-3.8-") {
        isi["annotations"] = serde_json::json!([{"type": "speech_metadata", "style": GAYA}]);
    }
    serde_json::json!({
        "model": model,
        "input": [{"type": "user_input", "content": [isi]}],
        "response_format": {"type": "audio"},
        "generation_config": {"speech_config": [{"voice": suara}]},
    })
}

/// Satu permintaan suara -> PCM 16-bit mono 24 kHz. Berjalan di utas lain supaya Batal tidak menunggu jawaban.
pub fn minta_suara(kunci: &str, model: &str, suara: &str, teks: &str, batal: &AtomicBool) -> Result<Vec<u8>, Gagal> {
    let badan = badan_suara(model, suara, teks);
    let kunci = kunci.to_string();
    let (kirim, terima) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = kirim.send(panggil(&kunci, "/interactions", Some(&badan)));
    });
    let data = loop {
        if batal.load(Ordering::SeqCst) {
            return Err(Gagal::Batal);
        }
        match terima.recv_timeout(Duration::from_millis(100)) {
            Ok(x) => break x?,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => return Err(Gagal::Sibuk("Permintaan terputus.".into())),
        }
    };
    let audio = data["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["type"] == "model_output")
        .flat_map(|s| s["content"].as_array().into_iter().flatten())
        .filter(|c| c["type"] == "audio")
        .last()
        .and_then(|c| c["data"].as_str())
        .ok_or_else(|| Gagal::Sibuk("Gemini tidak mengirim audio.".into()))?;
    let isi = base64::engine::general_purpose::STANDARD.decode(audio).map_err(|e| Gagal::Sibuk(e.to_string()))?;
    Ok(pcm_saja(isi))
}

/// Buang pembungkus WAV bila ada.
fn pcm_saja(isi: Vec<u8>) -> Vec<u8> {
    if !isi.starts_with(b"RIFF") {
        return isi;
    }
    let mut i = 12;
    while i + 8 <= isi.len() {
        let n = u32::from_le_bytes(isi[i + 4..i + 8].try_into().unwrap()) as usize;
        if &isi[i..i + 4] == b"data" {
            return isi[i + 8..(i + 8).saturating_add(n).min(isi.len())].to_vec();
        }
        i += 8 + n + (n & 1);
    }
    Vec::new()
}

/// GET (badan None) atau POST ke API Gemini. Key hanya dikirim lewat header.
pub fn panggil(kunci: &str, jalur: &str, badan: Option<&serde_json::Value>) -> Result<serde_json::Value, Gagal> {
    di_utas_sendiri(|| kirim(kunci, jalur, badan))
}

/// Klien reqwest blocking panik bila dibuang di utas async (perintah Tauri), jadi dijalankan di utas biasa.
fn di_utas_sendiri<T: Send>(kerja: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| s.spawn(kerja).join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
}

fn kirim(kunci: &str, jalur: &str, badan: Option<&serde_json::Value>) -> Result<serde_json::Value, Gagal> {
    let jaringan = |e: reqwest::Error| Gagal::Sibuk(format!("Jaringan: {e}"));
    let c = reqwest::blocking::Client::builder().timeout(Duration::from_secs(600)).build().map_err(jaringan)?;
    let r = match badan {
        Some(b) => c.post(format!("{URL}{jalur}")).json(b),
        None => c.get(format!("{URL}{jalur}")),
    };
    let j = r.header("x-goog-api-key", kunci).send().map_err(jaringan)?;
    let status = j.status().as_u16();
    let isi: serde_json::Value = j.json().unwrap_or_default();
    if status >= 300 {
        return Err(golongkan(status, pesan_http(status, &isi)));
    }
    Ok(isi)
}

#[derive(Serialize)]
pub struct StatusModel {
    pub nama: &'static str,
    pub sampai: f64,
}

/// Keadaan satu proses pembuatan suara.
pub struct Sesi<'a> {
    pub kunci: Vec<String>,
    pub model: Vec<String>,
    pub nama: HashMap<String, String>,
    pub berkas_kuota: PathBuf,
    pub batal: &'a AtomicBool,
    pub log: &'a dyn Fn(String),
    batas: HashMap<(usize, String), (u32, Instant)>,
    lewati: HashMap<(usize, String), String>,
    rusak: HashSet<usize>,
    jeda_dasar: f64,
}

impl<'a> Sesi<'a> {
    pub fn baru(kunci: Vec<String>, model: Vec<String>, nama: HashMap<String, String>, berkas_kuota: PathBuf,
                batal: &'a AtomicBool, log: &'a dyn Fn(String)) -> Self {
        Self { kunci, model, nama, berkas_kuota, batal, log,
               batas: HashMap::new(), lewati: HashMap::new(), rusak: HashSet::new(), jeda_dasar: 1.0 }
    }

    fn sebut(&self, i: usize) -> String {
        let k = &self.kunci[i];
        let akhir = &k[k.len().saturating_sub(4)..];
        match self.nama.get(&sidik_kunci(k)) {
            Some(n) => format!("Key {n} ••••{akhir}"),
            None => format!("Key ••••{akhir}"),
        }
    }

    /// Model prioritas 1 dicoba dengan tiap key, lalu model berikutnya. Err = semua jalan sudah habis.
    pub fn bergantian(&mut self, minta: &mut dyn FnMut(&str, &str) -> Result<Vec<u8>, Gagal>) -> Result<Vec<u8>, String> {
        if self.model.is_empty() {
            return Err("Semua model Gemini dikecualikan. Aktifkan minimal satu di tab Suara.".into());
        }
        loop {
            let catatan = baca_kuota(&self.berkas_kuota);
            let mut calon = Vec::new();
            let mut pulih: Vec<f64> = Vec::new();
            for m in &self.model {
                for i in 0..self.kunci.len() {
                    if self.rusak.contains(&i) {
                        continue;
                    }
                    let sampai = catatan.get(&format!("{}|{m}", sidik_kunci(&self.kunci[i]))).copied().unwrap_or(0.0);
                    if sampai > kini() {
                        pulih.push(sampai);
                    } else if !self.lewati.contains_key(&(i, m.clone())) && self.batas.get(&(i, m.clone())).map_or(0, |b| b.0) < 2 {
                        calon.push((i, m.clone()));
                    }
                }
            }
            if calon.is_empty() {
                return Err(self.sebab_habis(&pulih));
            }
            let siap = calon.iter().find(|c| self.batas.get(c).map_or(true, |b| b.1 <= Instant::now()));
            let Some((i, m)) = siap.cloned() else {
                let paling_cepat = calon.iter().filter_map(|c| self.batas.get(c)).map(|b| b.1).min().unwrap();
                let jeda = paling_cepat.saturating_duration_since(Instant::now()).as_secs_f64();
                (self.log)(format!("Semua key kena batas, menunggu {jeda:.0} detik lalu mencoba lagi."));
                tunggu(jeda, self.batal)?;
                continue;
            };
            let nama = self.sebut(i);
            let mut hasil = Err(Gagal::Batal);
            for coba in 1..=3 {
                hasil = minta(&self.kunci[i], &m);
                match &hasil {
                    Err(Gagal::Sibuk(p)) if coba < 3 => {
                        (self.log)(format!("{nama}, {m}: {p} — menunggu {} detik lalu mencoba lagi.", 2 * coba));
                        tunggu(2.0 * coba as f64 * self.jeda_dasar, self.batal)?;
                    }
                    _ => break,
                }
            }
            let pesan = match hasil {
                Ok(pcm) => {
                    self.batas.remove(&(i, m.clone()));
                    return Ok(pcm);
                }
                Err(Gagal::Batal) => return Err(DIBATALKAN.into()),
                // jangan dicatat di `lewati`: bab berikutnya tetap memakai model ini
                Err(Gagal::Isi(p)) => return Err(format!("Teks ditolak filter konten Google. Untuk bab ini pakai suara Edge, atau ubah kalimatnya. ({p})")),
                Err(Gagal::Kuota(p)) => match limit_harian(&p) {
                    Some(d) => {
                        catat_kuota(&self.berkas_kuota, &format!("{}|{m}", sidik_kunci(&self.kunci[i])), kini() + d);
                        format!("{nama}, {m} kena batas harian, dilewati sampai pulih.")
                    }
                    None => {
                        let b = self.batas.entry((i, m.clone())).or_insert((0, Instant::now()));
                        *b = (b.0 + 1, Instant::now() + Duration::from_secs_f64(JEDA_429 * self.jeda_dasar));
                        format!("{nama}, {m} kena batas: {p}")
                    }
                },
                Err(Gagal::Model(p)) | Err(Gagal::Sibuk(p)) => {
                    let pesan = format!("{nama}, {m} dilewati: {p}");
                    self.lewati.insert((i, m.clone()), p);
                    pesan
                }
                Err(Gagal::Kunci(p)) => {
                    self.rusak.insert(i);
                    format!("{nama} ditolak: {p}")
                }
            };
            (self.log)(pesan);
        }
    }

    fn sebab_habis(&self, pulih: &[f64]) -> String {
        if self.rusak.len() == self.kunci.len() {
            return "Semua API key Gemini ditolak. Periksa di tab Suara.".into();
        }
        if let Some(t) = pulih.iter().copied().reduce(f64::min) {
            let jam = chrono::DateTime::from_timestamp(t as i64, 0)
                .map(|d| d.with_timezone(&chrono::Local).format("%d/%m %H:%M").to_string())
                .unwrap_or_default();
            return format!("Kuota semua key dan model Gemini yang aktif habis. Paling cepat pulih {jam}.");
        }
        if !self.batas.is_empty() {
            return "Kuota gratis semua key Gemini habis, coba lagi nanti.".into();
        }
        self.lewati.values().next().cloned().unwrap_or_else(|| "Tidak ada key atau model yang bisa dipakai.".into())
    }

    /// Teks panjang dibagi beberapa permintaan, lalu jadi satu MP3 64 kbps.
    pub fn mp3(&mut self, teks: &str, suara: &str) -> Result<Vec<u8>, String> {
        if self.kunci.is_empty() {
            return Err("API key Gemini belum diisi (tab Suara).".into());
        }
        // Server sibuk itu sementara: bab berikutnya boleh mencobanya lagi. Model yang ditolak tetap dilewati.
        self.lewati.retain(|_, p| !p.starts_with("HTTP 5") && !p.starts_with("Jaringan"));
        let bagian = potong_teks(teks, PAS_KARAKTER, MAKS_KARAKTER);
        let mut pcm = Vec::new();
        for (i, t) in bagian.iter().enumerate() {
            if bagian.len() > 1 {
                (self.log)(format!("Gemini: bagian {}/{}...", i + 1, bagian.len()));
            }
            let batal = self.batal;
            pcm.extend(self.bergantian(&mut |k, m| minta_suara(k, m, suara, t, batal))?);
        }
        jadi_mp3(&pcm)
    }
}

pub fn jadi_mp3(pcm: &[u8]) -> Result<Vec<u8>, String> {
    use mp3lame_encoder::{Bitrate, Builder, FlushNoGap, MonoPcm, Quality};
    let g = |e: &dyn std::fmt::Debug| format!("Gagal membuat MP3: {e:?}");
    let mut b = Builder::new().ok_or("Encoder MP3 tidak tersedia.")?;
    b.set_num_channels(1).map_err(|e| g(&e))?;
    b.set_sample_rate(24000).map_err(|e| g(&e))?;
    b.set_brate(Bitrate::Kbps64).map_err(|e| g(&e))?;
    b.set_quality(Quality::NearBest).map_err(|e| g(&e))?;
    let mut enc = b.build().map_err(|e| g(&e))?;
    let sampel: Vec<i16> = pcm.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
    let mut out = Vec::with_capacity(mp3lame_encoder::max_required_buffer_size(sampel.len()) + 7200);
    enc.encode_to_vec(MonoPcm(&sampel), &mut out).map_err(|e| g(&e))?;
    out.reserve(7200);
    enc.flush_to_vec::<FlushNoGap>(&mut out).map_err(|e| g(&e))?;
    Ok(out)
}

#[cfg(test)]
mod uji {
    #[test]
    fn klien_blocking_aman_di_konteks_async() {
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        rt.block_on(async { super::di_utas_sendiri(|| drop(reqwest::blocking::Client::new())) });
    }

    use super::*;

    #[test]
    fn potong_dan_batas_harian() {
        assert_eq!(potong_teks("aaaa\n\nbbbb\n\ncccc", 10, 10), ["aaaa\n\nbbbb", "cccc"]);
        // lewat target: paragraf berikutnya pindah; belum sampai target: ikut selama muat sampai maks
        assert_eq!(potong_teks("aaaaaaaa\n\nbb", 8, 20), ["aaaaaaaa", "bb"]);
        assert_eq!(potong_teks("aaaaaa\n\nbbbb\n\ncc", 8, 12), ["aaaaaa\n\nbbbb", "cc"]);
        assert_eq!(potong_teks("aaaaaa\n\nbbbbbbb", 8, 12), ["aaaaaa", "bbbbbbb"]);
        assert_eq!(potong_teks("satu dua tiga", 6, 6), ["satu", "dua", "tiga"]);
        assert_eq!(limit_harian("retry in 2h3m4s"), Some(7384.0));
        assert_eq!(limit_harian("Please retry in 30s."), None);
        assert!(limit_harian("limit per day reached").is_some());
        assert_eq!(sidik_kunci("abc"), "ba7816bf8f01");
    }

    #[test]
    fn berganti_key_dan_model() {
        let d = tempfile::tempdir().unwrap();
        let batal = AtomicBool::new(false);
        let diam = |_: String| {};
        let mut s = Sesi::baru(vec!["key-satu".into(), "key-dua".into()], vec![MODEL[0].into(), MODEL[1].into()], HashMap::new(),
                               d.path().join("kuota.json"), &batal, &diam);
        s.jeda_dasar = 0.0;
        let mut urutan = Vec::new();
        let hasil = s.bergantian(&mut |k, m| {
            urutan.push((k.to_string(), m.to_string()));
            match (k, m) {
                ("key-satu", x) if x == MODEL[0] => Err(Gagal::Kuota("per day".into())),
                (_, x) if x == MODEL[0] => Err(Gagal::Sibuk("HTTP 503".into())),
                _ => Ok(vec![1, 2]),
            }
        });
        assert_eq!(hasil.unwrap(), [1, 2]);
        // key 1 habis harian; key 2 sibuk 3 kali lalu pindah model; key 1 dipakai untuk model 2
        assert_eq!(urutan.len(), 5);
        assert_eq!(urutan[4], ("key-satu".to_string(), MODEL[1].to_string()));
        assert_eq!(baca_kuota(&d.path().join("kuota.json")).len(), 1);
        let r = s.bergantian(&mut |_, _| Err(Gagal::Kunci("HTTP 403".into())));
        assert!(r.unwrap_err().contains("ditolak"));
    }

    #[test]
    fn berhenti_kalau_semua_habis() {
        let d = tempfile::tempdir().unwrap();
        let batal = AtomicBool::new(false);
        let diam = |_: String| {};
        let mut s = Sesi::baru(vec!["a".into(), "b".into()], vec![MODEL[0].into()], HashMap::new(), d.path().join("kuota.json"), &batal, &diam);
        s.jeda_dasar = 0.0;
        // batas sesaat: tiap key dicoba sekali lagi setelah jeda, lalu menyerah
        let mut n = 0;
        let r = s.bergantian(&mut |_, _| { n += 1; Err(Gagal::Kuota("slow down".into())) });
        assert!(r.unwrap_err().contains("Kuota") && n == 4, "{n}");
        let isi = serde_json::json!({"error": {"message": "quota", "details": [{"violations": [{"quotaId": "RequestsPerDayPerModel"}]}]}});
        assert!(limit_harian(&pesan_http(429, &isi)).is_some());
    }

    #[test]
    fn teks_ditolak_tidak_merusak_bab_berikutnya() {
        let d = tempfile::tempdir().unwrap();
        let batal = AtomicBool::new(false);
        let diam = |_: String| {};
        let mut s = Sesi::baru(vec!["a".into(), "b".into()], vec![MODEL[0].into()], HashMap::new(), d.path().join("kuota.json"), &batal, &diam);
        let mut n = 0;
        let r = s.bergantian(&mut |_, _| {
            n += 1;
            Err(golongkan(400, "HTTP 400: Input blocked: The prompt contains sensitive words".into()))
        });
        assert!(r.unwrap_err().contains("filter konten") && n == 1);
        assert_eq!(s.bergantian(&mut |_, _| Ok(vec![1])).unwrap(), [1]);
    }

    #[test]
    fn pcm_jadi_mp3() {
        let mp3 = jadi_mp3(&vec![0u8; 48000]).unwrap();
        assert!(mp3.len() > 1000 && mp3[0] == 0xff);
    }
}

#[cfg(test)]
mod tests_gaya {
    #[test]
    fn gaya_hanya_untuk_model_38() {
        for m in super::MODEL {
            let isi = &super::badan_suara(m, "Charon", "Halo")["input"][0]["content"][0];
            assert_eq!(isi["text"], "Halo");
            assert_eq!(isi["annotations"][0]["style"] == super::GAYA, m.starts_with("gemini-3.8-"), "{m}");
        }
    }
}
