//! Satu proyek = satu folder dengan susunan yang sama dengan aplikasi lama (hasil/, epub_en/, audio/),
//! sehingga data lama cukup disalin tanpa diubah bentuknya.
use crate::teks::{self, daftar_isi};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Info {
    pub nama: String,
    pub penulis: String,
    pub awalan: String,
    #[serde(default)]
    pub tampilan: Tampilan,
    /// None = belum pernah diubah; bawaannya dari aplikasi lama.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deskripsi: Option<crate::deskripsi::Setelan>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Tampilan {
    pub latar: String,
    pub tinta: String,
    pub redup: String,
    /// Berkas fon di folder Fonts Windows; kosong = Georgia.
    pub fon: String,
    /// Nama di bawah tiap halaman, di samping maskot.
    pub nama_tanda: String,
    /// Nama berkas gambar latar di folder proyek; kosong = warna polos.
    pub latar_gambar: String,
    pub detik_gambar: f64,
}

impl Default for Tampilan {
    fn default() -> Self {
        Self { latar: "#f6f3ec".into(), tinta: "#2b302d".into(), redup: "#7a7f78".into(), fon: String::new(),
               nama_tanda: String::new(), latar_gambar: String::new(), detik_gambar: 3.0 }
    }
}

#[derive(Serialize)]
pub struct Ringkas {
    pub id: String,
    pub info: Info,
    pub audio: usize,
    pub video: usize,
    pub maskot: bool,
}

#[derive(Serialize)]
pub struct BarisBab {
    pub stem: String,
    pub judul: String,
    pub vol: String,
    pub status: &'static str,
    pub video: Vec<u64>,
    /// Pembuat MP3-nya: "gemini:Charon", "id-ID-ArdiNeural", atau hanya "gemini:"/"edge" bila tidak tercatat.
    pub suara: String,
}

pub fn catatan_suara(dir: &Path) -> HashMap<String, String> {
    fs::read(dir.join("audio/suara_mp3.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

// MP3 dari sebelum ada catatan: Gemini disimpan 64 kbps, edge-tts 48 kbps
fn tebak_suara(mp3: &Path) -> String {
    let mut k = [0u8; 3];
    let dibaca = fs::File::open(mp3).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut k));
    match (dibaca.is_ok() && k[0] == 0xff && k[1] & 0xfe == 0xf2, k[2] >> 4) {
        (true, 8) => "gemini:".into(),
        (true, 6) => "edge".into(),
        _ => String::new(),
    }
}

#[derive(Deserialize)]
struct CatatVideo {
    no: u64,
    file: String,
    bab: Vec<String>,
}

fn galat<'a, E: std::fmt::Display>(konteks: &'static str, p: &'a Path) -> impl FnOnce(E) -> String + 'a {
    move |e| format!("{konteks} {}: {e}", p.display())
}

/// Nama folder proyek dan nama berkas bab tidak boleh keluar dari folder induknya.
pub fn aman(nama: &str) -> Result<&str, String> {
    if !nama.is_empty() && nama.chars().all(|c| c.is_alphanumeric() || " -_".contains(c)) {
        Ok(nama)
    } else {
        Err(format!("Nama tidak sah: {nama}"))
    }
}

pub fn folder(akar: &Path, id: &str) -> Result<PathBuf, String> {
    Ok(akar.join(aman(id)?))
}

fn berisi(p: &Path) -> bool {
    p.metadata().is_ok_and(|m| m.len() > 0)
}

/// Folder satu video di dalam `video/`: `Volume 1/<nama video>`.
pub fn folder_video(nama: &str) -> PathBuf {
    let stem = nama.strip_suffix(".mp4").unwrap_or(nama);
    let volume = stem.split(" - ").next().filter(|v| v.starts_with("Volume ")).unwrap_or("");
    Path::new(volume).join(stem)
}

/// Pindahkan susunan lama (`audio/video`, semua berkas campur) ke `video/`, satu folder per video.
/// Tidak pernah menimpa; kalau satu berkas gagal dipindah, semuanya dikembalikan.
pub fn rapikan_video(dir: &Path) -> Result<(), String> {
    static KUNCI: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _kunci = KUNCI.lock().unwrap_or_else(|e| e.into_inner());
    let (lama, baru) = (dir.join("audio/video"), dir.join("video"));
    if !lama.is_dir() {
        return Ok(());
    }
    let baca = |p: PathBuf| -> Result<Vec<serde_json::Value>, String> {
        match fs::read(&p) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{} rusak: {e}", p.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(format!("{} tidak terbaca: {e}", p.display())),
        }
    };
    let catatan_lama = lama.join("daftar_video.json");
    let ada_catatan = catatan_lama.is_file();
    let (dari, mut catatan) = (baca(catatan_lama.clone())?, baca(baru.join("daftar_video.json"))?);

    let mut pindah = Vec::new();
    for e in fs::read_dir(&lama).map_err(|e| format!("Folder video tidak terbaca: {e}"))?.flatten() {
        let nama = e.file_name().to_string_lossy().into_owned();
        // sisa folder kerja dibiarkan; catatan digabung di bawah
        if nama.starts_with("_kerja") || nama.starts_with("daftar_video.json") {
            continue;
        }
        let gambar = nama.strip_suffix(" - thumbnail.jpg").or_else(|| nama.strip_suffix(" - thumbnail 16x9.jpg"));
        let ke = if nama == "short" {
            baru.join("Short")
        } else if let Some(stem) = gambar.or_else(|| nama.strip_suffix(".mp4")) {
            baru.join(folder_video(stem)).join(&nama)
        } else {
            baru.join(&nama)
        };
        if nama == "_cache" && ke.exists() {
            continue;
        }
        pindah.push((e.path(), ke));
    }

    let mut sudah: Vec<(PathBuf, PathBuf)> = Vec::new();
    let hasil = (|| -> Result<(), String> {
        for (asal, ke) in pindah {
            if ke.exists() {
                return Err(format!("sudah ada: {}", ke.display()));
            }
            fs::create_dir_all(ke.parent().unwrap()).and_then(|()| fs::rename(&asal, &ke)).map_err(|e| format!("{}: {e}", asal.display()))?;
            sudah.push((asal, ke));
        }
        if !ada_catatan {
            return Ok(());
        }
        for mut c in dari {
            // dihitung dari namanya, jadi pemindahan yang sempat terputus tetap tersambung lagi
            if let Some(nama) = c["file"].as_str().filter(|f| !f.contains('/')).map(String::from) {
                let jalur = folder_video(&nama).join(&nama);
                c["file"] = jalur.components().map(|k| k.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/").into();
            }
            if catatan.iter().any(|x| x["file"] == c["file"]) {
                continue;
            }
            if catatan.iter().any(|x| x["no"] == c["no"]) {
                c["no"] = (catatan.iter().filter_map(|x| x["no"].as_u64()).max().unwrap_or(0) + 1).into();
            }
            catatan.push(c);
        }
        fs::create_dir_all(&baru).map_err(|e| e.to_string())?;
        let tmp = baru.join("daftar_video.json.tmp");
        fs::write(&tmp, serde_json::to_vec(&catatan).map_err(|e| e.to_string())?)
            .and_then(|()| fs::rename(&tmp, baru.join("daftar_video.json")))
            .map_err(|e| format!("catatan video: {e}"))
    })();
    if let Err(e) = hasil {
        for (asal, ke) in sudah.into_iter().rev() {
            let _ = fs::rename(ke, asal);
        }
        return Err(format!("Folder video belum bisa dirapikan ({e}). Tutup pemutar video, lalu buka lagi Daftar video."));
    }
    let _ = fs::remove_file(catatan_lama);
    let _ = fs::remove_dir(lama);
    Ok(())
}

/// Jalur video short di dalam `video/Short/`: `Volume 1/<nama video>/<nama video>.mp4`.
pub fn jalur_short(dir: &Path, stem: &str, file: &str) -> String {
    let vol = daftar_bab(dir).into_iter().find(|b| b.stem == stem).map(|b| b.vol).unwrap_or_default();
    let vol = vol.split(':').next().unwrap_or("").trim();
    let nama = file.strip_suffix(".mp4").unwrap_or(file);
    let jalur = format!("{nama}/{file}");
    if vol.starts_with("Volume ") { format!("{}/{jalur}", vol.replace(['/', '\\'], " ")) } else { jalur }
}

/// Short yang masih menumpuk di `video/Short/` dipindah ke folder masing-masing. Tidak pernah menimpa.
pub fn rapikan_short(dir: &Path) -> Result<(), String> {
    static KUNCI: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _kunci = KUNCI.lock().unwrap_or_else(|e| e.into_inner());
    let folder = dir.join("video/Short");
    let berkas = folder.join("short.json");
    let Ok(isi) = fs::read(&berkas) else { return Ok(()) };
    let mut daftar: Vec<serde_json::Value> = serde_json::from_slice(&isi).map_err(|e| format!("{} rusak: {e}", berkas.display()))?;
    let (mut pindah, mut berubah) = (Vec::new(), false);
    for c in &mut daftar {
        let Some(file) = c["file"].as_str().filter(|f| !f.contains('/')).map(String::from) else { continue };
        let jalur = jalur_short(dir, c["stem"].as_str().unwrap_or_default(), &file);
        let (asal, ke) = (folder.join(&file), folder.join(&jalur));
        if asal.is_file() && !ke.exists() {
            if fs::create_dir_all(ke.parent().unwrap()).and_then(|()| fs::rename(&asal, &ke)).is_err() {
                continue; // sedang dipakai: dicoba lagi lain kali
            }
            pindah.push((asal, ke));
        } else if asal.exists() || !ke.is_file() {
            continue;
        }
        c["file"] = jalur.into();
        berubah = true;
    }
    if !berubah {
        return Ok(());
    }
    let tmp = folder.join("short.json.tmp");
    let tulis = serde_json::to_vec_pretty(&daftar).map_err(std::io::Error::from)
        .and_then(|b| fs::write(&tmp, b))
        .and_then(|()| fs::rename(&tmp, &berkas));
    tulis.map_err(|e| {
        for (asal, ke) in pindah {
            let _ = fs::rename(ke, asal);
        }
        format!("Daftar short tidak bisa disimpan: {e}")
    })
}

fn catatan_video(dir: &Path) -> Vec<CatatVideo> {
    let v = dir.join("video");
    let isi: Vec<CatatVideo> = fs::read(v.join("daftar_video.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let mut ada: Vec<CatatVideo> = isi.into_iter().filter(|c| !c.bab.is_empty() && v.join(&c.file).is_file()).collect();
    // nomor tampilan selalu 1..n; `no` di berkas tetap, sebagai pengenal
    ada.sort_by_key(|c| c.no);
    for (i, c) in ada.iter_mut().enumerate() {
        c.no = i as u64 + 1;
    }
    ada
}

fn stems(dir: &Path) -> Vec<String> {
    let mut out: Vec<(u64, String)> = fs::read_dir(dir.join("hasil"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let nama = e.file_name().to_string_lossy().to_lowercase();
            let n = nama.strip_prefix("ch")?.strip_suffix(".xhtml")?.parse().ok()?;
            Some((n, e.path().file_stem()?.to_string_lossy().into_owned()))
        })
        .collect();
    out.sort();
    out.into_iter().map(|x| x.1).collect()
}

/// Identitas global; proyek mengikutinya kecuali diisi sendiri.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Profil {
    pub nama_pena: String,
}

/// Pertama kali: diambil dari proyek yang sudah punya maskot, supaya identitas lama langsung terpakai.
pub fn profil(akar: &Path) -> Profil {
    if let Ok(b) = fs::read(akar.join("profil.json")) {
        return serde_json::from_slice(&b).unwrap_or_default();
    }
    let Some(r) = daftar(akar).into_iter().find(|r| akar.join(&r.id).join("maskot.png").is_file()) else { return Profil::default() };
    let tujuan = akar.join("maskot.png");
    if !tujuan.exists() {
        let _ = fs::copy(akar.join(&r.id).join("maskot.png"), tujuan);
    }
    let nama_pena = info(&akar.join(&r.id)).map(|i| i.tampilan.nama_tanda).unwrap_or_default();
    let p = Profil { nama_pena };
    let _ = simpan_profil(akar, &p);
    p
}

pub fn simpan_profil(akar: &Path, p: &Profil) -> Result<(), String> {
    let f = akar.join("profil.json");
    fs::create_dir_all(akar)
        .and_then(|()| fs::write(&f, serde_json::to_vec_pretty(p)?))
        .map_err(galat("Gagal menyimpan", &f))
}

/// Maskot proyek bila ada, selain itu maskot profil.
pub fn maskot(akar: &Path, dir: &Path) -> PathBuf {
    let khusus = dir.join("maskot.png");
    if khusus.is_file() { khusus } else { akar.join("maskot.png") }
}

/// Folder proyek beserta sisa hapusan lamanya.
fn folder_proyek(akar: &Path, id: &str) -> Result<Vec<PathBuf>, String> {
    let mut out = vec![folder(akar, id)?];
    let awal = format!("{id}.terhapus-");
    out.extend(fs::read_dir(akar).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(&awal)).map(|e| e.path()));
    Ok(out)
}

fn besar(p: &Path) -> u64 {
    let Ok(isi) = fs::read_dir(p) else { return 0 };
    isi.flatten().map(|e| match e.metadata() {
        Ok(m) if m.is_dir() => besar(&e.path()),
        Ok(m) => m.len(),
        Err(_) => 0,
    }).sum()
}

pub fn ukuran(akar: &Path, id: &str) -> Result<u64, String> {
    Ok(folder_proyek(akar, id)?.iter().map(|p| besar(p)).sum())
}

/// Permanen. Diganti nama dulu: bila ada berkas yang terkunci, gagal sebelum apa pun terbuang.
pub fn hapus(akar: &Path, id: &str) -> Result<(), String> {
    let asal = folder(akar, id)?;
    let ke = akar.join(format!("{id}.terhapus-kini"));
    fs::rename(&asal, &ke).map_err(galat("Gagal menghapus (tutup berkas proyek yang sedang terbuka)", &asal))?;
    for p in folder_proyek(akar, id)?.into_iter().skip(1) {
        fs::remove_dir_all(&p).map_err(galat("Sebagian berkas tidak bisa dihapus, hapus manual", &p))?;
    }
    Ok(())
}

pub fn info(dir: &Path) -> Result<Info, String> {
    let p = dir.join("proyek.json");
    let i: Info = serde_json::from_slice(&fs::read(&p).map_err(galat("Gagal membaca", &p))?).map_err(galat("Rusak", &p))?;
    Ok(i)
}

pub fn simpan_info(dir: &Path, i: &Info) -> Result<(), String> {
    let (p, tmp) = (dir.join("proyek.json"), dir.join("proyek.json.tmp"));
    fs::write(&tmp, serde_json::to_vec_pretty(i).map_err(|e| e.to_string())?)
        .and_then(|()| fs::rename(&tmp, &p))
        .map_err(galat("Gagal menyimpan", &p))
}

/// Hapus satu paragraf dari tampilan, suara, dan video; `teks` = None memulihkan semua di bab itu.
/// Berkas asli di hasil/ tidak diubah.
pub fn hapus_blok(dir: &Path, stem: &str, nomor: usize, teks: Option<String>) -> Result<(), String> {
    let stem = aman(stem)?;
    let p = dir.join("audio/teks_dihapus.json");
    let mut isi: HashMap<String, Vec<(usize, String)>> = match fs::read(&p) {
        Ok(b) => serde_json::from_slice(&b).map_err(galat("Catatan hapus rusak", &p))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => HashMap::new(),
        Err(e) => return Err(format!("Catatan hapus tidak terbaca: {e}")),
    };
    match teks {
        Some(t) => isi.entry(stem.into()).or_default().push((nomor, t)),
        None => {
            if isi.remove(stem).is_none() {
                return Ok(());
            }
        }
    }
    // MP3 lama masih membacakan teks sebelumnya: disisihkan (bukan dihapus) supaya dibuat ulang
    let mp3 = dir.join(format!("audio/mp3/{stem}.mp3"));
    if mp3.is_file() {
        fs::rename(&mp3, mp3.with_extension("mp3.lama")).map_err(galat("Gagal menyisihkan MP3 lama", &mp3))?;
    }
    let tmp = p.with_extension("json.tmp");
    fs::create_dir_all(p.parent().unwrap())
        .and_then(|()| fs::write(&tmp, serde_json::to_vec(&isi).unwrap()))
        .and_then(|()| fs::rename(&tmp, &p))
        .map_err(galat("Gagal menyimpan", &p))
}

pub fn daftar(akar: &Path) -> Vec<Ringkas> {
    let mut out: Vec<Ringkas> = fs::read_dir(akar)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            aman(&id).ok()?; // folder sementara dan cadangan memakai titik, jadi terlewat
            let dir = e.path();
            let info: Info = serde_json::from_slice(&fs::read(dir.join("proyek.json")).ok()?).ok()?;
            let _ = rapikan_video(&dir); // galatnya ditampilkan di Daftar video
            let _ = rapikan_short(&dir);
            let audio = fs::read_dir(dir.join("audio/mp3"))
                .into_iter()
                .flatten()
                .flatten()
                .filter(|f| f.path().extension().is_some_and(|x| x == "mp3") && berisi(&f.path()))
                .count();
            Some(Ringkas { id, info, audio, video: catatan_video(&dir).len(), maskot: dir.join("sampul.png").is_file() || maskot(akar, &dir).is_file() })
        })
        .collect();
    out.sort_by(|a, b| a.info.nama.cmp(&b.info.nama));
    out
}

pub fn daftar_bab(dir: &Path) -> Vec<BarisBab> {
    let isi = daftar_isi(&dir.join("epub_en/EPUB/nav.xhtml"));
    let mut video: HashMap<String, Vec<u64>> = HashMap::new();
    for c in catatan_video(dir) {
        for s in &c.bab {
            video.entry(s.clone()).or_default().push(c.no);
        }
    }
    let mut suara = catatan_suara(dir);
    let (mut kini, mut out) = (String::new(), Vec::new());
    for stem in stems(dir) {
        if let Some(v) = isi.volume.get(&stem) {
            kini = v.clone(); // berkas di luar daftar isi ikut volume sebelumnya
        }
        if !kini.is_empty() && isi.judul.get(&stem) == Some(&kini) {
            continue; // halaman sampul volume
        }
        let judul = isi.judul.get(&stem).cloned().unwrap_or_else(|| {
            teks::ekstrak(&dir.join("hasil").join(format!("{stem}.xhtml")), None, &[]).map(|b| b.judul).unwrap_or_else(|_| stem.clone())
        });
        let status = if berisi(&dir.join(format!("audio/mp3/{stem}.mp3"))) {
            "mp3"
        } else if berisi(&dir.join(format!("audio/teks/{stem}.txt"))) {
            "teks"
        } else {
            "belum"
        };
        let suara = if status == "mp3" {
            suara.remove(&stem).unwrap_or_else(|| tebak_suara(&dir.join(format!("audio/mp3/{stem}.mp3"))))
        } else {
            String::new()
        };
        out.push(BarisBab { suara, video: video.remove(&stem).unwrap_or_default(), judul, vol: kini.clone(), status, stem });
    }
    out
}

pub fn baca_bab(dir: &Path, stem: &str) -> Result<teks::Bab, String> {
    let stem = aman(stem)?;
    let isi = daftar_isi(&dir.join("epub_en/EPUB/nav.xhtml"));
    let p = dir.join("audio/teks_dihapus.json");
    let dihapus: HashMap<String, Vec<(usize, String)>> = match fs::read(&p) {
        Ok(b) => serde_json::from_slice(&b).map_err(galat("Catatan hapus rusak", &p))?,
        Err(_) => HashMap::new(),
    };
    teks::ekstrak(
        &dir.join("hasil").join(format!("{stem}.xhtml")),
        isi.judul.get(stem).map(String::as_str),
        dihapus.get(stem).map(Vec::as_slice).unwrap_or(&[]),
    )
}

pub fn audio(dir: &Path, stem: &str) -> Result<Vec<u8>, String> {
    let p = dir.join(format!("audio/mp3/{}.mp3", aman(stem)?));
    fs::read(&p).map_err(galat("Gagal membaca audio", &p))
}

/// Berkas yang ikut disalin, relatif terhadap folder aplikasi lama.
fn kumpulkan(sumber: &Path, rel: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let p = sumber.join(rel);
    for e in fs::read_dir(&p).map_err(galat("Gagal membuka", &p))? {
        let e = e.map_err(galat("Gagal membuka", &p))?;
        let anak = rel.join(e.file_name());
        let nama = e.file_name().to_string_lossy().to_lowercase();
        if e.file_type().map_err(galat("Gagal membuka", &e.path()))?.is_dir() {
            kumpulkan(sumber, &anak, out)?;
        } else if nama != "gemini_key.txt" && !nama.ends_with(".part") && !nama.ends_with(".tmp") {
            out.push(anak); // key format lama tidak ikut disalin
        }
    }
    Ok(())
}

pub const ID_LOTM: &str = "Lord of the Mysteries";

/// Menyalin data aplikasi Python menjadi proyek. Folder sumber hanya dibaca.
/// Proyek yang sudah ada tidak ditimpa: dengan `ganti`, ia diganti nama menjadi cadangan.
/// Folder data di dalam folder instalasi, mulai kosong. Data lain tidak pernah disalin otomatis.
/// Kalau folder itu tidak bisa ditulis (mis. Program Files), pakai `cadangan`.
pub fn folder_data(utama: &Path, cadangan: &Path) -> PathBuf {
    let uji = utama.join(".uji");
    match fs::create_dir_all(utama).and_then(|()| fs::write(&uji, "")) {
        Ok(()) => {
            let _ = fs::remove_file(uji);
            utama.to_path_buf()
        }
        Err(_) => cadangan.to_path_buf(),
    }
}

pub fn salin_lama(sumber: &Path, akar: &Path, ganti: bool, mut maju: impl FnMut(usize, usize)) -> Result<String, String> {
    if !sumber.join("hasil").is_dir() {
        return Err("Folder itu tidak berisi folder 'hasil'. Pilih folder aplikasi Pembaca Bab yang lama.".into());
    }
    let nama = teks::judul_novel(&sumber.join("epub_en/EPUB/content.opf")).filter(|n| !n.is_empty()).unwrap_or_else(|| ID_LOTM.into());
    let id: String = nama.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect::<String>().trim().into();
    let tujuan = folder(akar, &id)?;
    if tujuan.exists() && !ganti {
        return Err("SUDAH_ADA".into());
    }
    let mut berkas = Vec::new();
    for sub in ["hasil", "epub_en", "audio"] {
        if sumber.join(sub).is_dir() {
            kumpulkan(sumber, Path::new(sub), &mut berkas)?;
        }
    }
    let mut pasangan: Vec<(PathBuf, PathBuf)> = berkas.iter().map(|r| (sumber.join(r), r.clone())).collect();
    if sumber.join("watermark.png").is_file() {
        pasangan.push((sumber.join("watermark.png"), "maskot.png".into()));
    }
    let sementara = akar.join(format!("{id}.sedang"));
    if sementara.exists() {
        fs::remove_dir_all(&sementara).map_err(galat("Gagal membersihkan", &sementara))?;
    }
    for (i, (asal, rel)) in pasangan.iter().enumerate() {
        let ke = sementara.join(rel);
        fs::create_dir_all(ke.parent().unwrap()).map_err(galat("Gagal membuat folder", &ke))?;
        fs::copy(asal, &ke).map_err(galat("Gagal menyalin", asal))?;
        if fs::read(asal).map_err(galat("Gagal membaca", asal))? != fs::read(&ke).map_err(galat("Gagal membaca", &ke))? {
            return Err(format!("Salinan berbeda dari aslinya: {}. Coba salin ulang.", rel.display()));
        }
        maju(i + 1, pasangan.len());
    }
    let lotm = nama.to_lowercase().contains("lord of the mysteries");
    let info = Info {
        penulis: if lotm { "Cuttlefish That Loves Diving".into() } else { String::new() },
        awalan: if lotm { "[LOTM] LORD OF THE MYSTERIES".into() } else { nama.to_uppercase() },
        nama,
        tampilan: Tampilan { nama_tanda: if lotm { "Nara Quill".into() } else { String::new() }, ..Default::default() },
        deskripsi: None,
    };
    fs::write(sementara.join("proyek.json"), serde_json::to_vec_pretty(&info).unwrap()).map_err(galat("Gagal menulis", &sementara))?;
    if tujuan.exists() {
        let detik = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        fs::rename(&tujuan, akar.join(format!("{id}.lama-{detik}"))).map_err(galat("Gagal menyimpan cadangan", &tujuan))?;
    }
    fs::rename(&sementara, &tujuan).map_err(galat("Gagal menyelesaikan", &tujuan))?;
    rapikan_video(&tujuan)?;
    Ok(id)
}

#[cfg(test)]
mod uji {
    use super::*;

    fn tulis(p: PathBuf, isi: &str) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, isi).unwrap();
    }

    #[test]
    fn salin_baca_dan_tidak_menimpa() {
        let t = tempfile::tempdir().unwrap();
        let (lama, akar) = (t.path().join("lama"), t.path().join("proyek"));
        tulis(lama.join("hasil/ch001.xhtml"), "<html><body><h2>Bab 1</h2><p>Halo.</p><p>***</p><p>Buang.</p><p>TL Note: x</p></body></html>");
        tulis(lama.join("audio/mp3/ch001.mp3"), "suara");
        tulis(lama.join("audio/video/a.mp4"), "video");
        tulis(lama.join("audio/video/daftar_video.json"), r#"[{"no":1,"file":"a.mp4","bab":["ch001"],"desk":"d"}]"#);
        tulis(lama.join("audio/teks_dihapus.json"), r#"{"ch001":[[2,"Buang."]]}"#);
        tulis(lama.join("audio/gemini_key.txt"), "rahasia");
        tulis(lama.join("watermark.png"), "gambar");

        let id = salin_lama(&lama, &akar, false, |_, _| {}).unwrap();
        let dir = folder(&akar, &id).unwrap();
        assert!(dir.join("maskot.png").is_file() && !dir.join("audio/gemini_key.txt").exists());
        assert!(lama.join("audio/mp3/ch001.mp3").is_file(), "asli tidak boleh hilang");
        let p = &daftar(&akar)[0];
        assert_eq!((p.audio, p.video, p.maskot), (1, 1, true));
        let b = &daftar_bab(&dir)[0];
        assert_eq!((b.status, b.video.clone()), ("mp3", vec![1]));
        let bab = baca_bab(&dir, "ch001").unwrap();
        let tampil: Vec<_> = bab.blok.iter().map(|b| b.teks.as_str()).collect();
        assert_eq!(tampil, ["Bab 1", "Halo.", "TL Note: x"]);
        assert_eq!(bab.suara.len(), 2);

        assert_eq!(salin_lama(&lama, &akar, false, |_, _| {}).unwrap_err(), "SUDAH_ADA");
        tulis(dir.join("baru.txt"), "kerja baru");
        salin_lama(&lama, &akar, true, |_, _| {}).unwrap();
        assert_eq!(daftar(&akar).len(), 1, "cadangan tidak tampil sebagai proyek");
        assert!(fs::read_dir(&akar).unwrap().flatten().any(|e| e.path().join("baru.txt").is_file()), "cadangan disimpan");
        assert!(baca_bab(&dir, "../x").is_err() && folder(&akar, "..").is_err());
    }

    #[test]
    fn hapus_paragraf_menyisihkan_mp3() {
        let t = tempfile::tempdir().unwrap();
        let (mp3, lama) = (t.path().join("audio/mp3/ch001.mp3"), t.path().join("audio/mp3/ch001.mp3.lama"));
        tulis(mp3.clone(), "suara");
        hapus_blok(t.path(), "ch001", 0, None).unwrap();
        assert!(mp3.is_file(), "tidak ada yang dipulihkan: MP3 tetap");
        hapus_blok(t.path(), "ch001", 1, Some("x".into())).unwrap();
        assert!(!mp3.exists() && lama.is_file());
        tulis(mp3.clone(), "baru");
        hapus_blok(t.path(), "ch001", 0, None).unwrap();
        assert!(!mp3.exists());
        assert_eq!(fs::read_to_string(lama).unwrap(), "baru");
    }

    #[test]
    fn nomor_video_rapat_setelah_dihapus() {
        let t = tempfile::tempdir().unwrap();
        let v = t.path().join("video");
        tulis(v.join("b.mp4"), "x");
        tulis(v.join("c.mp4"), "x");
        tulis(v.join("daftar_video.json"), r#"[{"no":3,"file":"c.mp4","bab":["ch003"]},{"no":1,"file":"a.mp4","bab":["ch001"]},{"no":2,"file":"b.mp4","bab":["ch002"]}]"#);
        let n: Vec<_> = catatan_video(t.path()).into_iter().map(|c| (c.no, c.file)).collect();
        assert_eq!(n, [(1, "b.mp4".to_string()), (2, "c.mp4".to_string())]);
    }

    #[test]
    fn video_dirapikan_per_folder() {
        let t = tempfile::tempdir().unwrap();
        let (d, lama) = (t.path(), t.path().join("audio/video"));
        let nama = "Volume 1 - Chapter 1-3";
        for f in [format!("{nama}.mp4"), format!("{nama} - thumbnail.jpg"), "short/001 a.mp4".into(), "_cache/x.json".into()] {
            tulis(lama.join(f), "x");
        }
        tulis(lama.join("daftar_video.json"), &format!(r#"[{{"no":4,"file":"{nama}.mp4","bab":["ch001"],"desk":"d"}}]"#));
        // tujuan sudah terisi: tidak ditimpa dan tidak ada yang berpindah
        let bentrok = d.join("video/Volume 1").join(nama).join(format!("{nama} - thumbnail.jpg"));
        tulis(bentrok.clone(), "baru");
        assert!(rapikan_video(d).is_err());
        assert!(lama.join(format!("{nama}.mp4")).is_file() && lama.join("short/001 a.mp4").is_file());
        assert_eq!(fs::read_to_string(&bentrok).unwrap(), "baru");
        fs::remove_file(&bentrok).unwrap();

        rapikan_video(d).unwrap();
        let v = d.join("video/Volume 1").join(nama);
        assert!(v.join(format!("{nama}.mp4")).is_file() && v.join(format!("{nama} - thumbnail.jpg")).is_file());
        assert!(d.join("video/Short/001 a.mp4").is_file() && d.join("video/_cache/x.json").is_file() && !lama.exists());
        let c = catatan_video(d);
        assert_eq!((c.len(), c[0].file.as_str()), (1, format!("Volume 1/{nama}/{nama}.mp4").as_str()));
        assert!(fs::read_to_string(d.join("video/daftar_video.json")).unwrap().contains(r#""desk":"d""#));
        rapikan_video(d).unwrap();

        // short: satu folder per video; dipanggil ulang tidak mengubah apa pun
        tulis(d.join("video/Short/short.json"), r#"[{"no":1,"stem":"ch001","file":"001 a.mp4","judul":"x"}]"#);
        tulis(d.join("video/Short/001 a.mp4"), "x");
        for _ in 0..2 {
            rapikan_short(d).unwrap();
            assert!(d.join("video/Short/001 a/001 a.mp4").is_file() && !d.join("video/Short/001 a.mp4").exists());
            assert!(fs::read_to_string(d.join("video/Short/short.json")).unwrap().contains("001 a/001 a.mp4"));
        }
    }

    #[test]
    fn pengguna_baru_mulai_kosong() {
        let t = tempfile::tempdir().unwrap();
        let (baru, lama) = (t.path().join("app/data"), t.path().join("dok"));
        tulis(lama.join("Novel/proyek.json"), "{}");
        assert_eq!(folder_data(&baru, &lama), baru);
        assert_eq!(fs::read_dir(&baru).unwrap().count(), 0, "tidak ada yang disalin");
        tulis(t.path().join("berkas"), "x");
        assert_eq!(folder_data(&t.path().join("berkas/data"), &lama), lama);
    }

    #[test]
    fn profil_global_dan_maskot_khusus() {
        let t = tempfile::tempdir().unwrap();
        let akar = t.path();
        tulis(akar.join("A/proyek.json"), r#"{"nama":"A","penulis":"","awalan":"","tampilan":{"nama_tanda":"Pena"}}"#);
        tulis(akar.join("A/maskot.png"), "a");
        tulis(akar.join("B/proyek.json"), r#"{"nama":"B","penulis":"","awalan":""}"#);
        assert_eq!(profil(akar).nama_pena, "Pena");
        assert_eq!(maskot(akar, &akar.join("A")), akar.join("A/maskot.png"));
        assert_eq!(maskot(akar, &akar.join("B")), akar.join("maskot.png"));
        simpan_profil(akar, &Profil { nama_pena: String::new() }).unwrap();
        assert_eq!(profil(akar).nama_pena, "", "tidak diisi ulang dari proyek");
    }

    #[test]
    fn hapus_proyek_permanen_hanya_miliknya() {
        let t = tempfile::tempdir().unwrap();
        for f in ["A/proyek.json", "A/audio/mp3/x.mp3", "A.terhapus-1/lama", "AB/proyek.json"] {
            tulis(t.path().join(f), "12345");
        }
        assert!(hapus(t.path(), "..").is_err());
        assert_eq!(ukuran(t.path(), "A").unwrap(), 15);
        hapus(t.path(), "A").unwrap();
        let sisa: Vec<_> = fs::read_dir(t.path()).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(sisa, ["AB"]);
    }
}

#[cfg(test)]
#[test]
fn suara_mp3_lama_ditebak_dari_bitrate() {
    let t = tempfile::tempdir().unwrap();
    for (kepala, harap) in [([0xff, 0xf3, 0x84], "gemini:"), ([0xff, 0xf3, 0x64], "edge"), ([b'I', b'D', b'3'], "")] {
        fs::write(t.path().join("a.mp3"), kepala).unwrap();
        assert_eq!(tebak_suara(&t.path().join("a.mp3")), harap);
    }
}
