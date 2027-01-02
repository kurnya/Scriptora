//! Perabot buatan AI yang ditandai di index.html, dan yang disetujui disimpan di folder proyek animasi.

use serde::{Deserialize, Serialize};
use std::{fs, io::Read, path::Path};

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Perabot {
    pub nama: String,
    pub tempat: String,
    /// Blok utuh, termasuk baris penandanya.
    pub kode: String,
}

const AWAL: &str = "// @perabot ";
const AKHIR: &str = "// @selesai";
const MULAI_INDEKS: &str = "<!-- disetujui:mulai -->";
const SELESAI_INDEKS: &str = "<!-- disetujui:akhir -->";

/// Blok `// @perabot Nama | Tempat` sampai `// @selesai`; blok tanpa akhir diabaikan.
pub fn baca(html: &str) -> Vec<Perabot> {
    let mut hasil = Vec::new();
    let mut buka: Option<Perabot> = None;
    for baris in html.lines() {
        let b = baris.trim();
        if let Some(judul) = b.strip_prefix(AWAL) {
            buka = judul.split_once('|')
                .map(|(n, t)| Perabot { nama: n.trim().into(), tempat: t.trim().into(), kode: b.into() })
                .filter(|p| !p.nama.is_empty() && !p.tempat.is_empty());
        } else if let Some(p) = buka.as_mut() {
            let tutup = b == AKHIR;
            p.kode.push('\n');
            p.kode.push_str(if tutup { b } else { baris });
            if tutup {
                hasil.extend(buka.take());
            }
        }
    }
    hasil
}

/// Perabot di index.html dalam zip animasi; zip yang tidak terbaca dianggap tidak punya.
pub fn dari_zip(zip: &Path) -> Vec<Perabot> {
    let mut html = String::new();
    if let Ok(mut z) = fs::File::open(zip).map_err(drop).and_then(|f| zip::ZipArchive::new(f).map_err(drop)) {
        if let Ok(f) = z.by_name("index.html") {
            let _ = f.take(8 << 20).read_to_string(&mut html);
        }
    }
    baca(&html)
}

/// Satu berkas per tempat; nama berkas hanya huruf, angka, dan garis bawah.
pub fn berkas(tempat: &str) -> String {
    let aman: String = tempat.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    format!("{aman}.js")
}

/// Semua perabot yang sudah disetujui di `proyek/_global/lokasi`.
pub fn disetujui(proyek: &Path) -> Vec<Perabot> {
    let mut jalur: Vec<_> = fs::read_dir(proyek.join("_global/lokasi")).into_iter().flatten().flatten()
        .map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "js")).collect();
    jalur.sort();
    jalur.iter().flat_map(|p| baca(&fs::read_to_string(p).unwrap_or_default())).collect()
}

/// Simpan (`ya`) atau cabut persetujuan satu perabot, lalu tulis ulang daftarnya di INDEKS.md.
pub fn atur(proyek: &Path, p: &Perabot, ya: bool) -> Result<(), String> {
    if !proyek.join("_global").is_dir() {
        return Err("Folder proyek tidak berisi _global. Periksa isian Folder proyek.".into());
    }
    let lokasi = proyek.join("_global/lokasi");
    let gagal = |e: std::io::Error| format!("Perabot tidak tersimpan: {e}");
    fs::create_dir_all(&lokasi).map_err(gagal)?;
    let tujuan = lokasi.join(berkas(&p.tempat));
    let lama = match fs::read_to_string(&tujuan) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(gagal(e)),
    };
    let mut blok: Vec<String> = baca(&lama).into_iter().filter(|x| !x.nama.eq_ignore_ascii_case(&p.nama)).map(|x| x.kode).collect();
    if ya {
        blok.push(p.kode.clone());
    }
    if blok.is_empty() {
        if tujuan.exists() {
            fs::remove_file(&tujuan).map_err(gagal)?;
        }
    } else {
        fs::write(&tujuan, blok.join("\n\n") + "\n").map_err(gagal)?;
    }
    tulis_indeks(proyek).map_err(gagal)
}

// hanya bagian di antara penanda yang ditulis aplikasi; selebihnya milik pengguna
fn tulis_indeks(proyek: &Path) -> std::io::Result<()> {
    let indeks = proyek.join("_global/lokasi/INDEKS.md");
    // gagal baca selain "belum ada" tidak boleh berakhir menimpa catatan pengguna
    let lama = match fs::read_to_string(&indeks) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        r => r.unwrap_or_default(),
    };
    let daftar: String = disetujui(proyek).iter()
        .map(|p| format!("- {} ({}): `{}`\n", p.nama, p.tempat, berkas(&p.tempat))).collect();
    let bagian = format!("{MULAI_INDEKS}\n## Disetujui: wajib disalin utuh\n\n{}{SELESAI_INDEKS}", if daftar.is_empty() { "Belum ada.\n".into() } else { daftar });
    let baru = match (lama.find(MULAI_INDEKS), lama.find(SELESAI_INDEKS)) {
        (Some(a), Some(b)) if a < b => format!("{}{bagian}{}", &lama[..a], &lama[b + SELESAI_INDEKS.len()..]),
        _ => format!("{lama}\n{bagian}\n"),
    };
    fs::write(indeks, baru)
}

#[cfg(test)]
mod uji {
    use super::*;

    const HTML: &str = "<script>\n  // @perabot Meja bar | Kedai Anjing Cokelat\n  function mejaBarAnjing(c) {}\n  // @selesai\n// @perabot Tanpa akhir | X\nfunction a(){}\n// @perabot | kosong\n// @selesai\n</script>";

    #[test]
    fn baca_hanya_blok_lengkap() {
        let p = baca(HTML);
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].nama.as_str(), p[0].tempat.as_str()), ("Meja bar", "Kedai Anjing Cokelat"));
        assert!(p[0].kode.starts_with("// @perabot") && p[0].kode.contains("mejaBarAnjing") && p[0].kode.ends_with("// @selesai"));
    }

    #[test]
    fn setujui_dan_cabut() {
        let d = tempfile::tempdir().unwrap();
        let mut p = baca(HTML).remove(0);
        assert!(atur(d.path(), &p, true).is_err(), "folder tanpa _global ditolak");
        std::fs::create_dir_all(d.path().join("_global/lokasi")).unwrap();
        std::fs::write(d.path().join("_global/lokasi/INDEKS.md"), "# Indeks\nisi lama\n").unwrap();
        atur(d.path(), &p, true).unwrap();
        p.kode = p.kode.replace("{}", "{ c.fill(); }");
        atur(d.path(), &p, true).unwrap();
        let s = disetujui(d.path());
        assert!(s.len() == 1 && s[0].kode == p.kode && berkas(&s[0].tempat) == "kedai_anjing_cokelat.js");
        let indeks = std::fs::read_to_string(d.path().join("_global/lokasi/INDEKS.md")).unwrap();
        assert!(indeks.contains("isi lama") && indeks.matches("Meja bar").count() == 1 && indeks.contains("kedai_anjing_cokelat.js"));
        atur(d.path(), &p, false).unwrap();
        let indeks = std::fs::read_to_string(d.path().join("_global/lokasi/INDEKS.md")).unwrap();
        assert!(disetujui(d.path()).is_empty() && indeks.contains("isi lama") && !indeks.contains("Meja bar"));
    }
}
