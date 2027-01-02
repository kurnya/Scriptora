//! Video, thumbnail, daftar video, deskripsi, tampilan proyek, dan impor EPUB.
use inti::perabot::Perabot;
use crate::suara::{baca_cfg, daftar_groq, berkas_bersama, berkas_cfg, daftar_kunci, simpan};
use crate::{akar, dir, dokumen, pasang};
use inti::cerita::{self, Tokoh};
use inti::deskripsi::{self, Setelan};
use inti::gemini::Sesi;
use inti::{epub, proyek, suara};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

fn folder_mesin(app: &AppHandle) -> PathBuf {
    let terpasang = app.path().resource_dir().map(|r| r.join("mesin")).unwrap_or_default();
    if terpasang.join("mesin.py").is_file() {
        terpasang
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../mesin")
    }
}

/// Menjalankan mesin.py; baris progres diteruskan ke `baris`, hasil akhirnya dikembalikan.
fn mesin(app: &AppHandle, perintah: &str, tugas: &Value, baris: &dyn Fn(&Value)) -> Result<Value, String> {
    jalankan_mesin(app, perintah, tugas, None, baris)
}

/// `kunci_coba`: dipakai menggantikan key Groq yang tersimpan.
fn jalankan_mesin(app: &AppHandle, perintah: &str, tugas: &Value, kunci_coba: Option<String>, baris: &dyn Fn(&Value)) -> Result<Value, String> {
    let py = suara::python().ok_or("Python dengan edge-tts belum terpasang. Jalankan: py -3 -m pip install edge-tts pillow imageio-ffmpeg pywhispercpp")?;
    let kerja = akar(app)?.join(".kerja");
    fs::create_dir_all(&kerja).map_err(|e| e.to_string())?;
    // nama unik: dua permintaan cepat (mis. pratinjau) tidak boleh saling menimpa
    static URUT: AtomicUsize = AtomicUsize::new(0);
    let nama = format!("{perintah}-{}-{}", std::process::id(), URUT.fetch_add(1, Ordering::Relaxed));
    let berkas = kerja.join(format!("{nama}.json"));
    fs::write(&berkas, tugas.to_string()).map_err(|e| format!("Gagal menulis tugas: {e}"))?;
    let galat_log = kerja.join(format!("{nama}.log"));
    let galat = fs::File::create(&galat_log).map_err(|e| e.to_string())?;
    let mut program = suara::perintah(&py);
    if perintah == "video" || perintah == "periksa_groq" {
        // lewat lingkungan, bukan tugas.json: key tidak pernah ditulis ke berkas
        match kunci_coba.map_or_else(daftar_groq, |k| Ok(vec![k.trim().to_string()])) {
            Ok(k) if !k.is_empty() => {
                program.env("GROQ_API_KEY", k.join("\n"));
            }
            Ok(_) => {}
            Err(e) => baris(&json!({ "log": e })),
        }
    }
    let mut anak = program
        .env("PYTHONUTF8", "1")
        .env("PYTHONDONTWRITEBYTECODE", "1") // folder pemasangan tidak perlu diisi cache
        .arg(folder_mesin(app).join("mesin.py"))
        .arg(perintah)
        .arg(&berkas)
        .stdout(Stdio::piped())
        .stderr(galat)
        .spawn()
        .map_err(|e| format!("Python tidak bisa dijalankan: {e}"))?;
    let mut hasil = None;
    for l in BufReader::new(anak.stdout.take().unwrap()).lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
        if let Some(h) = v.get("hasil") {
            hasil = Some(Ok(h.clone()));
        } else if let Some(g) = v.get("galat") {
            hasil = Some(Err(g.as_str().unwrap_or("gagal").to_string()));
        } else {
            baris(&v);
        }
    }
    let _ = anak.wait();
    let hasil = hasil.unwrap_or_else(|| {
        let log = fs::read_to_string(&galat_log).unwrap_or_default();
        Err(log.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("Mesin video berhenti tanpa pesan.").to_string())
    });
    let _ = fs::remove_file(&berkas);
    let _ = fs::remove_file(&galat_log);
    hasil
}

/// Bagian tugas yang sama untuk semua perintah.
fn dasar(app: &AppHandle, id: &str) -> Result<Value, String> {
    dasar_dengan(app, id, None)
}

/// `coba`: tampilan yang sedang diatur tapi belum disimpan (pratinjau).
fn dasar_dengan(app: &AppHandle, id: &str, coba: Option<proyek::Tampilan>) -> Result<Value, String> {
    let folder = dir(app, id)?;
    let mut info = proyek::info(&folder)?;
    if let Some(mut t) = coba {
        periksa(&t)?;
        t.latar_gambar = info.tampilan.latar_gambar;
        info.tampilan = t;
    }
    let bab: HashMap<String, (String, String)> = proyek::daftar_bab(&folder).into_iter().map(|b| (b.stem, (b.judul, b.vol))).collect();
    Ok(json!({ "proyek": folder, "novel": info.nama, "awalan": info.awalan, "tampilan": tampilan_mesin(&akar(app)?, &folder, &info), "bab": bab,
               "folder_model": pasang().map_or(akar(app)?, |d| d).join("model"),
               "folder_model_lain": dokumen(app)?.join("model"),
               "model": fs::read_to_string(akar(app)?.join("model_whisper.txt")).unwrap_or_default(),
               "mode": fs::read_to_string(akar(app)?.join("mode_whisper.txt")).unwrap_or_default() }))
}

fn folder_fon() -> PathBuf {
    PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())).join("Fonts")
}

const FON: [(&str, &str); 8] = [("Times New Roman", "times.ttf"), ("Cambria", "cambria.ttc"), ("Book Antiqua", "BKANT.TTF"),
    ("Palatino Linotype", "pala.ttf"), ("Segoe UI", "segoeui.ttf"), ("Calibri", "calibri.ttf"), ("Arial", "arial.ttf"), ("Verdana", "verdana.ttf")];

fn tampilan_mesin(akar: &Path, folder: &Path, info: &proyek::Info) -> Value {
    let mut t = serde_json::to_value(&info.tampilan).unwrap_or_default();
    let profil = proyek::profil(akar);
    if info.tampilan.nama_tanda.is_empty() {
        t["nama_tanda"] = json!(profil.nama_pena);
    }
    t["maskot"] = json!(proyek::maskot(akar, folder));
    if !info.tampilan.fon.is_empty() {
        t["fon"] = json!(folder_fon().join(&info.tampilan.fon));
    }
    t
}

/// Setelan deskripsi proyek; sebelum diubah, diambil dari pengaturan aplikasi lama yang ikut disalin.
fn setelan(folder: &Path, info: &proyek::Info) -> Setelan {
    info.deskripsi.clone().unwrap_or_else(|| {
        let lama = fs::read(folder.join("audio/pengaturan_pembaca.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        deskripsi::dari_lama(deskripsi::bawaan(&info.nama, &info.penulis), &lama)
    })
}

#[tauri::command(async)]
pub fn info_proyek(app: AppHandle, id: String) -> Result<Value, String> {
    let folder = dir(&app, &id)?;
    let info = proyek::info(&folder)?;
    let fon: Vec<_> = FON.iter().filter(|f| folder_fon().join(f.1).is_file()).collect();
    Ok(json!({ "tampilan": info.tampilan, "deskripsi": setelan(&folder, &info), "fon": fon,
               "maskot": folder.join("maskot.png").is_file(), "sampul": folder.join("sampul.png").is_file(),
               "nama_pena": proyek::profil(&akar(&app)?).nama_pena }))
}

fn periksa(t: &proyek::Tampilan) -> Result<(), String> {
    let warna = |w: &str| w.len() == 7 && w.starts_with('#') && w[1..].chars().all(|c| c.is_ascii_hexdigit());
    if ![&t.latar, &t.tinta, &t.redup].iter().all(|w| warna(w)) {
        return Err("Warna tidak sah.".into());
    }
    if !t.fon.is_empty() && !FON.iter().any(|f| f.1 == t.fon) {
        return Err("Fon tidak dikenal.".into());
    }
    Ok(())
}

#[tauri::command(async)]
pub fn simpan_proyek(app: AppHandle, id: String, tampilan: proyek::Tampilan, deskripsi: Setelan) -> Result<(), String> {
    let folder = dir(&app, &id)?;
    let mut info = proyek::info(&folder)?;
    periksa(&tampilan)?;
    info.tampilan = tampilan;
    info.tampilan.detik_gambar = info.tampilan.detik_gambar.clamp(0.0, 30.0);
    info.deskripsi = Some(deskripsi);
    proyek::simpan_info(&folder, &info)
}

/// Ganti `tujuan` dengan gambar pilihan pengguna, atau singkirkan (`hapus`). Yang lama disimpan sebagai cadangan.
fn ganti_gambar(app: &AppHandle, tujuan: &Path, hapus: bool) -> Result<bool, String> {
    let lama = tujuan.with_extension("png.lama");
    if hapus {
        if tujuan.is_file() {
            fs::rename(tujuan, lama).map_err(|e| e.to_string())?;
        }
        return Ok(true);
    }
    let Some(f) = app.dialog().file().add_filter("Gambar", &["png", "jpg", "jpeg", "webp"]).blocking_pick_file() else { return Ok(false) };
    let asal = f.into_path().map_err(|e| e.to_string())?;
    if tujuan.is_file() {
        fs::copy(tujuan, lama).map_err(|e| e.to_string())?;
    }
    fs::copy(&asal, tujuan).map_err(|e| format!("Gagal menyalin gambar: {e}"))?;
    Ok(true)
}

/// jenis: "maskot", "latar", atau "sampul" (kartu di halaman depan).
#[tauri::command(async)]
pub fn gambar_proyek(app: AppHandle, id: String, jenis: String, hapus: bool) -> Result<(), String> {
    let folder = dir(&app, &id)?;
    let mut info = proyek::info(&folder)?;
    let nama = match jenis.as_str() {
        "maskot" => "maskot.png",
        "latar" => "latar.png", // isinya boleh JPG; pembaca gambar mengenali dari isi
        "sampul" => "sampul.png",
        _ => return Err("Jenis gambar tidak dikenal.".into()),
    };
    if ganti_gambar(&app, &folder.join(nama), hapus)? && jenis == "latar" {
        info.tampilan.latar_gambar = if hapus { String::new() } else { nama.into() };
        proyek::simpan_info(&folder, &info)?;
    }
    Ok(())
}

#[tauri::command(async)]
pub fn info_profil(app: AppHandle) -> Result<Value, String> {
    let akar = akar(&app)?;
    Ok(json!({ "nama_pena": proyek::profil(&akar).nama_pena, "maskot": akar.join("maskot.png").is_file() }))
}

#[tauri::command(async)]
pub fn simpan_profil(app: AppHandle, nama_pena: String) -> Result<(), String> {
    proyek::simpan_profil(&akar(&app)?, &proyek::Profil { nama_pena: nama_pena.trim().chars().take(40).collect() })
}

#[tauri::command(async)]
pub fn gambar_profil(app: AppHandle, hapus: bool) -> Result<(), String> {
    let akar = akar(&app)?;
    proyek::profil(&akar); // isi awal dibuat lebih dulu, supaya tidak menimpa pilihan ini
    fs::create_dir_all(&akar).map_err(|e| e.to_string())?;
    ganti_gambar(&app, &akar.join("maskot.png"), hapus).map(|_| ())
}

#[tauri::command(async)]
pub fn maskot_profil(app: AppHandle) -> Result<Response, String> {
    Ok(Response::new(fs::read(akar(&app)?.join("maskot.png")).map_err(|e| e.to_string())?))
}

fn bahan(folder: &Path, stems: &[String]) -> Result<Vec<Value>, String> {
    let vol: HashMap<String, String> = proyek::daftar_bab(folder).into_iter().map(|b| (b.stem, b.vol)).collect();
    stems
        .iter()
        .map(|s| {
            let b = proyek::baca_bab(folder, s)?;
            let paragraf: Vec<&str> = b.suara.iter().filter(|x| x.tag == "p").map(|x| x.teks.as_str()).collect();
            Ok(json!({ "stem": s, "judul": b.judul, "volume": vol.get(s).cloned().unwrap_or_default(), "paragraf": paragraf, "gambar": b.gambar }))
        })
        .collect()
}

#[tauri::command(async)]
pub fn pratinjau_video(app: AppHandle, id: String, stem: String, i: i64, tampilan: Option<proyek::Tampilan>) -> Result<Value, String> {
    let satu = tampilan.is_some(); // pratinjau pengaturan cukup satu halaman
    let mut t = dasar_dengan(&app, &id, tampilan)?;
    t["satu"] = json!(satu);
    t["pilih"] = json!(bahan(&dir(&app, &id)?, &[stem])?);
    t["i"] = json!(i);
    mesin(&app, "pratinjau", &t, &|_| {})
}

#[tauri::command(async)]
pub fn model_whisper(app: AppHandle, id: String) -> Result<Value, String> {
    let t = dasar(&app, &id)?;
    Ok(json!({ "daftar": mesin(&app, "model", &t, &|_| {})?, "pilih": t["model"], "mode": t["mode"] }))
}

/// "paralel" (bawaan) atau "normal": cara Groq dan Whisper lokal berbagi kerja.
#[tauri::command(async)]
pub fn pilih_mode(app: AppHandle, mode: String) -> Result<(), String> {
    fs::write(akar(&app)?.join("mode_whisper.txt"), mode).map_err(|e| format!("Gagal menyimpan mode: {e}"))
}

/// Tanpa `kunci`: semua key tersimpan, berurutan. Dengan `kunci`: key yang belum disimpan itu saja.
#[tauri::command(async)]
pub fn periksa_groq(app: AppHandle, id: String, kunci: Option<String>) -> Result<Value, String> {
    let t = dasar(&app, &id)?;
    jalankan_mesin(&app, "periksa_groq", &t, kunci, &|_| {})
}

/// Berlaku untuk semua proyek; kosong berarti otomatis.
#[tauri::command(async)]
pub fn pilih_model(app: AppHandle, model: String) -> Result<(), String> {
    fs::write(akar(&app)?.join("model_whisper.txt"), model).map_err(|e| format!("Gagal menyimpan pilihan model: {e}"))
}

#[derive(Default)]
pub struct TugasVideo(pub std::sync::Arc<AtomicBool>);

#[tauri::command(async)]
pub fn batal_video(app: AppHandle) -> Result<(), String> {
    fs::write(akar(&app)?.join(".kerja/batal"), "").map_err(|e| format!("Tidak bisa membatalkan: {e}"))
}

#[tauri::command(async)]
pub fn buat_video(app: AppHandle, tugas: State<TugasVideo>, id: String, stems: Vec<String>) -> Result<(), String> {
    let folder = dir(&app, &id)?;
    let cfg = baca_cfg(&berkas_cfg(&app, &id)?)?;
    let kamus: HashMap<String, String> = if cfg.pakai_kamus {
        suara::baca_kamus(&fs::read_to_string(folder.join("audio/kamus.txt")).unwrap_or_default()).into_iter().collect()
    } else {
        HashMap::new()
    };
    let mut t = dasar(&app, &id)?;
    let batal = akar(&app)?.join(".kerja/batal");
    t["pilih"] = json!(bahan(&folder, &stems)?);
    t["kamus"] = json!(kamus);
    t["detik_gambar"] = json!(proyek::info(&folder)?.tampilan.detik_gambar);
    t["batal"] = json!(batal);
    if tugas.0.swap(true, Ordering::SeqCst) {
        return Err("Masih ada video atau pemasangan GPU yang berjalan. Tunggu sampai selesai (lihat Log, tab Video).".into());
    }
    let _ = fs::remove_file(&batal);
    let jalan = tugas.0.clone();
    std::thread::spawn(move || {
        let hasil = mesin(&app, "video", &t, &|v| {
            if let Some(l) = v.get("log") {
                let _ = app.emit("log-video", l.as_str());
            } else {
                let _ = app.emit("video-maju", v.get("progres"));
            }
        });
        let pesan = match hasil {
            Ok(nama) => format!("Video selesai: {}", nama.as_str().unwrap_or("")),
            Err(e) if e == "DIBATALKAN" => "Video dibatalkan.".into(),
            Err(e) => format!("Gagal membuat video: {e}"),
        };
        let _ = app.emit("log-video", &pesan);
        jalan.store(false, Ordering::SeqCst);
        let _ = app.emit("video-selesai", pesan);
    });
    Ok(())
}

#[tauri::command(async)]
pub fn daftar_video(app: AppHandle, id: String) -> Result<Value, String> {
    let mut t = dasar(&app, &id)?;
    let folder = dir(&app, &id)?;
    proyek::rapikan_video(&folder)?;
    t["pola_judul"] = json!(setelan(&folder, &proyek::info(&folder)?).desk_judul);
    mesin(&app, "daftar", &t, &|_| {})
}

#[tauri::command(async)]
pub fn buat_thumbnail(app: AppHandle, id: String, no: u64, tegak: bool) -> Result<Value, String> {
    let mut t = dasar(&app, &id)?;
    t["no"] = json!(no);
    t["tegak"] = json!(tegak);
    mesin(&app, "thumbnail", &t, &|_| {})
}

fn berkas_catatan(folder: &Path) -> PathBuf {
    folder.join("video/daftar_video.json")
}

fn baca_catatan(folder: &Path) -> Result<Vec<Value>, String> {
    let p = berkas_catatan(folder);
    serde_json::from_slice(&fs::read(&p).map_err(|e| format!("Daftar video tidak terbaca: {e}"))?).map_err(|e| format!("Daftar video rusak: {e}"))
}

#[tauri::command(async)]
pub fn simpan_desk(app: AppHandle, id: String, no: u64, teks: String, tiktok: Option<bool>) -> Result<(), String> {
    let folder = dir(&app, &id)?;
    let mut catatan = baca_catatan(&folder)?;
    let c = catatan.iter_mut().find(|c| c["no"] == no).ok_or("Video itu tidak ada di daftar.")?;
    c[if tiktok == Some(true) { "tiktok" } else { "desk" }] = json!(teks);
    simpan(&berkas_catatan(&folder), &serde_json::to_vec(&catatan).map_err(|e| e.to_string())?)
}

/// Tanda "sudah diunggah" per platform, diisi sendiri oleh pengguna.
/// Halaman upload resmi, dibuka di browser bawaan. Berkasnya dipilih sendiri oleh pengguna.
#[tauri::command(async)]
pub fn buka_unggah(app: AppHandle, tiktok: bool) -> Result<(), String> {
    let url = if tiktok { "https://www.tiktok.com/tiktokstudio/upload#scriptora" } else { "https://www.youtube.com/upload#scriptora" };
    app.opener().open_url(url, None::<&str>).map_err(|e| format!("Browser tidak bisa dibuka: {e}"))
}

/// Halaman Audio AI Studio; "#scriptora" menyuruh ekstensi Chrome langsung mengisi dari salinan.
#[tauri::command(async)]
pub fn buka_studio(app: AppHandle) -> Result<(), String> {
    app.opener().open_url("https://aistudio.google.com/generate-speech#scriptora", None::<&str>).map_err(|e| format!("Browser tidak bisa dibuka: {e}"))
}

/// Jalur berkas video untuk pemutar; hanya berkas itu yang dibuka untuk tampilan.
#[tauri::command(async)]
pub fn putar_video(app: AppHandle, id: String, no: u64) -> Result<String, String> {
    let folder = dir(&app, &id)?;
    let catatan = baca_catatan(&folder)?;
    let nama = catatan.iter().find(|c| c["no"] == no).and_then(|c| c["file"].as_str()).ok_or("Video itu tidak ada di daftar.")?;
    let p = folder.join("video").join(nama.split('/').collect::<PathBuf>());
    if !p.is_file() {
        return Err("Berkas videonya tidak ditemukan.".into());
    }
    app.asset_protocol_scope().allow_file(&p).map_err(|e| format!("Video tidak bisa dibuka: {e}"))?;
    Ok(p.to_string_lossy().into_owned())
}

#[tauri::command(async)]
pub fn tandai_unggah(app: AppHandle, id: String, no: u64, tiktok: bool, sudah: bool) -> Result<(), String> {
    let folder = dir(&app, &id)?;
    let mut catatan = baca_catatan(&folder)?;
    let c = catatan.iter_mut().find(|c| c["no"] == no).ok_or("Video itu tidak ada di daftar.")?;
    c[if tiktok { "unggah_tt" } else { "unggah_yt" }] = json!(sudah);
    simpan(&berkas_catatan(&folder), &serde_json::to_vec(&catatan).map_err(|e| e.to_string())?)
}

// Video pendek dibuat di luar aplikasi; salinannya dan captionnya disimpan per proyek.
fn folder_short(folder: &Path) -> PathBuf {
    folder.join("video").join("Short")
}

fn baca_short(folder: &Path) -> Result<Vec<Value>, String> {
    baca_json(&folder_short(folder).join("short.json"))
}

fn tulis_short(folder: &Path, daftar: &[Value]) -> Result<(), String> {
    simpan(&folder_short(folder).join("short.json"), &serde_json::to_vec_pretty(daftar).map_err(|e| e.to_string())?)
}

fn berkas_video_short(folder: &Path, c: &Value) -> PathBuf {
    folder_short(folder).join(c["file"].as_str().unwrap_or_default().split('/').collect::<PathBuf>())
}

#[tauri::command(async)]
pub fn daftar_short(app: AppHandle, id: String) -> Result<Vec<Value>, String> {
    let folder = dir(&app, &id)?;
    proyek::rapikan_video(&folder)?;
    proyek::rapikan_short(&folder)?;
    let mut ada: Vec<Value> = baca_short(&folder)?.into_iter().filter(|c| berkas_video_short(&folder, c).is_file()).collect();
    for c in &mut ada {
        // yang tampil cukup nama berkasnya
        c["file"] = c["file"].as_str().and_then(|f| f.rsplit('/').next()).unwrap_or_default().into();
    }
    Ok(ada)
}

#[tauri::command(async)]
pub fn tambah_short(app: AppHandle, id: String, stem: String) -> Result<Option<String>, String> {
    let folder = dir(&app, &id)?;
    let judul = proyek::baca_bab(&folder, &stem)?.judul;
    let Some(f) = app.dialog().file().add_filter("Video", &["mp4"]).blocking_pick_file() else { return Ok(None) };
    pindahkan_short(&folder, &f.into_path().map_err(|e| e.to_string())?, stem, judul).map(Some)
}

/// "Chapter 21 - Judul" menjadi "Ch 21 Judul", aman dipakai sebagai nama berkas.
fn nama_short(judul: &str) -> String {
    let judul = match judul.strip_prefix("Chapter ") {
        Some(sisa) if sisa.starts_with(|c: char| c.is_ascii_digit()) => {
            let n = sisa.find(|c: char| !c.is_ascii_digit()).unwrap_or(sisa.len());
            format!("Ch {} {}", &sisa[..n], sisa[n..].trim_start_matches([' ', '-', '–', '—', ':', '.']))
        }
        _ => judul.to_string(),
    };
    let bersih: String = judul.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { ' ' } else { c }).collect();
    // dipotong: nama ini dipakai dua kali di jalur (folder + berkas)
    let pendek: String = bersih.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(75).collect();
    pendek.trim_end_matches(['.', ' ']).to_string()
}

fn pindahkan_short(folder: &Path, asal: &Path, stem: String, judul: String) -> Result<String, String> {
    // memilih berkas yang sudah ada di folder proyek akan merusak entri lain saat aslinya dihapus
    if asal.canonicalize().map_err(|e| e.to_string())?.starts_with(folder.canonicalize().map_err(|e| e.to_string())?) {
        return Err("Video itu sudah ada di folder aplikasi.".into());
    }
    let mut daftar = baca_short(folder)?;
    let no = daftar.iter().filter_map(|c| c["no"].as_u64()).max().unwrap_or(0) + 1;
    let file = proyek::jalur_short(folder, &stem, &format!("{no:03} {}.mp4", nama_short(&judul)));
    let tujuan = berkas_video_short(folder, &json!({ "file": file }));
    fs::create_dir_all(tujuan.parent().unwrap()).map_err(|e| e.to_string())?;
    if tujuan.exists() {
        return Err(format!("Sudah ada berkas di {}. Pindahkan dulu berkas itu.", tujuan.display()));
    }
    // disalin dulu; aslinya baru dihapus setelah salinan dan catatannya tersimpan
    fs::copy(&asal, &tujuan).map_err(|e| format!("Video tidak bisa dipindahkan: {e}"))?;
    daftar.push(json!({ "no": no, "stem": stem, "judul": judul, "file": file }));
    tulis_short(folder, &daftar)?;
    Ok(match fs::remove_file(asal) {
        Ok(()) => "Video dipindahkan ke folder aplikasi.".into(),
        Err(e) => format!("Video ditambahkan, tetapi berkas asalnya belum terhapus ({e}): {}", asal.display()),
    })
}

/// Isi video nomor `no` diganti, kecuali yang sudah diunggah. Nama, caption, dan tanda unggahnya tetap; video lama tertimpa.
fn ganti_berkas(folder: &Path, no: u64, baru: &Path) -> Result<String, String> {
    if baru.canonicalize().map_err(|e| e.to_string())?.starts_with(folder.canonicalize().map_err(|e| e.to_string())?) {
        return Err("Video itu sudah ada di folder aplikasi.".into());
    }
    let daftar = baca_short(folder)?;
    let c = daftar.iter().find(|c| c["no"] == no).ok_or("Video itu tidak ada di daftar.")?;
    if ["youtube", "tiktok"].iter().any(|k| c["unggah"][*k] == true) {
        return Err("Video ini sudah ditandai diunggah ke YouTube/TikTok, jadi tidak bisa diganti.".into());
    }
    let tujuan = berkas_video_short(folder, c);
    let sementara = tujuan.with_extension("baru");
    let gagal = |e: std::io::Error| format!("Video tidak bisa diganti: {e}");
    fs::create_dir_all(tujuan.parent().unwrap()).map_err(gagal)?;
    // disalin ke samping dulu: video lama baru tertimpa kalau salinannya utuh
    fs::copy(baru, &sementara).map_err(gagal)?;
    if let Err(e) = fs::rename(&sementara, &tujuan) {
        let _ = fs::remove_file(&sementara);
        return Err(gagal(e));
    }
    let _ = fs::remove_file(baru);
    Ok("Video diganti.".into())
}

#[tauri::command(async)]
pub fn ganti_short(app: AppHandle, id: String, no: u64) -> Result<Option<String>, String> {
    let folder = dir(&app, &id)?;
    let Some(f) = app.dialog().file().add_filter("Video", &["mp4"]).blocking_pick_file() else { return Ok(None) };
    ganti_berkas(&folder, no, &f.into_path().map_err(|e| e.to_string())?).map(Some)
}

// Satu render saja sekaligus; pipa stdin-nya dipakai untuk membatalkan.
static RENDER_JALAN: AtomicBool = AtomicBool::new(false);
static RENDER_PIPA: Mutex<Option<std::process::ChildStdin>> = Mutex::new(None);
// Video yang sudah jadi tetapi belum disimpan: menunggu ditinjau.
static RENDER_HASIL: Mutex<Option<Tinjauan>> = Mutex::new(None);

struct Tinjauan { folder: PathBuf, video: PathBuf, zip: PathBuf, stem: String, judul: String, ganti: Option<u64> }

/// Zip kode animasi dari AI dirender menjadi video untuk ditinjau; mengembalikan jalurnya.
/// `None` = pemilihan berkas dibatalkan, tinjauan sebelumnya tetap ada.
#[tauri::command(async)]
pub fn render_short(app: AppHandle, id: String, stem: String, ganti: Option<u64>, proyek: String) -> Result<Option<String>, String> {
    if RENDER_JALAN.swap(true, Ordering::SeqCst) {
        return Err("Masih ada video yang dirender.".into());
    }
    let hasil = render_zip(&app, &id, stem, ganti, &proyek);
    *RENDER_PIPA.lock().unwrap() = None;
    RENDER_JALAN.store(false, Ordering::SeqCst);
    hasil
}

#[tauri::command]
pub fn batal_render() {
    if let Some(p) = RENDER_PIPA.lock().unwrap().as_mut() {
        let _ = p.write_all(b"batal\n");
    }
}

fn render_zip(app: &AppHandle, id: &str, stem: String, ganti: Option<u64>, proyek: &str) -> Result<Option<String>, String> {
    let folder = dir(app, id)?;
    let judul = proyek::baca_bab(&folder, &stem)?.judul;
    let Some(f) = app.dialog().file().add_filter("Zip animasi", &["zip"]).blocking_pick_file() else { return Ok(None) };
    let zip = f.into_path().map_err(|e| e.to_string())?;
    let py = suara::python().ok_or("Python belum terpasang. Jalankan: py -3 -m pip install edge-tts imageio-ffmpeg")?;
    static URUT: AtomicUsize = AtomicUsize::new(0);
    let induk = akar(app)?.join(".kerja");
    // hasil yang belum disimpan (juga sisa sesi lalu) diganti oleh render yang baru
    *RENDER_HASIL.lock().unwrap() = None;
    for e in fs::read_dir(&induk).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with("render-") {
            let _ = fs::remove_dir_all(e.path());
        }
    }
    let kerja = induk.join(format!("render-{}-{}", std::process::id(), URUT.fetch_add(1, Ordering::Relaxed)));
    fs::create_dir_all(&kerja).map_err(|e| e.to_string())?;
    let keluar = kerja.join(zip.file_stem().ok_or("Berkas tidak dikenal.")?).with_extension("");
    let keluar = PathBuf::from(format!("{}.mp4", keluar.display()));
    let galat_log = kerja.join("galat.log");
    let mut anak = suara::perintah(&py)
        .env("PYTHONUTF8", "1")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .arg(folder_mesin(app).join("coba_render.py"))
        .arg(&zip)
        .args(["--tanpa-jendela", "--pipa", "--keluar"])
        .arg(&keluar)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(fs::File::create(&galat_log).map_err(|e| e.to_string())?)
        .spawn()
        .map_err(|e| format!("Python tidak bisa dijalankan: {e}"))?;
    *RENDER_PIPA.lock().unwrap() = anak.stdin.take();
    let mut galat = None;
    for l in BufReader::new(anak.stdout.take().unwrap()).lines().map_while(Result::ok) {
        if let Some(m) = l.strip_prefix("MAJU ") {
            let mut x = m.split(' ');
            let (n, total, fps) = (x.next().unwrap_or("0"), x.next().unwrap_or("0"), x.next().unwrap_or("0"));
            let _ = app.emit("render-maju", json!({ "n": n.parse::<u64>().unwrap_or(0), "total": total.parse::<u64>().unwrap_or(0), "fps": fps }));
        } else if let Some(g) = l.strip_prefix("GALAT ") {
            galat = Some(g.to_string());
        } else {
            let _ = app.emit("log-video", l);
        }
    }
    let status = anak.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        let galat = galat.unwrap_or_else(|| {
            let log = fs::read_to_string(&galat_log).unwrap_or_default();
            format!("Render gagal. {}", log.lines().last().unwrap_or_default())
        });
        let _ = fs::remove_dir_all(&kerja);
        return Err(galat);
    }
    app.asset_protocol_scope().allow_file(&keluar).map_err(|e| format!("Video tidak bisa dibuka: {e}"))?;
    // zip dihapus saat video disimpan, jadi tempat, tokoh, dan perabot barunya dicatat sekarang
    let mut baru = inti::perabot::dari_zip(&zip);
    if !baru.is_empty() {
        let daftar = kerja.join("cuplik.json");
        // tanpa gambar pun tetap bisa disetujui
        let gambar: HashMap<String, String> = lotm(&py, proyek, &["cuplik".as_ref(), zip.as_ref(), daftar.as_ref()])
            .and_then(|_| baca_json(&daftar)).unwrap_or_else(|e| { let _ = app.emit("log-video", format!("Cuplikan gambar tidak dibuat: {e}")); HashMap::new() });
        for p in &mut baru {
            p.gambar = gambar.get(&p.kunci()).cloned().unwrap_or_default();
        }
    }
    if let Err(e) = catat_perabot(&folder, &stem, &baru) {
        let _ = app.emit("log-video", format!("Hal baru di zip tidak tercatat: {e}"));
    }
    let jalur = keluar.to_string_lossy().into_owned();
    *RENDER_HASIL.lock().unwrap() = Some(Tinjauan { folder, video: keluar, zip, stem, judul, ganti });
    Ok(Some(jalur))
}

fn berkas_perabot(folder: &Path, stem: &str) -> Result<PathBuf, String> {
    let p = berkas_cerita(folder, stem)?;
    Ok(p.with_file_name("perabot").join(p.file_name().unwrap_or_default()))
}

fn catat_perabot(folder: &Path, stem: &str, baru: &[Perabot]) -> Result<(), String> {
    let berkas = berkas_perabot(folder, stem)?;
    fs::create_dir_all(berkas.parent().unwrap()).map_err(|e| e.to_string())?;
    simpan(&berkas, &serde_json::to_vec_pretty(baru).map_err(|e| e.to_string())?)
}

/// Jalankan alat di folder proyek animasi (`alat/lotm.py`); galatnya baris terakhir yang dicetak.
fn lotm(py: &[&str], proyek: &str, arg: &[&std::ffi::OsStr]) -> Result<(), String> {
    let alat = Path::new(proyek).join("alat/lotm.py");
    if proyek.is_empty() || !alat.is_file() {
        return Err("folder proyek belum punya alat/lotm.py".into());
    }
    let o = suara::perintah(py).env("PYTHONUTF8", "1").env("PYTHONDONTWRITEBYTECODE", "1").current_dir(proyek).arg(&alat).args(arg)
        .stdin(Stdio::null()).output().map_err(|e| format!("Python tidak bisa dijalankan: {e}"))?;
    if o.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("alat proyek gagal").trim_start_matches("GAGAL: ").to_string())
}

/// Tempat, tokoh, dan perabot dari zip bab ini, beserta statusnya di folder proyek animasi.
#[tauri::command(async)]
pub fn perabot_bab(app: AppHandle, id: String, stem: String, proyek: String) -> Result<Value, String> {
    let baru: Vec<Perabot> = baca_json(&berkas_perabot(&dir(&app, &id)?, &stem)?)?;
    Ok(json!(baru.iter().map(|p| json!({
        "kunci": p.kunci(), "jenis": p.jenis, "nama": p.nama, "tempat": p.tempat, "gambar": p.gambar,
        "status": if proyek.is_empty() { "baru" } else { inti::perabot::status(Path::new(&proyek), p) },
    })).collect::<Vec<_>>()))
}

/// Setujui atau cabut hal-hal terpilih. Pustaka diuji dengan menggambar semua tempatnya; kalau gagal, tidak ada yang berubah.
#[tauri::command(async)]
pub fn atur_perabot(app: AppHandle, id: String, stem: String, proyek: String, bab: String, kunci: Vec<String>, ya: bool) -> Result<(), String> {
    if proyek.is_empty() {
        return Err("Isi Folder proyek di kotak Prompt animasi dulu.".into());
    }
    static ANTRE: Mutex<()> = Mutex::new(());
    let _satu = ANTRE.lock().unwrap_or_else(|e| e.into_inner());
    let mut pilih: Vec<Perabot> = baca_json(&berkas_perabot(&dir(&app, &id)?, &stem)?)?;
    pilih.retain(|p| kunci.contains(&p.kunci()));
    if pilih.is_empty() {
        return Err("Hal itu tidak ada di zip bab ini.".into());
    }
    let akar = Path::new(&proyek);
    inti::perabot::atur(akar, &pilih, ya, &bab, || {
        if !inti::perabot::punya_pustaka(akar) {
            return Ok(());
        }
        let py = suara::python().ok_or("Python belum terpasang. Jalankan: py -3 -m pip install edge-tts imageio-ffmpeg")?;
        lotm(&py, &proyek, &["panduan".as_ref()]).map_err(|e| format!("Tidak disimpan, pustaka gagal diuji: {e}"))
    })
}

#[tauri::command(async)]
pub fn perabot_disetujui(proyek: String) -> Value {
    json!(inti::perabot::disetujui(Path::new(&proyek)).iter()
        .map(|p| json!({ "nama": p.nama, "tempat": p.tempat, "berkas": inti::perabot::berkas(&p.tempat) })).collect::<Vec<_>>())
}

/// Tombol Simpan sesudah ditinjau: video masuk tab Video, zip dihapus.
#[tauri::command(async)]
pub fn simpan_render() -> Result<String, String> {
    let mut simpanan = RENDER_HASIL.lock().unwrap();
    let t = simpanan.as_ref().ok_or("Tidak ada video yang menunggu disimpan. Render zip-nya lagi.")?;
    masih_ada(&t.folder)?;
    let pesan = selesai_render(&t.folder, &t.video, &t.zip, t.stem.clone(), t.judul.clone(), t.ganti)?;
    if let Some(kerja) = t.video.parent() {
        let _ = fs::remove_dir_all(kerja);
    }
    *simpanan = None;
    Ok(pesan)
}

/// Zip dihapus hanya setelah videonya tersimpan di proyek.
fn selesai_render(folder: &Path, video: &Path, zip: &Path, stem: String, judul: String, ganti: Option<u64>) -> Result<String, String> {
    let pesan = match ganti {
        Some(no) => ganti_berkas(folder, no, video)?,
        None => {
            pindahkan_short(folder, video, stem, judul)?;
            "Video disimpan di tab Video.".into()
        }
    };
    Ok(match fs::remove_file(zip) {
        Ok(()) => format!("{pesan} Zip sudah dihapus."),
        Err(e) => format!("{pesan} Tetapi zip belum terhapus ({e})."),
    })
}

#[tauri::command(async)]
pub fn putar_short(app: AppHandle, id: String, no: u64) -> Result<String, String> {
    let folder = dir(&app, &id)?;
    let daftar = baca_short(&folder)?;
    let c = daftar.iter().find(|c| c["no"] == no).ok_or("Video itu tidak ada di daftar.")?;
    let p = berkas_video_short(&folder, c);
    if !p.is_file() {
        return Err("Berkas videonya tidak ditemukan.".into());
    }
    app.asset_protocol_scope().allow_file(&p).map_err(|e| format!("Video tidak bisa dibuka: {e}"))?;
    Ok(p.to_string_lossy().into_owned())
}

#[tauri::command(async)]
pub fn buat_caption(app: AppHandle, id: String, no: u64) -> Result<Value, String> {
    let folder = dir(&app, &id)?;
    let s = setelan(&folder, &proyek::info(&folder)?);
    let daftar = baca_short(&folder)?;
    let stem = daftar.iter().find(|c| c["no"] == no).and_then(|c| c["stem"].as_str()).ok_or("Video itu tidak ada di daftar.")?;
    let b = proyek::baca_bab(&folder, stem)?;
    let teks = b.suara.iter().filter(|x| x.tag == "p").map(|x| x.teks.as_str()).collect::<Vec<_>>().join("\n");
    let mut caption = cerita::baca_caption(&tanya_model(&app, &id, &s, &cerita::prompt_caption(&b.judul, &teks), "log-desk")?)?;
    deskripsi::tambah_tagar(&mut caption, &s);
    masih_ada(&folder)?;
    // dibaca ulang: daftar bisa berubah selagi model bekerja
    let mut daftar = baca_short(&folder)?;
    daftar.iter_mut().find(|c| c["no"] == no).ok_or("Video itu tidak ada di daftar.")?["caption"] = caption.clone();
    tulis_short(&folder, &daftar)?;
    let _ = app.emit("log-desk", "Caption video jadi.");
    Ok(caption)
}

#[tauri::command(async)]
pub fn simpan_caption(app: AppHandle, id: String, no: u64, platform: String, teks: String) -> Result<(), String> {
    if !["youtube", "tiktok"].contains(&platform.as_str()) {
        return Err("Platform tidak dikenal.".into());
    }
    let folder = dir(&app, &id)?;
    let mut daftar = baca_short(&folder)?;
    daftar.iter_mut().find(|c| c["no"] == no).ok_or("Video itu tidak ada di daftar.")?["caption"][platform] = json!(teks);
    tulis_short(&folder, &daftar)
}

#[tauri::command(async)]
pub fn tandai_short(app: AppHandle, id: String, no: u64, platform: String, sudah: bool) -> Result<(), String> {
    if !["youtube", "tiktok"].contains(&platform.as_str()) {
        return Err("Platform tidak dikenal.".into());
    }
    let folder = dir(&app, &id)?;
    let mut daftar = baca_short(&folder)?;
    daftar.iter_mut().find(|c| c["no"] == no).ok_or("Video itu tidak ada di daftar.")?["unggah"][platform] = json!(sudah);
    tulis_short(&folder, &daftar)
}

/// Satu pertanyaan ke model teks: urutan model dari pengaturan proyek, key bergantian.
fn tanya_model(app: &AppHandle, id: &str, s: &Setelan, prompt: &str, kanal: &str) -> Result<String, String> {
    let cfg = baca_cfg(&berkas_cfg(app, id)?)?;
    let kunci = daftar_kunci()?;
    let pilihan = deskripsi::urutan_teks(s);
    let model = if !pilihan.is_empty() {
        pilihan
    } else {
        let mut hasil = Err("API key Gemini belum diisi (tab Suara).".to_string());
        for k in &kunci {
            hasil = deskripsi::model_teks(k);
            if hasil.is_ok() {
                break;
            }
        }
        hasil?.into_iter().take(3).collect()
    };
    let kuota = berkas_bersama(app, id, "kuota_gemini.json", "kuota_gemini.json")?;
    let batal = AtomicBool::new(false);
    let log = |t: String| {
        let _ = app.emit(kanal, t);
    };
    log(format!("Mengirim {} karakter ke model teks, menunggu jawaban...", prompt.len()));
    let mut sesi = Sesi::baru(kunci, model, cfg.nama_kunci, kuota, &batal, &log);
    deskripsi::ringkas(&mut sesi, prompt)
}

fn baca_json<T: serde::de::DeserializeOwned + Default>(p: &Path) -> Result<T, String> {
    match fs::read(p) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{} rusak: {e}", p.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        // jangan dianggap kosong: penyimpanan berikutnya akan menimpa isi lama
        Err(e) => Err(format!("{} tidak terbaca: {e}", p.display())),
    }
}

/// Proyek bisa dihapus selagi model bekerja; menulis hasilnya akan menghidupkan lagi foldernya.
fn masih_ada(folder: &Path) -> Result<(), String> {
    if folder.join("proyek.json").is_file() { Ok(()) } else { Err("Proyek sudah dihapus; hasilnya tidak disimpan.".into()) }
}

/// Folder cerita proyek; nama bab tidak boleh keluar dari folder itu.
fn berkas_cerita(folder: &Path, stem: &str) -> Result<PathBuf, String> {
    proyek::baca_bab(folder, stem)?;
    Ok(folder.join("cerita").join(format!("{stem}.json")))
}

/// Letak prompt di bawah Downloads, mengikuti pola ekstensi: Scriptora/Ch 12/Ch 12 Prompt animasi.txt.
fn letak_prompt(bab: &str) -> PathBuf {
    let aman: String = bab.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { ' ' }).take(80).collect();
    let aman = aman.split_whitespace().collect::<Vec<_>>().join(" ");
    let aman = if aman.is_empty() { "Bab".to_string() } else { aman };
    Path::new("Scriptora").join(&aman).join(format!("{aman} Prompt animasi.txt"))
}

/// Prompt animasi disimpan sebagai txt (untuk dilampirkan).
#[tauri::command(async)]
pub fn ekspor_prompt(app: AppHandle, bab: String, isi: String) -> Result<String, String> {
    let unduhan = app.path().download_dir().map_err(|e| format!("Folder Downloads tidak ditemukan: {e}"))?;
    let letak = letak_prompt(&bab);
    let berkas = unduhan.join(&letak);
    fs::create_dir_all(berkas.parent().unwrap_or(&unduhan)).and_then(|_| fs::write(&berkas, isi))
        .map_err(|e| format!("Prompt tidak bisa disimpan: {e}"))?;
    Ok(letak.file_name().unwrap_or_default().to_string_lossy().into_owned())
}

#[cfg(test)]
mod uji_prompt {
    use std::path::Path;

    #[test]
    fn letak_mengikuti_ekstensi_dan_tidak_keluar_folder() {
        assert_eq!(super::letak_prompt("Ch 20"), Path::new("Scriptora/Ch 20/Ch 20 Prompt animasi.txt"));
        assert_eq!(super::letak_prompt("../.."), Path::new("Scriptora/Bab/Bab Prompt animasi.txt"));
    }
}

/// Aset cerita yang dipakai ulang antar bab: daftar (json) dan folder gambarnya.
fn aset(folder: &Path, jenis: &str) -> Result<(PathBuf, PathBuf), String> {
    let (daftar, gambar) = match jenis {
        "tokoh" => ("tokoh.json", "gambar"),
        "latar" => ("latar.json", "latar"),
        _ => return Err("Jenis aset tidak dikenal.".into()),
    };
    let c = folder.join("cerita");
    Ok((c.join(daftar), c.join(gambar)))
}

/// Nama berkas gambar: hanya huruf dan angka.
fn berkas_gambar(folder: &Path, jenis: &str, nama: &str) -> Result<PathBuf, String> {
    let aman: String = nama.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    Ok(aset(folder, jenis)?.1.join(format!("{aman}.png")))
}

/// Aset yang muncul di satu naskah, dengan ciri dari daftar bersama.
fn aset_bab(folder: &Path, jenis: &str, dipakai: &[Tokoh]) -> Result<Vec<Value>, String> {
    let semua: Vec<Tokoh> = baca_json(&aset(folder, jenis)?.0)?;
    let ada = |t: &&Tokoh| dipakai.iter().any(|x| cerita::cocok(t, &x.nama));
    semua
        .iter()
        .filter(ada)
        .map(|t| {
            let g = berkas_gambar(folder, jenis, &t.nama)?;
            let berkas = g.strip_prefix(folder).unwrap_or(&g).to_string_lossy().replace('\\', "/");
            Ok(json!({ "nama": t.nama, "ciri": t.ciri, "suara": t.suara, "atribut": t.atribut, "alias": t.alias, "gambar": g.is_file(), "berkas": berkas }))
        })
        .collect()
}

/// Nama berkas di folder cerita; yang cocok dengan stem bab berarti ceritanya sudah ada.
#[tauri::command(async)]
pub fn daftar_cerita(app: AppHandle, id: String) -> Result<Vec<String>, String> {
    Ok(fs::read_dir(dir(&app, &id)?.join("cerita")).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".json").map(String::from)).collect())
}

/// (judul, cekpoin) bab tepat sebelum `stem`; `None` bila bab itu belum punya cerita.
fn sebelumnya(folder: &Path, stem: &str) -> Option<(String, String)> {
    let mut bab = proyek::daftar_bab(folder);
    let i = bab.iter().position(|b| b.stem == stem)?.checked_sub(1)?;
    let b = bab.swap_remove(i);
    let p = berkas_cerita(folder, &b.stem).ok().filter(|p| p.is_file())?;
    let isi = cerita::cekpoin(&baca_json::<cerita::Cerita>(&p).ok()?);
    (!isi.is_empty()).then_some((b.judul, isi))
}

#[tauri::command(async)]
pub fn info_cerita(app: AppHandle, id: String, stem: String) -> Result<Value, String> {
    let folder = dir(&app, &id)?;
    let p = berkas_cerita(&folder, &stem)?;
    if !p.is_file() {
        return Ok(json!({ "adegan": null }));
    }
    let mut n: cerita::Cerita = baca_json(&p)?;
    cerita::pakai_nama_utama(&mut n, &baca_json::<Vec<Tokoh>>(&aset(&folder, "tokoh")?.0)?, &baca_json::<Vec<Tokoh>>(&aset(&folder, "latar")?.0)?);
    Ok(json!({ "tokoh": aset_bab(&folder, "tokoh", &n.tokoh)?, "latar": aset_bab(&folder, "latar", &n.latar)?, "gaya": n.gaya, "cekpoin": cerita::cekpoin(&n),
        "sebelumnya": sebelumnya(&folder, &stem).map(|(judul, isi)| json!({ "judul": judul, "cekpoin": isi })), "adegan": n.adegan }))
}

/// Seluruh tokoh proyek, untuk halaman Kamus karakter.
#[tauri::command(async)]
pub fn semua_tokoh(app: AppHandle, id: String) -> Result<Value, String> {
    let folder = dir(&app, &id)?;
    let semua: Vec<Tokoh> = baca_json(&aset(&folder, "tokoh")?.0)?;
    Ok(json!(aset_bab(&folder, "tokoh", &semua)?))
}

#[tauri::command(async)]
pub fn tambah_tokoh(app: AppHandle, id: String, nama: String) -> Result<(), String> {
    let berkas = aset(&dir(&app, &id)?, "tokoh")?.0;
    let mut semua: Vec<Tokoh> = baca_json(&berkas)?;
    if !cerita::tambah_tokoh(&mut semua, &nama) {
        return Err("Nama kosong atau tokoh itu sudah ada.".into());
    }
    fs::create_dir_all(berkas.parent().unwrap()).map_err(|e| e.to_string())?;
    simpan(&berkas, &serde_json::to_vec_pretty(&semua).map_err(|e| e.to_string())?)
}

#[tauri::command(async)]
pub fn semua_latar(app: AppHandle, id: String) -> Result<Value, String> {
    let folder = dir(&app, &id)?;
    let semua: Vec<Tokoh> = baca_json(&aset(&folder, "latar")?.0)?;
    Ok(json!(aset_bab(&folder, "latar", &semua)?))
}

/// Sebelum hapus atau gabung yang pertama, daftar aslinya disalin sekali.
fn cadangkan(berkas: &Path) -> Result<(), String> {
    let salinan = berkas.with_extension("sebelum-rapikan.bak");
    if !salinan.exists() {
        fs::copy(berkas, salinan).map_err(|e| format!("Cadangan kamus gagal, tidak ada yang diubah: {e}"))?;
    }
    Ok(())
}

/// Hanya keluar dari kamus; gambar dan naskah bab dibiarkan.
#[tauri::command(async)]
pub fn hapus_aset(app: AppHandle, id: String, jenis: String, nama: String) -> Result<(), String> {
    let berkas = aset(&dir(&app, &id)?, &jenis)?.0;
    let mut semua: Vec<Tokoh> = baca_json(&berkas)?;
    cadangkan(&berkas)?;
    semua.retain(|t| t.nama != nama);
    simpan(&berkas, &serde_json::to_vec_pretty(&semua).map_err(|e| e.to_string())?)
}

#[tauri::command(async)]
pub fn gabung_aset(app: AppHandle, id: String, jenis: String, dari: String, ke: String) -> Result<(), String> {
    let folder = dir(&app, &id)?;
    let berkas = aset(&folder, &jenis)?.0;
    let mut semua: Vec<Tokoh> = baca_json(&berkas)?;
    cadangkan(&berkas)?;
    if !cerita::satukan(&mut semua, &dari, &ke) {
        return Err("Entri asal atau tujuan tidak ada.".into());
    }
    // gambar acuan ikut kalau tujuan belum punya
    let (lama, baru) = (berkas_gambar(&folder, &jenis, &dari)?, berkas_gambar(&folder, &jenis, &ke)?);
    if lama.is_file() && !baru.exists() {
        fs::copy(lama, baru).map_err(|e| e.to_string())?;
    }
    simpan(&berkas, &serde_json::to_vec_pretty(&semua).map_err(|e| e.to_string())?)
}

#[tauri::command(async)]
pub fn buat_cerita(app: AppHandle, id: String, stem: String, model: Vec<String>) -> Result<Value, String> {
    let folder = dir(&app, &id)?;
    let tujuan = berkas_cerita(&folder, &stem)?;
    let mut s = setelan(&folder, &proyek::info(&folder)?);
    if !model.is_empty() {
        s.desk_urutan = model;
    }
    let b = proyek::baca_bab(&folder, &stem)?;
    let teks = b.suara.iter().filter(|x| x.tag == "p").map(|x| x.teks.as_str()).collect::<Vec<_>>().join("\n");
    if teks.is_empty() {
        return Err("Bab ini tidak punya teks.".into());
    }
    let (tokoh, latar) = (aset(&folder, "tokoh")?.0, aset(&folder, "latar")?.0);
    let lalu = sebelumnya(&folder, &stem);
    let prompt = cerita::susun_prompt(&b.judul, &teks, &baca_json::<Vec<Tokoh>>(&tokoh)?, &baca_json::<Vec<Tokoh>>(&latar)?, lalu.as_ref().map_or("", |x| x.1.as_str()));
    let catat = |t: String| {
        let _ = app.emit("log-cerita", t);
    };
    catat(format!("{}: {} kata dibaca, {} tokoh dan {} latar tersimpan ikut dikirim.", b.judul, teks.split_whitespace().count(), baca_json::<Vec<Tokoh>>(&tokoh)?.len(), baca_json::<Vec<Tokoh>>(&latar)?.len()));
    catat(match &lalu {
        Some((judul, _)) => format!("Cekpoin {judul} ikut dikirim: cerita menyambung dari sana."),
        None => "Bab sebelumnya belum punya cerita: dibuat tanpa cekpoin.".into(),
    });
    let naskah = cerita::baca(&tanya_model(&app, &id, &s, &prompt, "log-cerita")?)?;
    catat(format!("Jawaban diterima: {} adegan, {} tokoh, {} latar. Menyimpan...", naskah.adegan.len(), naskah.tokoh.len(), naskah.latar.len()));
    masih_ada(&folder)?;
    // dibaca ulang: ciri bisa disunting selagi model bekerja
    for (berkas, baru) in [(tokoh, &naskah.tokoh), (latar, &naskah.latar)] {
        let mut semua: Vec<Tokoh> = baca_json(&berkas)?;
        cerita::gabung(&mut semua, baru);
        simpan(&berkas, &serde_json::to_vec_pretty(&semua).map_err(|e| e.to_string())?)?;
    }
    simpan(&tujuan, &serde_json::to_vec_pretty(&naskah).map_err(|e| e.to_string())?)?;
    info_cerita(app, id, stem)
}

#[tauri::command(async)]
pub fn simpan_aset(app: AppHandle, id: String, jenis: String, nama: String, ciri: String, suara: String, atribut: String) -> Result<(), String> {
    let berkas = aset(&dir(&app, &id)?, &jenis)?.0;
    let mut semua: Vec<Tokoh> = baca_json(&berkas)?;
    let t = semua.iter_mut().find(|t| t.nama == nama).ok_or("Aset itu tidak ada.")?;
    (t.ciri, t.suara, t.atribut) = (ciri, suara, atribut);
    simpan(&berkas, &serde_json::to_vec_pretty(&semua).map_err(|e| e.to_string())?)
}

#[tauri::command(async)]
pub fn tambah_kamus(app: AppHandle, id: String, teks: String) -> Result<usize, String> {
    let berkas = aset(&dir(&app, &id)?, "tokoh")?.0;
    let mut semua: Vec<Tokoh> = baca_json(&berkas)?;
    let Some(n) = cerita::tambah_kamus(&mut semua, &teks) else {
        return Err("Tidak ada JSON kamus yang bisa dibaca. Salin blok JSON {\"kamus\": ...} dari jawaban Claude.".into());
    };
    fs::create_dir_all(berkas.parent().unwrap()).map_err(|e| e.to_string())?;
    simpan(&berkas, &serde_json::to_vec_pretty(&semua).map_err(|e| e.to_string())?)?;
    Ok(n)
}

#[tauri::command(async)]
pub fn pilih_gambar_aset(app: AppHandle, id: String, jenis: String, nama: String) -> Result<bool, String> {
    let tujuan = berkas_gambar(&dir(&app, &id)?, &jenis, &nama)?;
    fs::create_dir_all(tujuan.parent().unwrap()).map_err(|e| e.to_string())?;
    ganti_gambar(&app, &tujuan, false)
}

#[tauri::command(async)]
pub fn gambar_aset(app: AppHandle, id: String, jenis: String, nama: String) -> Result<Response, String> {
    fs::read(berkas_gambar(&dir(&app, &id)?, &jenis, &nama)?).map(Response::new).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn buat_deskripsi(app: AppHandle, id: String, no: u64) -> Result<String, String> {
    let folder = dir(&app, &id)?;
    let info = proyek::info(&folder)?;
    let s = setelan(&folder, &info);
    let catatan = baca_catatan(&folder)?;
    let c = catatan.iter().find(|c| c["no"] == no).ok_or("Video itu tidak ada di daftar.")?;
    let mut isi = Vec::new();
    for stem in c["bab"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        let b = proyek::baca_bab(&folder, stem)?;
        let teks = b.suara.iter().filter(|x| x.tag == "p").map(|x| x.teks.as_str()).collect::<Vec<_>>().join("\n");
        if !teks.is_empty() {
            isi.push((b.judul, teks));
        }
    }
    if isi.is_empty() {
        return Err("Bab di video ini tidak punya teks.".into());
    }
    let desk = deskripsi::susun(&tanya_model(&app, &id, &s, &deskripsi::susun_prompt(&isi), "log-desk")?, &s);
    simpan_desk(app.clone(), id, no, desk.clone(), None)?;
    let _ = app.emit("log-desk", "Deskripsi video jadi.");
    Ok(desk)
}

#[tauri::command(async)]
pub fn model_teks() -> Result<Vec<String>, String> {
    let mut hasil = Ok(Vec::new());
    for k in daftar_kunci()? {
        hasil = deskripsi::semua_model_teks(&k);
        if hasil.is_ok() {
            break;
        }
    }
    hasil
}

#[tauri::command(async)]
pub fn hapus_blok(app: AppHandle, id: String, stem: String, nomor: usize, teks: Option<String>) -> Result<(), String> {
    proyek::hapus_blok(&dir(&app, &id)?, &stem, nomor, teks)
}

#[tauri::command(async)]
pub fn impor_epub(app: AppHandle) -> Result<Option<String>, String> {
    let Some(f) = app.dialog().file().add_filter("EPUB", &["epub"]).blocking_pick_file() else { return Ok(None) };
    let akar = akar(&app)?;
    fs::create_dir_all(&akar).map_err(|e| e.to_string())?;
    epub::impor(&f.into_path().map_err(|e| e.to_string())?, &akar).map(Some)
}

#[tauri::command(async)]
pub fn buka_video(app: AppHandle, id: String) -> Result<(), String> {
    let p = dir(&app, &id)?.join("video");
    fs::create_dir_all(&p).map_err(|e| e.to_string())?;
    app.opener().open_path(p.to_string_lossy(), None::<&str>).map_err(|e| format!("Tidak bisa membuka folder: {e}"))
}

/// Pasang ulang Whisper dengan Vulkan (GPU). Rilis PyPI tidak membawa sumber Vulkan, jadi dikompilasi dari GitHub.
/// pip baru mengganti paket lama setelah kompilasi berhasil; kalau hasilnya tidak bisa dimuat, kembali ke CPU.
// cukup lihat berkasnya, tanpa memuat Whisper
const CEK_GPU: &str = "
import importlib.util, pathlib
p = pathlib.Path(importlib.util.find_spec('_pywhispercpp').origin)
ada = any(p.parent.glob('*ggml*vulkan*')) or any(p.parent.glob('pywhispercpp.libs/*ggml*vulkan*'))
print(int(ada or b'ggml_vulkan' in p.read_bytes()))
";

#[tauri::command(async)]
pub fn cek_gpu() -> bool {
    let Some(py) = suara::python() else { return false };
    suara::perintah(&py).args(["-c", CEK_GPU]).output().is_ok_and(|o| o.stdout.starts_with(b"1"))
}

#[tauri::command(async)]
pub fn pasang_gpu(app: AppHandle, tugas: State<TugasVideo>) -> Result<String, String> {
    let py = suara::python().ok_or("Python belum terpasang.")?;
    let sdk = std::env::var("VULKAN_SDK").ok().filter(|p| Path::new(p).is_dir()).or_else(|| {
        let mut ada: Vec<PathBuf> = fs::read_dir("C:\\VulkanSDK").ok()?.flatten().map(|e| e.path()).collect();
        ada.sort();
        Some(ada.pop()?.to_string_lossy().into_owned())
    });
    let sdk = sdk.ok_or("Vulkan SDK belum ditemukan. Jalankan: winget install KhronosGroup.VulkanSDK, lalu buka ulang aplikasi.")?;
    if tugas.0.swap(true, Ordering::SeqCst) {
        return Err("Tunggu pembuatan video selesai dulu.".into());
    }
    let log = |t: &str| {
        let _ = app.emit("log-video", t);
    };
    let catatan = akar(&app).ok().map(|a| a.join(".kerja/gpu.log"));
    let catatan = catatan.as_deref();
    let hasil = (|| {
        let pip = ["-m", "pip", "install", "--force-reinstall", "--no-cache-dir", "--no-deps"];
        let mut kompilasi = suara::perintah(&py);
        kompilasi.args(pip).arg("git+https://github.com/absadiki/pywhispercpp@v1.5.3").env("GGML_VULKAN", "1").env("VULKAN_SDK", &sdk);
        // jalur pendek: kompilasi shader Vulkan melewati batas 260 karakter Windows (galat FTK1011)
        if cfg!(windows) && fs::create_dir_all("C:\\t").is_ok() {
            kompilasi.env("TEMP", "C:\\t").env("TMP", "C:\\t");
            // sisa percobaan lama harus dibuang, CMake menolak memakai ulang folder dari sumber lain
            let _ = fs::remove_dir_all("C:\\t\\sb");
            fs::write("C:\\t\\sb.cfg", "[build_ext]\nbuild_temp=C:\\t\\sb\n").map_err(|e| format!("Tidak bisa menulis C:\\t\\sb.cfg: {e}"))?;
            kompilasi.env("DIST_EXTRA_CONFIG", "C:\\t\\sb.cfg");
        }
        log("Mengompilasi Whisper dengan GPU (Vulkan). Bisa 5-15 menit, jangan tutup aplikasi.");
        jalankan_berlog(kompilasi, &log, catatan).inspect_err(|_| {
            if let Some(b) = catatan {
                log(&format!("Log lengkap: {}", b.display()));
            }
        })?;
        let mut cek = suara::perintah(&py);
        cek.args(["-c", "from pywhispercpp.model import Model"]);
        if let Err(e) = jalankan_berlog(cek, &log, catatan) {
            log("Hasil kompilasi tidak bisa dimuat, mengembalikan versi CPU...");
            let mut cpu = suara::perintah(&py);
            cpu.args(pip).args(["--only-binary", ":all:", "pywhispercpp==1.5.3"]);
            jalankan_berlog(cpu, &log, None)?;
            return Err(e);
        }
        Ok("Whisper GPU terpasang. Berlaku mulai video berikutnya.".to_string())
    })();
    tugas.0.store(false, Ordering::SeqCst);
    log(match &hasil {
        Ok(t) => t,
        Err(e) => e,
    });
    hasil
}

fn jalankan_berlog(mut p: std::process::Command, log: &dyn Fn(&str), lengkap: Option<&Path>) -> Result<(), String> {
    let mut anak = p.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("Python tidak bisa dijalankan: {e}"))?;
    let galat = anak.stderr.take().unwrap();
    let galat = std::thread::spawn(move || BufReader::new(galat).split(b'\n').map_while(Result::ok)
        .map(|l| String::from_utf8_lossy(&l).trim_end().to_string()).collect::<Vec<_>>());
    for l in BufReader::new(anak.stdout.take().unwrap()).split(b'\n').map_while(Result::ok) {
        log(String::from_utf8_lossy(&l).trim_end());
    }
    let status = anak.wait().map_err(|e| e.to_string())?;
    let galat = galat.join().unwrap_or_default();
    if status.success() {
        return Ok(());
    }
    if let Some(b) = lengkap {
        let _ = fs::write(b, galat.join("\n"));
    }
    for l in baris_penting(&galat) {
        log(l);
    }
    Err("Gagal. Rinciannya ada di Log, tab Video.".into())
}

// galat kompiler muncul jauh di atas traceback, jadi ujungnya saja tidak cukup
fn baris_penting(galat: &[String]) -> Vec<&String> {
    let ujung = galat.len().saturating_sub(40);
    let atas = galat[..ujung].iter().filter(|l| {
        let l = l.to_lowercase();
        [": error", ": fatal error", "cmake error", "error:"].iter().any(|k| l.contains(k))
    });
    atas.take(30).chain(&galat[ujung..]).collect()
}

#[cfg(test)]
#[test]
fn short_dipindah_dan_berkas_rusak_tidak_ditimpa() {
    let t = tempfile::tempdir().unwrap();
    let (folder, asal) = (t.path().join("p"), t.path().join("a.mp4"));
    fs::create_dir_all(&folder).unwrap();
    fs::write(&asal, "video").unwrap();
    pindahkan_short(&folder, &asal, "ch001".into(), "Bab".into()).unwrap();
    let c = &baca_short(&folder).unwrap()[0];
    assert!(!asal.exists() && fs::read_to_string(berkas_video_short(&folder, c)).unwrap() == "video");
    assert!(pindahkan_short(&folder, &berkas_video_short(&folder, c), "ch001".into(), "Bab".into()).is_err());
    // daftar tidak terbaca: galat, dan video asli tetap di tempatnya
    let daftar = folder_short(&folder).join("short.json");
    fs::remove_file(&daftar).unwrap();
    fs::create_dir(&daftar).unwrap();
    fs::write(&asal, "video").unwrap();
    assert!(pindahkan_short(&folder, &asal, "ch001".into(), "Bab".into()).is_err() && asal.is_file());
    assert!(masih_ada(&folder).is_err());
}

#[cfg(test)]
#[test]
fn nama_video_dari_judul_bab() {
    assert_eq!(nama_short("Chapter 21 - An Old Friend: Part 2?"), "Ch 21 An Old Friend Part 2");
    assert_eq!(nama_short("Chapter 7"), "Ch 7");
    assert_eq!(nama_short("Pengantar..."), "Pengantar");
}

#[cfg(test)]
#[test]
fn zip_dihapus_hanya_kalau_video_tersimpan() {
    let t = tempfile::tempdir().unwrap();
    let (folder, video, zip) = (t.path().join("p"), t.path().join("a.mp4"), t.path().join("a.zip"));
    fs::create_dir_all(&folder).unwrap();
    fs::write(&zip, "z").unwrap();
    assert!(selesai_render(&folder, &video, &zip, "ch001".into(), "Bab".into(), None).is_err() && zip.is_file());
    fs::write(&video, "v").unwrap();
    selesai_render(&folder, &video, &zip, "ch001".into(), "Bab".into(), None).unwrap();
    assert!(!zip.exists() && baca_short(&folder).unwrap().len() == 1);
    // mengganti: entri yang sama, video lama tertimpa
    let c = baca_short(&folder).unwrap()[0].clone();
    let p = berkas_video_short(&folder, &c);
    assert!(ganti_berkas(&folder, 1, &video).is_err() && fs::read_to_string(&p).unwrap() == "v");
    fs::write(&video, "baru").unwrap();
    ganti_berkas(&folder, 1, &video).unwrap();
    assert!(!video.exists() && baca_short(&folder).unwrap() == vec![c.clone()]);
    assert!(fs::read_to_string(&p).unwrap() == "baru" && fs::read_dir(p.parent().unwrap()).unwrap().count() == 1);
    // sudah diunggah ke salah satu platform: terkunci
    let mut terunggah = c;
    terunggah["unggah"] = json!({ "tiktok": true });
    tulis_short(&folder, &[terunggah]).unwrap();
    fs::write(&video, "x").unwrap();
    assert!(ganti_berkas(&folder, 1, &video).is_err() && fs::read_to_string(&p).unwrap() == "baru");
}

#[cfg(test)]
#[test]
fn galat_kompiler_tidak_terpotong() {
    let mut g = vec!["x.cpp(3): error C2065: a".to_string()];
    g.extend((0..100).map(|i| format!("baris {i}")));
    let p = baris_penting(&g);
    assert_eq!((p.len(), p[0].as_str(), p[40].as_str()), (41, "x.cpp(3): error C2065: a", "baris 99"));
}
