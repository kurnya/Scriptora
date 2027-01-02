//! Tempat, tokoh, dan perabot buatan AI yang ditandai di index.html, dan yang disetujui disimpan di folder proyek animasi.
//! Proyek dengan `pustaka/` (dipakai AI agent) menerima ketiganya; proyek lama hanya perabot, di `_global/lokasi`.

use base64::Engine;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, io::Read, path::{Path, PathBuf}};

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Perabot {
    pub nama: String,
    /// Hanya untuk perabot.
    #[serde(default)]
    pub tempat: String,
    /// Blok utuh, termasuk baris penandanya.
    pub kode: String,
    /// perabot | lokasi | tokoh
    #[serde(default = "perabot")]
    pub jenis: String,
    /// Nama berkas tempat atau id tokoh; kosong untuk perabot.
    #[serde(default)]
    pub id: String,
    /// Cuplikan data:image/jpeg, kalau berhasil dibuat.
    #[serde(default)]
    pub gambar: String,
}

fn perabot() -> String { "perabot".into() }

const TANDA: [(&str, &str, &str); 3] = [
    ("perabot", "// @perabot ", "// @selesai"),
    ("lokasi", "// @lokasi ", "// @selesai-lokasi"),
    ("tokoh", "// @tokoh ", "// @selesai-tokoh"),
];
const MULAI_INDEKS: &str = "<!-- disetujui:mulai -->";
const SELESAI_INDEKS: &str = "<!-- disetujui:akhir -->";

impl Perabot {
    /// Isi blok tanpa baris penanda.
    fn isi(&self) -> String {
        let b: Vec<_> = self.kode.lines().collect();
        b[1.min(b.len())..b.len().saturating_sub(1).max(1.min(b.len()))].join("\n").trim().into()
    }

    /// Penanda unik di satu zip, sama dengan kunci dari `lotm.py cuplik`: "lokasi toko-jam | Toko Jam".
    pub fn kunci(&self) -> String {
        self.kode.lines().next().unwrap_or_default().trim_start_matches("// @").split_whitespace().collect::<Vec<_>>().join(" ")
    }

    pub fn sama(&self, x: &Perabot) -> bool {
        self.jenis == x.jenis && self.id == x.id && self.nama.eq_ignore_ascii_case(&x.nama) && self.tempat.eq_ignore_ascii_case(&x.tempat)
    }
}

// id menjadi nama berkas dan dicari di code, jadi hanya huruf, angka, garis bawah, dan (untuk tempat) tanda hubung
fn id_sah(jenis: &str, id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || (jenis == "lokasi" && c == '-'))
}

/// Blok bertanda di html; blok tanpa akhir diabaikan, dan perabot di dalam blok tempat ikut tempatnya.
pub fn baca(html: &str) -> Vec<Perabot> {
    let mut hasil = Vec::new();
    let mut buka: Option<(Perabot, &str)> = None;
    for baris in html.lines() {
        let b = baris.trim();
        if let Some((p, akhir)) = buka.as_mut() {
            // tanda baru sebelum penutupnya: blok perabot tadi rusak, mulai dari yang ini
            if !(p.jenis == "perabot" && TANDA.iter().any(|(_, awal, _)| b.starts_with(awal))) {
                let tutup = b == *akhir;
                p.kode.push('\n');
                p.kode.push_str(if tutup { b } else { baris });
                if tutup {
                    hasil.extend(buka.take().map(|x| x.0));
                }
                continue;
            }
        }
        buka = TANDA.iter().find_map(|(jenis, awal, akhir)| {
            let (kiri, kanan) = b.strip_prefix(awal)?.split_once('|')?;
            let (kiri, kanan) = (kiri.trim().to_string(), kanan.trim().to_string());
            let p = if *jenis == "perabot" {
                Perabot { nama: kiri, tempat: kanan, kode: b.into(), jenis: perabot(), ..Default::default() }
            } else {
                Perabot { id: kiri, nama: kanan, kode: b.into(), jenis: jenis.to_string(), ..Default::default() }
            };
            let sah = if *jenis == "perabot" { !p.tempat.is_empty() } else { id_sah(jenis, &p.id) };
            (sah && !p.nama.is_empty()).then_some((p, *akhir))
        });
    }
    hasil
}

/// Isi baru di index.html dalam zip animasi; zip yang tidak terbaca dianggap tidak punya.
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

fn js(folder: &Path) -> Vec<PathBuf> {
    let mut jalur: Vec<_> = fs::read_dir(folder).into_iter().flatten().flatten()
        .map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "js")).collect();
    jalur.sort();
    jalur
}

fn blok_di(folder: &Path) -> Vec<Perabot> {
    js(folder).iter().flat_map(|p| baca(&fs::read_to_string(p).unwrap_or_default())).collect()
}

/// Perabot yang disetujui di `proyek/_global/lokasi` (dipakai prompt untuk AI di percakapan).
pub fn disetujui(proyek: &Path) -> Vec<Perabot> {
    blok_di(&proyek.join("_global/lokasi"))
}

pub fn punya_pustaka(proyek: &Path) -> bool {
    proyek.join("pustaka/inti").is_dir()
}

const JUDUL: &str = "Disetujui dari ";

// baris judul dari aplikasi tidak ikut dibandingkan
fn tanpa_judul(s: &str) -> String {
    let b: Vec<_> = s.lines().collect();
    let lewati = usize::from(b.first().is_some_and(|x| x.starts_with("//") && x.contains(JUDUL)));
    b[lewati..].join("\n").trim().into()
}

/// baru | diperbarui | disetujui
pub fn status(proyek: &Path, p: &Perabot) -> &'static str {
    if p.jenis == "perabot" {
        let ada = blok_di(&proyek.join("pustaka/perabot")).into_iter().chain(disetujui(proyek)).find(|x| x.sama(p));
        return match ada {
            None => "baru",
            Some(x) if x.isi() == p.isi() => "disetujui",
            _ => "diperbarui",
        };
    }
    match fs::read_to_string(proyek.join("pustaka").join(&p.jenis).join(format!("{}.js", p.id))) {
        Ok(s) if tanpa_judul(&s) == p.isi() => "disetujui",
        Ok(_) => "diperbarui",
        Err(_) if p.jenis == "tokoh" && tokoh_bawaan(proyek, &p.id) => "diperbarui",
        Err(_) => "baru",
    }
}

fn tokoh_bawaan(proyek: &Path, id: &str) -> bool {
    fs::read_to_string(proyek.join("pustaka/inti/20-tokoh.js")).unwrap_or_default().lines()
        .any(|b| b.starts_with(&format!("  {id}: {{ nama:")) || b.starts_with(&format!("CHARS.{id} = ")))
}

/// Isi berkas sebelum diubah, supaya perubahan yang gagal dikembalikan utuh.
#[derive(Default)]
struct Cadangan(HashMap<PathBuf, Option<Vec<u8>>>);

impl Cadangan {
    fn catat(&mut self, f: &Path) -> std::io::Result<()> {
        if !self.0.contains_key(f) {
            let isi = match fs::read(f) {
                Ok(b) => Some(b),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
            };
            self.0.insert(f.into(), isi);
        }
        Ok(())
    }
    fn tulis(&mut self, f: &Path, isi: &[u8]) -> std::io::Result<()> {
        self.catat(f)?;
        fs::create_dir_all(f.parent().unwrap())?;
        fs::write(f, isi)
    }
    fn hapus(&mut self, f: &Path) -> std::io::Result<()> {
        self.catat(f)?;
        if f.exists() { fs::remove_file(f) } else { Ok(()) }
    }
    fn kembalikan(self) {
        for (f, isi) in self.0 {
            let _ = match isi { Some(b) => fs::write(&f, b), None => fs::remove_file(&f) };
        }
    }
}

/// Setujui (`ya`) atau cabut beberapa hal sekaligus. `uji` dijalankan sesudah semua tertulis; kalau gagal, semuanya dikembalikan.
pub fn atur(proyek: &Path, daftar: &[Perabot], ya: bool, bab: &str, uji: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    if !proyek.join("_global").is_dir() {
        return Err("Folder proyek tidak berisi _global. Periksa isian Folder proyek.".into());
    }
    let pustaka = punya_pustaka(proyek);
    if !pustaka && daftar.iter().any(|p| p.jenis != "perabot") {
        return Err("Folder proyek ini belum punya pustaka, jadi tempat dan tokoh belum bisa disimpan.".into());
    }
    let mut c = Cadangan::default();
    let hasil = daftar.iter().try_for_each(|p| if p.jenis == "perabot" { atur_perabot(proyek, p, ya, pustaka, &mut c) } else { atur_berkas(proyek, p, ya, bab, &mut c) })
        .map_err(|e| format!("Tidak tersimpan: {e}"))
        .and_then(|_| if pustaka { nama_ganda(proyek) } else { Ok(()) })
        .and_then(|_| uji());
    if hasil.is_err() {
        c.kembalikan();
    }
    hasil
}

fn atur_berkas(proyek: &Path, p: &Perabot, ya: bool, bab: &str, c: &mut Cadangan) -> std::io::Result<()> {
    let galat = |s: &str| std::io::Error::new(std::io::ErrorKind::InvalidInput, s.to_string());
    if !id_sah(&p.jenis, &p.id) || !["lokasi", "tokoh"].contains(&p.jenis.as_str()) {
        return Err(galat("tandanya tidak dikenal"));
    }
    let tujuan = proyek.join("pustaka").join(&p.jenis).join(format!("{}.js", p.id));
    let gambar = proyek.join("dokumen/gambar").join(format!("{}.jpg", p.id));
    let lama = proyek.join("pustaka/_cadangan").join(&p.jenis);
    // cadangan bernomor urut: <id>.001.js, <id>.002.js
    let mut nomor: Vec<(u32, PathBuf)> = js(&lama).into_iter()
        .filter_map(|f| Some((f.file_stem()?.to_str()?.strip_prefix(&format!("{}.", p.id))?.parse().ok()?, f))).collect();
    nomor.sort();
    if ya {
        if let Ok(s) = fs::read(&tujuan) {
            let n = nomor.last().map_or(1, |x| x.0 + 1);
            c.tulis(&lama.join(format!("{}.{n:03}.js", p.id)), &s)?;
        }
        c.tulis(&tujuan, format!("// {}. {JUDUL}{bab}; contoh pakai di {bab}/adegan.js.\n{}\n", p.nama, p.isi()).as_bytes())?;
        if let Some(b) = p.gambar.strip_prefix("data:image/jpeg;base64,").filter(|_| p.jenis == "lokasi") {
            c.tulis(&gambar, &base64::engine::general_purpose::STANDARD.decode(b).map_err(|_| galat("gambarnya rusak"))?)?;
        }
        return Ok(());
    }
    // yang bukan hasil persetujuan (pustaka bawaan) tidak pernah dihapus
    if !fs::read_to_string(&tujuan)?.lines().next().is_some_and(|x| x.contains(JUDUL)) {
        return Err(galat("ini bagian bawaan pustaka, bukan hasil persetujuan"));
    }
    match nomor.pop() {
        Some((_, f)) => { c.tulis(&tujuan, &fs::read(&f)?)?; c.hapus(&f) }
        None => { c.hapus(&tujuan)?; if p.jenis == "lokasi" { c.hapus(&gambar) } else { Ok(()) } }
    }
}

fn atur_perabot(proyek: &Path, p: &Perabot, ya: bool, pustaka: bool, c: &mut Cadangan) -> std::io::Result<()> {
    let lama = proyek.join("_global/lokasi");
    let di_lama = disetujui(proyek).iter().any(|x| x.sama(p));
    let folder = if pustaka && (ya || !di_lama) { proyek.join("pustaka/perabot") } else { lama.clone() };
    let tujuan = folder.join(berkas(&p.tempat));
    let isi = match fs::read_to_string(&tujuan) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        r => r.unwrap_or_default(),
    };
    let mut blok: Vec<String> = baca(&isi).into_iter().filter(|x| !x.nama.eq_ignore_ascii_case(&p.nama)).map(|x| x.kode).collect();
    if ya {
        blok.push(p.kode.clone());
    }
    if blok.is_empty() { c.hapus(&tujuan)?; } else { c.tulis(&tujuan, (blok.join("\n\n") + "\n").as_bytes())?; }
    if folder == lama { tulis_indeks(proyek, c) } else { Ok(()) }
}

/// Dua fungsi bernama sama akan merusak semua bab berikutnya, karena pustaka digabung menjadi satu skrip.
fn nama_ganda(proyek: &Path) -> Result<(), String> {
    let mut punya: HashMap<String, String> = HashMap::new();
    for sub in ["inti", "tokoh", "perabot", "lokasi"] {
        for f in js(&proyek.join("pustaka").join(sub)) {
            let di = format!("pustaka/{sub}/{}", f.file_name().unwrap_or_default().to_string_lossy());
            for baris in fs::read_to_string(&f).map_err(|e| e.to_string())?.lines() {
                let Some((kata, sisa)) = baris.split_once(' ') else { continue };
                if !["function", "const", "let", "class"].contains(&kata) { continue }
                let nama: String = sisa.trim_start().chars().take_while(|c| c.is_alphanumeric() || "_$".contains(*c)).collect();
                if nama.is_empty() { continue }
                if let Some(lain) = punya.insert(nama.clone(), di.clone()) {
                    return Err(format!("Tidak disimpan: fungsi {nama} ada di {lain} dan {di}. Minta agent memberi nama lain, atau menulis ulang seluruh tempat itu sebagai @lokasi."));
                }
            }
        }
    }
    Ok(())
}

// hanya bagian di antara penanda yang ditulis aplikasi; selebihnya milik pengguna
fn tulis_indeks(proyek: &Path, c: &mut Cadangan) -> std::io::Result<()> {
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
    c.tulis(&indeks, baru.as_bytes())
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
        assert!(atur(d.path(), &[p.clone()], true, "Ch 9", || Ok(())).is_err(), "folder tanpa _global ditolak");
        std::fs::create_dir_all(d.path().join("_global/lokasi")).unwrap();
        std::fs::write(d.path().join("_global/lokasi/INDEKS.md"), "# Indeks\nisi lama\n").unwrap();
        atur(d.path(), &[p.clone()], true, "Ch 9", || Ok(())).unwrap();
        p.kode = p.kode.replace("{}", "{ c.fill(); }");
        atur(d.path(), &[p.clone()], true, "Ch 9", || Ok(())).unwrap();
        let s = disetujui(d.path());
        assert!(s.len() == 1 && s[0].kode == p.kode && berkas(&s[0].tempat) == "kedai_anjing_cokelat.js");
        let indeks = std::fs::read_to_string(d.path().join("_global/lokasi/INDEKS.md")).unwrap();
        assert!(indeks.contains("isi lama") && indeks.matches("Meja bar").count() == 1 && indeks.contains("kedai_anjing_cokelat.js"));
        atur(d.path(), &[p.clone()], false, "Ch 9", || Ok(())).unwrap();
        let indeks = std::fs::read_to_string(d.path().join("_global/lokasi/INDEKS.md")).unwrap();
        assert!(disetujui(d.path()).is_empty() && indeks.contains("isi lama") && !indeks.contains("Meja bar"));
    }

    fn proyek() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        for f in ["_global/lokasi", "pustaka/inti", "pustaka/lokasi"] { std::fs::create_dir_all(d.path().join(f)).unwrap(); }
        std::fs::write(d.path().join("pustaka/inti/20-tokoh.js"), "const CHARS = {\n  dunn: { nama: 'Dunn' },\n};\n").unwrap();
        std::fs::write(d.path().join("pustaka/lokasi/kedai.js"), "function latarKedai(c) {}\n").unwrap();
        d
    }
    const ASET: &str = "// @lokasi toko-jam | Toko Jam\nfunction latarTokoJam(c) {}\n// @perabot Jam | Toko Jam\nfunction jam(c) {}\n// @selesai\n// @selesai-lokasi\n// @tokoh dunn | Dunn Smith\nCHARS.dunn = {};\n// @selesai-tokoh\n// @lokasi kedai | Kedai\nfunction latarKedai(c) { 1; }\n// @selesai-lokasi\n// @lokasi ../jahat | X\nconst a = 1;\n// @selesai-lokasi\n";
    const OK: fn() -> Result<(), String> = || Ok(());
    fn baca_di(d: &Path, f: &str) -> String { std::fs::read_to_string(d.join(f)).unwrap_or_default() }

    #[test]
    fn tempat_dan_tokoh_dibaca_dengan_statusnya() {
        let (d, p) = (proyek(), baca(ASET));
        assert_eq!(p.iter().map(|x| (x.jenis.as_str(), x.id.as_str(), status(d.path(), x))).collect::<Vec<_>>(),
            [("lokasi", "toko-jam", "baru"), ("tokoh", "dunn", "diperbarui"), ("lokasi", "kedai", "diperbarui")]);
        assert_eq!(p[0].kunci(), "lokasi toko-jam | Toko Jam");
        assert!(p[0].kode.contains("@perabot Jam"), "perabot di dalam tempat ikut tempatnya");
    }

    #[test]
    fn disetujui_masuk_pustaka_dan_bisa_dicabut() {
        let (d, mut p) = (proyek(), baca(ASET));
        p[0].gambar = "data:image/jpeg;base64,QUJD".into();
        atur(d.path(), &p, true, "Ch 27", OK).unwrap();
        assert!(p.iter().all(|x| status(d.path(), x) == "disetujui"));
        assert!(baca_di(d.path(), "pustaka/lokasi/toko-jam.js").starts_with("// Toko Jam. Disetujui dari Ch 27"));
        assert_eq!(baca_di(d.path(), "dokumen/gambar/toko-jam.jpg"), "ABC");
        assert_eq!(baca_di(d.path(), "pustaka/_cadangan/lokasi/kedai.001.js"), "function latarKedai(c) {}\n");
        atur(d.path(), &p, false, "Ch 27", OK).unwrap();
        assert_eq!(baca_di(d.path(), "pustaka/lokasi/kedai.js"), "function latarKedai(c) {}\n", "versi lama kembali");
        assert!(!d.path().join("pustaka/lokasi/toko-jam.js").exists() && !d.path().join("dokumen/gambar/toko-jam.jpg").exists());
        assert!(atur(d.path(), &p[2..], false, "Ch 27", OK).is_err() && d.path().join("pustaka/lokasi/kedai.js").exists(), "bawaan tidak terhapus");
    }

    #[test]
    fn yang_merusak_pustaka_dikembalikan() {
        let (d, p) = (proyek(), baca(ASET));
        let kembar = baca("// @perabot Meja | Kantor\nfunction latarKedai(c) {}\n// @selesai");
        assert!(atur(d.path(), &kembar, true, "Ch 27", OK).unwrap_err().contains("latarKedai"));
        assert!(atur(d.path(), &p, true, "Ch 27", || Err("rusak".into())).is_err());
        assert_eq!(baca_di(d.path(), "pustaka/lokasi/kedai.js"), "function latarKedai(c) {}\n");
        assert!(status(d.path(), &kembar[0]) == "baru" && status(d.path(), &p[0]) == "baru" && js(&d.path().join("pustaka/_cadangan/lokasi")).is_empty());
    }
}
