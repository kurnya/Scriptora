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

fn catatan_video(dir: &Path) -> Vec<CatatVideo> {
    let v = dir.join("audio/video");
    let isi: Vec<CatatVideo> = fs::read(v.join("daftar_video.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    isi.into_iter().filter(|c| v.join(&c.file).is_file()).collect()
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
    let mut i: Info = serde_json::from_slice(&fs::read(&p).map_err(galat("Gagal membaca", &p))?).map_err(galat("Rusak", &p))?;
    // proyek yang disalin sebelum ada pengaturan tampilan tetap memakai identitas lamanya
    if i.tampilan.nama_tanda.is_empty() && dir.join("maskot.png").is_file() && i.nama.to_lowercase().contains("lord of the mysteries") {
        let mentah: serde_json::Value = serde_json::from_slice(&fs::read(&p).unwrap_or_default()).unwrap_or_default();
        if mentah.get("tampilan").is_none() {
            i.tampilan.nama_tanda = "Nara Quill".into();
        }
    }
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
    let p = dir.join("audio/teks_dihapus.json");
    let mut isi: HashMap<String, Vec<(usize, String)>> = match fs::read(&p) {
        Ok(b) => serde_json::from_slice(&b).map_err(galat("Catatan hapus rusak", &p))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => HashMap::new(),
        Err(e) => return Err(format!("Catatan hapus tidak terbaca: {e}")),
    };
    match teks {
        Some(t) => isi.entry(aman(stem)?.into()).or_default().push((nomor, t)),
        None => {
            isi.remove(stem);
        }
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
        out.push(BarisBab { video: video.remove(&stem).unwrap_or_default(), judul, vol: kini.clone(), status, stem });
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
/// Folder data di dalam folder instalasi. Data lama disalin sekali (aslinya tetap ada);
/// kalau gagal (tidak bisa ditulis, disk penuh), tetap pakai folder lama.
pub fn folder_data(baru: &Path, lama: &Path) -> PathBuf {
    if baru.is_dir() {
        return baru.to_path_buf();
    }
    let sementara = baru.with_extension("sedang");
    let salin = || -> Result<(), String> {
        if sementara.exists() {
            fs::remove_dir_all(&sementara).map_err(galat("Gagal membersihkan", &sementara))?;
        }
        fs::create_dir_all(&sementara).map_err(galat("Gagal membuat folder", &sementara))?;
        let mut berkas = Vec::new();
        for e in fs::read_dir(lama).into_iter().flatten().flatten() {
            let nama = e.file_name();
            if nama == ".kerja" || nama == "model" {
                continue;
            }
            if e.path().is_dir() {
                kumpulkan(lama, Path::new(&nama), &mut berkas)?;
            } else {
                berkas.push(PathBuf::from(nama));
            }
        }
        for rel in &berkas {
            let ke = sementara.join(rel);
            fs::create_dir_all(ke.parent().unwrap()).map_err(galat("Gagal membuat folder", &ke))?;
            fs::copy(lama.join(rel), &ke).map_err(galat("Gagal menyalin", &ke))?;
        }
        fs::rename(&sementara, baru).map_err(galat("Gagal memindahkan", baru))
    };
    match salin() {
        Ok(()) => baru.to_path_buf(),
        Err(_) => {
            let _ = fs::remove_dir_all(&sementara);
            lama.to_path_buf()
        }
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
    fn data_disalin_sekali_ke_folder_instalasi() {
        let t = tempfile::tempdir().unwrap();
        let (lama, baru) = (t.path().join("lama"), t.path().join("app/data"));
        tulis(lama.join("Novel/hasil/a.xhtml"), "isi");
        tulis(lama.join("pengaturan.json"), "{}");
        tulis(lama.join("model/ggml-x.bin"), "besar");
        assert_eq!(folder_data(&baru, &lama), baru);
        assert!(baru.join("Novel/hasil/a.xhtml").is_file() && baru.join("pengaturan.json").is_file());
        assert!(!baru.join("model").exists() && lama.join("Novel/hasil/a.xhtml").is_file());
        tulis(lama.join("susulan.txt"), "x");
        folder_data(&baru, &lama);
        assert!(!baru.join("susulan.txt").exists(), "tidak disalin ulang");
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
