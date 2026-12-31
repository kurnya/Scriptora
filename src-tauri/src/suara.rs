//! Perintah untuk tab Suara. Key hanya disimpan di Windows Credential Manager (entri yang sama dengan
//! aplikasi lama) dan tidak pernah dikirim utuh ke tampilan.
use crate::{akar, dir};
use inti::gemini::{self, Sesi};
use inti::suara::{self, Hasil, Pengaturan, DIBATALKAN};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

#[derive(Default)]
pub struct Tugas {
    pub(crate) jalan: Arc<AtomicBool>,
    batal: Arc<AtomicBool>,
}

fn entri() -> Result<keyring::Entry, String> {
    keyring::Entry::new_with_target("PembacaBab", "PembacaBab", "gemini").map_err(|e| format!("Penyimpanan key tidak tersedia: {e}"))
}

fn entri_groq() -> Result<keyring::Entry, String> {
    keyring::Entry::new_with_target("PembacaBabGroq", "PembacaBab", "groq").map_err(|e| format!("Penyimpanan key tidak tersedia: {e}"))
}

/// Satu key per baris; kosong berarti belum diisi.
pub fn daftar_groq() -> Result<Vec<String>, String> {
    match entri_groq()?.get_password() {
        Ok(s) => Ok(s.split_whitespace().map(String::from).collect()),
        Err(keyring::Error::NoEntry) => Ok(Vec::new()),
        Err(e) => Err(format!("Tidak bisa membaca API key Groq: {e}")),
    }
}

fn tulis_groq(daftar: &[String]) -> Result<(), String> {
    let e = entri_groq()?;
    let hasil = if daftar.is_empty() {
        match e.delete_credential() {
            Err(keyring::Error::NoEntry) => Ok(()),
            x => x,
        }
    } else {
        e.set_password(&daftar.join("\n"))
    };
    hasil.map_err(|e| format!("Tidak bisa menyimpan API key Groq: {e}"))
}

/// 4 huruf terakhir saja yang boleh sampai ke tampilan.
#[tauri::command(async)]
pub fn kunci_groq() -> Result<Vec<String>, String> {
    Ok(daftar_groq()?.iter().map(|k| k[k.len().saturating_sub(4)..].into()).collect())
}

#[tauri::command(async)]
pub fn tambah_kunci_groq(kunci: String) -> Result<usize, String> {
    let mut daftar = daftar_groq()?;
    let baru = gabung(&mut daftar, &kunci)?;
    tulis_groq(&daftar)?;
    Ok(baru)
}

#[tauri::command(async)]
pub fn hapus_kunci_groq(i: usize) -> Result<(), String> {
    let mut daftar = daftar_groq()?;
    if i < daftar.len() {
        daftar.remove(i);
    }
    tulis_groq(&daftar)
}

/// Tambahkan key dari teks tempelan; mengembalikan jumlah yang benar-benar baru.
fn gabung(daftar: &mut Vec<String>, teks: &str) -> Result<usize, String> {
    let lama = daftar.len();
    // hasil tempel sering membawa koma atau tanda kutip
    for k in teks.split(|c: char| c.is_whitespace() || ",;\"'".contains(c)).filter(|k| !k.is_empty()) {
        if k.len() < 20 || !k.is_ascii() {
            return Err("Itu tidak seperti API key.".into());
        }
        if !daftar.iter().any(|d| d == k) {
            daftar.push(k.into());
        }
    }
    Ok(daftar.len() - lama)
}

pub fn daftar_kunci() -> Result<Vec<String>, String> {
    match entri()?.get_password() {
        Ok(s) => Ok(s.split_whitespace().map(String::from).collect()),
        Err(keyring::Error::NoEntry) => Ok(Vec::new()),
        Err(e) => Err(format!("Tidak bisa membaca API key: {e}")),
    }
}

fn tulis_kunci(daftar: &[String]) -> Result<(), String> {
    let e = entri()?;
    let hasil = if daftar.is_empty() {
        match e.delete_credential() {
            Err(keyring::Error::NoEntry) => Ok(()),
            x => x,
        }
    } else {
        e.set_password(&daftar.join("\n"))
    };
    hasil.map_err(|e| format!("Tidak bisa menyimpan API key: {e}"))
}

/// Berkas bersama semua proyek. Pertama kali, isinya diambil dari data lama yang ada di proyek.
pub fn berkas_bersama(app: &AppHandle, id: &str, nama: &str, lama: &str) -> Result<PathBuf, String> {
    let tujuan = akar(app)?.join(nama);
    let sumber = dir(app, id)?.join("audio").join(lama);
    if !tujuan.exists() && sumber.is_file() {
        fs::copy(&sumber, &tujuan).map_err(|e| format!("Gagal menyalin {nama}: {e}"))?;
    }
    Ok(tujuan)
}

pub fn baca_cfg(p: &Path) -> Result<Pengaturan, String> {
    match fs::read(p) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("Pengaturan rusak ({}): {e}", p.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Pengaturan::default()),
        Err(e) => Err(format!("Pengaturan tidak bisa dibaca: {e}")),
    }
}

pub fn berkas_cfg(app: &AppHandle, id: &str) -> Result<PathBuf, String> {
    berkas_bersama(app, id, "pengaturan.json", "pengaturan_pembaca.json")
}

#[derive(serde::Serialize)]
pub struct Kunci {
    akhir: String,
    nama: String,
    habis: Vec<gemini::StatusModel>,
}

#[derive(serde::Serialize)]
pub struct InfoSuara {
    cfg: Pengaturan,
    model: Vec<&'static str>,
    kunci: Vec<Kunci>,
    kamus: String,
    jalan: bool,
}

#[tauri::command(async)]
pub fn info_suara(app: AppHandle, tugas: State<Tugas>, id: String) -> Result<InfoSuara, String> {
    let cfg = baca_cfg(&berkas_cfg(&app, &id)?)?;
    let catatan = gemini::baca_kuota(&berkas_bersama(&app, &id, "kuota_gemini.json", "kuota_gemini.json")?);
    let model = gemini::urutan_model(&cfg.model_urut);
    let kunci = daftar_kunci()?
        .iter()
        .map(|k| {
            let sidik = gemini::sidik_kunci(k);
            Kunci {
                akhir: k[k.len().saturating_sub(4)..].into(),
                nama: cfg.nama_kunci.get(&sidik).cloned().unwrap_or_default(),
                habis: model
                    .iter()
                    .filter_map(|&m| {
                        let sampai = *catatan.get(&format!("{sidik}|{m}"))?;
                        (sampai > gemini::kini()).then_some(gemini::StatusModel { nama: m, sampai })
                    })
                    .collect(),
            }
        })
        .collect();
    let kamus = fs::read_to_string(dir(&app, &id)?.join("audio/kamus.txt")).unwrap_or_default();
    Ok(InfoSuara { cfg, model, kunci, kamus, jalan: tugas.jalan.load(Ordering::SeqCst) })
}

pub fn simpan(p: &Path, isi: &[u8]) -> Result<(), String> {
    let tmp = p.with_extension("tulis.part");
    fs::create_dir_all(p.parent().unwrap()).and_then(|()| fs::write(&tmp, isi)).and_then(|()| fs::rename(&tmp, p))
        .map_err(|e| format!("Gagal menyimpan {}: {e}", p.display()))
}

#[tauri::command(async)]
pub fn simpan_suara(app: AppHandle, id: String, cfg: Pengaturan) -> Result<(), String> {
    simpan(&berkas_cfg(&app, &id)?, &serde_json::to_vec_pretty(&cfg).map_err(|e| e.to_string())?)
}

#[tauri::command(async)]
pub fn simpan_kamus(app: AppHandle, id: String, teks: String) -> Result<(), String> {
    simpan(&dir(&app, &id)?.join("audio/kamus.txt"), teks.as_bytes())
}

#[tauri::command(async)]
pub fn tambah_kunci(kunci: String) -> Result<usize, String> {
    let mut daftar = daftar_kunci()?;
    let baru = gabung(&mut daftar, &kunci)?;
    tulis_kunci(&daftar)?;
    Ok(baru)
}

/// aksi: "naik", "hapus", atau "nama".
#[tauri::command(async)]
pub fn ubah_kunci(app: AppHandle, id: String, i: usize, aksi: String, nama: Option<String>) -> Result<(), String> {
    let mut daftar = daftar_kunci()?;
    if i >= daftar.len() {
        return Ok(());
    }
    match aksi.as_str() {
        "naik" if i > 0 => daftar.swap(i - 1, i),
        "hapus" => {
            daftar.remove(i);
        }
        "nama" => {
            let p = berkas_cfg(&app, &id)?;
            let mut cfg = baca_cfg(&p)?;
            let nama: String = nama.unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect();
            let sidik = gemini::sidik_kunci(&daftar[i]);
            if nama.is_empty() {
                cfg.nama_kunci.remove(&sidik);
            } else {
                cfg.nama_kunci.insert(sidik, nama);
            }
            return simpan(&p, &serde_json::to_vec_pretty(&cfg).map_err(|e| e.to_string())?);
        }
        _ => return Ok(()),
    }
    tulis_kunci(&daftar)
}

#[derive(serde::Serialize, Clone)]
struct Maju {
    id: String,
    stem: String,
    status: &'static str,
    i: usize,
    n: usize,
}

#[tauri::command(async)]
pub fn batal_mp3(tugas: State<Tugas>) {
    tugas.batal.store(true, Ordering::SeqCst);
}

#[tauri::command(async)]
pub fn buat_mp3(app: AppHandle, tugas: State<Tugas>, id: String, stems: Vec<String>) -> Result<(), String> {
    let folder = dir(&app, &id)?;
    let cfg = baca_cfg(&berkas_cfg(&app, &id)?)?;
    let kunci = if cfg.suara.starts_with("gemini:") { daftar_kunci()? } else { Vec::new() };
    let kuota = berkas_bersama(&app, &id, "kuota_gemini.json", "kuota_gemini.json")?;
    if tugas.jalan.swap(true, Ordering::SeqCst) {
        return Err("Masih ada pembuatan suara yang berjalan.".into());
    }
    let (jalan, batal) = (tugas.jalan.clone(), tugas.batal.clone());
    batal.store(false, Ordering::SeqCst);
    // log menyebut judul bab seperti di daftar; nomor berkas (ch033) bisa berbeda dari nomor chapter
    let judul: HashMap<String, String> = inti::proyek::daftar_bab(&folder).into_iter().map(|b| (b.stem, b.judul)).collect();
    std::thread::spawn(move || {
        let log = |t: String| {
            let _ = app.emit("log", t);
        };
        let model = gemini::urutan_model(&cfg.model_urut).into_iter().filter(|m| !cfg.model_mati.iter().any(|x| x == m)).map(String::from).collect();
        let mut sesi = Sesi::baru(kunci, model, cfg.nama_kunci.clone(), kuota, &batal, &log);
        let n = stems.len();
        let (mut dibuat, mut dilewati, mut gagal) = (0, 0, 0);
        let mut berhenti: Option<String> = None; // alasan proses dihentikan sebelum semua bab dikerjakan
        for (i, stem) in stems.into_iter().enumerate() {
            let kirim = |status| {
                let _ = app.emit("suara", Maju { id: id.clone(), stem: stem.clone(), status, i: i + 1, n });
            };
            if batal.load(Ordering::SeqCst) {
                break;
            }
            kirim("proses");
            let bab = judul.get(&stem).unwrap_or(&stem);
            let mulai = std::time::Instant::now();
            log(format!("[{}/{n}] {bab}: mulai.", i + 1));
            // panic di satu bab tidak boleh membuat tugas terkunci "masih berjalan"
            let hasil = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| suara::buat_bab(&folder, &stem, &cfg, &mut sesi)))
                .unwrap_or_else(|_| Err("Kesalahan internal.".into()));
            match hasil {
                Ok(Hasil::Dibuat) => {
                    dibuat += 1;
                    log(format!("[{}/{n}] {bab}: MP3 selesai ({} detik).", i + 1, mulai.elapsed().as_secs()));
                    kirim("mp3");
                }
                Ok(Hasil::Dilewati) => {
                    dilewati += 1;
                    log(format!("[{}/{n}] {bab}: dilewati, MP3 sudah ada.", i + 1));
                    kirim("mp3");
                }
                Err(e) if e == DIBATALKAN => break,
                Err(e) => {
                    gagal += 1;
                    log(format!("{bab}: {e}"));
                    kirim("gagal");
                    // kuota habis atau key bermasalah: bab berikutnya pasti gagal juga
                    if cfg.suara.starts_with("gemini:") && (e.contains("Kuota") || e.contains("API key") || e.contains("dikecualikan")) {
                        log(format!("Proses dibatalkan: {e}"));
                        berhenti = Some(e);
                        break;
                    }
                }
            }
        }
        let akhir = if batal.load(Ordering::SeqCst) { "Dibatalkan. " } else { "" };
        log(format!("{akhir}Selesai: {dibuat} dibuat, {dilewati} dilewati (sudah ada), {gagal} gagal."));
        jalan.store(false, Ordering::SeqCst);
        let _ = app.emit("suara-selesai", berhenti);
    });
    Ok(())
}
