//! Teks untuk dibacakan, kamus ucapan, pengaturan suara, dan suara Edge (lewat edge-tts yang terpasang).
use crate::teks::Bab;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const DIBATALKAN: &str = "DIBATALKAN";

/// Nama kunci sama dengan pengaturan_pembaca.json aplikasi lama.
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Pengaturan {
    pub suara: String,
    pub pakai_kamus: bool,
    pub bacakan_judul: bool,
    pub buat_ulang: bool,
    pub kecepatan: i32,
    pub model_mati: Vec<String>,
    pub model_urut: Vec<String>,
    pub nama_kunci: HashMap<String, String>,
}

impl Default for Pengaturan {
    fn default() -> Self {
        Self {
            suara: "id-ID-ArdiNeural".into(),
            pakai_kamus: true,
            bacakan_judul: true,
            buat_ulang: false,
            kecepatan: -5,
            model_mati: vec![],
            model_urut: vec![],
            nama_kunci: HashMap::new(),
        }
    }
}

pub fn tunggu(detik: f64, batal: &AtomicBool) -> Result<(), String> {
    let mut sisa = (detik * 10.0).ceil() as u64;
    loop {
        if batal.load(Ordering::SeqCst) {
            return Err(DIBATALKAN.into());
        }
        if sisa == 0 {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
        sisa -= 1;
    }
}

/// 'tulisan asli = cara dibaca'; baris '#' dan kosong diabaikan. Kunci sama: yang terakhir menang.
pub fn baca_kamus(teks: &str) -> Vec<(String, String)> {
    let mut peta = std::collections::BTreeMap::new();
    for baris in teks.trim_start_matches('\u{feff}').lines() {
        if baris.trim().starts_with('#') {
            continue;
        }
        let Some((a, b)) = baris.split_once('=') else { continue };
        if !a.trim().is_empty() {
            peta.insert(a.trim().to_string(), b.trim().to_string());
        }
    }
    peta.into_iter().collect()
}

/// Ganti kata/frasa utuh, peka huruf besar/kecil, frasa terpanjang dulu, satu kali jalan.
pub fn ganti(teks: &str, kamus: &[(String, String)]) -> String {
    let mut urut: Vec<&(String, String)> = kamus.iter().collect();
    urut.sort_by_key(|(a, _)| std::cmp::Reverse(a.chars().count()));
    let kata = |c: char| c.is_alphanumeric() || c == '_';
    let (mut out, mut i, mut sebelum) = (String::with_capacity(teks.len()), 0, None::<char>);
    while i < teks.len() {
        let sisa = &teks[i..];
        let cocok = if sebelum.is_some_and(kata) {
            None
        } else {
            urut.iter().find(|(a, _)| sisa.starts_with(a.as_str()) && !sisa[a.len()..].chars().next().is_some_and(kata))
        };
        if let Some((a, b)) = cocok {
            out.push_str(b);
            sebelum = a.chars().last();
            i += a.len();
        } else {
            let c = sisa.chars().next().unwrap();
            out.push(c);
            sebelum = Some(c);
            i += c.len_utf8();
        }
    }
    out
}

pub fn susun_teks(bab: &Bab, bacakan_judul: bool) -> String {
    bab.suara
        .iter()
        .filter(|b| bacakan_judul || b.tag == "p")
        .map(|b| b.teks.as_str())
        .collect::<Vec<_>>()
        .join("\n\n")
        .trim()
        .to_string()
}

pub fn python() -> Option<Vec<&'static str>> {
    let calon: &[&[&str]] = &[&["py", "-3"], &["python3"], &["python"]];
    calon.iter().find(|c| perintah(c).args(["-c", "import edge_tts"]).output().is_ok_and(|o| o.status.success())).map(|c| c.to_vec())
}

pub fn perintah(c: &[&str]) -> Command {
    let mut p = Command::new(c[0]);
    p.args(&c[1..]);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut p, 0x0800_0000); // tanpa jendela konsol
    p
}

/// Suara Edge lewat paket edge-tts yang sudah dipakai aplikasi lama; dicoba 3 kali.
pub fn edge(teks: &str, suara: &str, kecepatan: i32, keluaran: &Path, batal: &AtomicBool, log: &dyn Fn(String)) -> Result<(), String> {
    let py = python().ok_or("edge-tts belum terpasang. Jalankan: py -3 -m pip install edge-tts")?;
    let berkas_teks = keluaran.with_extension("txt.part");
    fs::write(&berkas_teks, teks).map_err(|e| format!("Gagal menulis teks sementara: {e}"))?;
    let mut hasil = Err(String::new());
    for coba in 1..=3 {
        hasil = sekali(&py, &berkas_teks, suara, kecepatan, keluaran, batal);
        match &hasil {
            Ok(()) => break,
            Err(e) if e == DIBATALKAN => break,
            Err(e) => log(format!("Percobaan {coba}/3 gagal: {e}")),
        }
        if coba < 3 {
            if let Err(e) = tunggu(2.0 * coba as f64, batal) {
                hasil = Err(e);
                break;
            }
        }
    }
    let _ = fs::remove_file(&berkas_teks);
    hasil
}

fn sekali(py: &[&str], teks: &Path, suara: &str, kecepatan: i32, keluaran: &Path, batal: &AtomicBool) -> Result<(), String> {
    let galat_log = keluaran.with_extension("log.part");
    let galat = fs::File::create(&galat_log).map_err(|e| e.to_string())?;
    let mut anak = perintah(py)
        .args(["-m", "edge_tts", "--voice", suara, &format!("--rate={kecepatan:+}%"), "--file"])
        .arg(teks)
        .arg("--write-media")
        .arg(keluaran)
        .stdout(std::process::Stdio::null())
        .stderr(galat)
        .spawn()
        .map_err(|e| format!("Python tidak bisa dijalankan: {e}"))?;
    let status = loop {
        if let Some(s) = anak.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        if batal.load(Ordering::SeqCst) {
            let _ = anak.kill();
            let _ = anak.wait();
            let _ = fs::remove_file(&galat_log);
            return Err(DIBATALKAN.into());
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let pesan = fs::read_to_string(&galat_log).unwrap_or_default();
    let _ = fs::remove_file(&galat_log);
    if !status.success() {
        return Err(pesan.lines().last().unwrap_or("edge-tts gagal").to_string());
    }
    if keluaran.metadata().map_or(0, |m| m.len()) < 100 {
        return Err("Berkas hasil kosong atau tidak lengkap.".into());
    }
    Ok(())
}

pub enum Hasil {
    Dibuat,
    Dilewati,
}

/// Satu bab: tulis audio/teks (tanpa kamus), lalu MP3 lewat berkas sementara. MP3 lama tidak disentuh bila gagal.
pub fn buat_bab(dir: &Path, stem: &str, cfg: &Pengaturan, sesi: &mut crate::gemini::Sesi) -> Result<Hasil, String> {
    let mp3 = dir.join(format!("audio/mp3/{}.mp3", crate::proyek::aman(stem)?));
    if !cfg.buat_ulang && mp3.metadata().is_ok_and(|m| m.len() > 0) {
        return Ok(Hasil::Dilewati);
    }
    let mut teks = susun_teks(&crate::proyek::baca_bab(dir, stem)?, cfg.bacakan_judul);
    if teks.is_empty() {
        return Err("Bab ini tidak punya teks untuk dibacakan.".into());
    }
    let simpan = |p: &Path, isi: &[u8]| -> Result<(), String> {
        let g = |e: std::io::Error| format!("Gagal menulis {}: {e}", p.display());
        fs::create_dir_all(p.parent().unwrap()).map_err(g)?;
        let tmp = p.with_extension("tulis.part");
        fs::write(&tmp, isi).map_err(g)?;
        fs::rename(&tmp, p).map_err(g)
    };
    simpan(&dir.join(format!("audio/teks/{stem}.txt")), format!("{teks}\n").as_bytes())?;
    if cfg.pakai_kamus {
        match fs::read_to_string(dir.join("audio/kamus.txt")) {
            Ok(k) => teks = ganti(&teks, &baca_kamus(&k)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Kamus tidak bisa dibaca: {e}")),
        }
    }
    if let Some(suara) = cfg.suara.strip_prefix("gemini:") {
        let data = sesi.mp3(&teks, suara)?;
        simpan(&mp3, &data)?;
    } else {
        fs::create_dir_all(mp3.parent().unwrap()).map_err(|e| e.to_string())?;
        let tmp = mp3.with_extension("mp3.part");
        let hasil = edge(&teks, &cfg.suara, cfg.kecepatan, &tmp, sesi.batal, sesi.log)
            .and_then(|()| fs::rename(&tmp, &mp3).map_err(|e| format!("Gagal menyimpan MP3: {e}")));
        let _ = fs::remove_file(&tmp);
        hasil?;
    }
    let mut catatan = crate::proyek::catatan_suara(dir);
    catatan.insert(stem.to_string(), cfg.suara.clone());
    // hanya penanda tampilan: gagal mencatat tidak membatalkan MP3 yang sudah jadi
    let _ = serde_json::to_vec(&catatan).map(|b| simpan(&dir.join("audio/suara_mp3.json"), &b));
    Ok(Hasil::Dibuat)
}

#[cfg(test)]
mod uji {
    use super::*;

    #[test]
    fn kamus_kata_utuh_terpanjang_dulu() {
        let k = baca_kamus("\u{feff}# komentar\nKlein = Klain\nKlein Moretti = Klain Moreti\nMr. = Mister\n");
        assert_eq!(ganti("Klein Moretti, Klein, Kleiner xKlein Mr. A", &k), "Klain Moreti, Klain, Kleiner xKlein Mister A");
        assert_eq!(ganti("Klein Morettix", &k), "Klain Morettix");
    }
}

#[cfg(test)]
mod uji_bab {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn buat_bab_lewat_edge_tiruan() {
        let t = tempfile::tempdir().unwrap();
        let tulis = |p: &str, isi: &str| {
            let p = t.path().join(p);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, isi).unwrap();
        };
        // edge_tts tiruan: menulis teks yang diterima ke berkas media
        tulis("tiruan/edge_tts/__init__.py", "");
        tulis("tiruan/edge_tts/__main__.py", "import sys\na=sys.argv\nassert '--rate=-5%' in a\nt=open(a[a.index('--file')+1],encoding='utf-8').read()\nopen(a[a.index('--write-media')+1],'w').write(t*10)\n");
        std::env::set_var("PYTHONPATH", t.path().join("tiruan"));
        tulis("p/hasil/ch001.xhtml", "<html><body><h2>Bab 1</h2><p>Klein datang.</p></body></html>");
        tulis("p/audio/kamus.txt", "Klein = Klain\n");
        let (dir, batal, cfg) = (t.path().join("p"), AtomicBool::new(false), Pengaturan::default());
        let diam = |_: String| {};
        let mut sesi = crate::gemini::Sesi::baru(vec![], vec![], HashMap::new(), t.path().join("k.json"), &batal, &diam);
        assert!(matches!(buat_bab(&dir, "ch001", &cfg, &mut sesi), Ok(Hasil::Dibuat)));
        assert!(fs::read_to_string(dir.join("audio/mp3/ch001.mp3")).unwrap().starts_with("Bab 1\n\nKlain datang."));
        assert_eq!(crate::proyek::catatan_suara(&dir)["ch001"], cfg.suara);
        assert_eq!(fs::read_to_string(dir.join("audio/teks/ch001.txt")).unwrap(), "Bab 1\n\nKlein datang.\n");
        assert_eq!(fs::read_dir(dir.join("audio/mp3")).unwrap().count(), 1, "tidak ada berkas sementara tersisa");
        assert!(matches!(buat_bab(&dir, "ch001", &cfg, &mut sesi), Ok(Hasil::Dilewati)));
        assert!(buat_bab(&dir, "../x", &cfg, &mut sesi).is_err());
    }
}
