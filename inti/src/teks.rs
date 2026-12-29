//! Pembacaan bab; perilakunya harus sama dengan `ekstrak_xhtml` di aplikasi Python.
use regex::Regex;
use roxmltree::{Document, Node, ParsingOptions};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const EPUB_NS: &str = "http://www.idpf.org/2007/ops";
const NOMOR_DIV: usize = 1_000_000;

#[derive(Debug, serde::Serialize)]
pub struct Blok {
    pub tag: String,
    pub teks: String,
    /// Nomor blok di berkas asli; dipakai untuk menghapus paragraf.
    pub nomor: usize,
}

pub fn bersihkan(teks: &str) -> String {
    let mut s = html_escape::decode_html_entities(teks).replace('\u{a0}', " ");
    for c in ['\u{2060}', '\u{200b}', '\u{200c}', '\u{200d}', '\u{feff}', '\u{ad}', '「', '」', '『', '』', '^'] {
        s = s.replace(c, "");
    }
    s.replace("\\*", "*").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Paragraf yang hanya berisi simbol pemisah (†, ***).
fn pemisah(s: &str) -> bool {
    s.is_empty() || (s.chars().count() <= 40 && !s.chars().any(char::is_alphanumeric))
}

fn semua_teks(n: Node) -> String {
    n.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect()
}

fn baca_xml(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path)
        .map(|s| s.trim_start_matches('\u{feff}').to_string())
        .map_err(|e| format!("Gagal membaca {}: {e}", path.display()))
}

fn urai(s: &str) -> Result<Document<'_>, String> {
    let opsi = ParsingOptions { allow_dtd: true, ..Default::default() };
    Document::parse_with_options(s, opsi).map_err(|e| format!("XML rusak: {e}"))
}

/// ({stem: judul Inggris}, {stem: volume}) dari daftar isi EPUB asli; kosong bila tidak ada.
#[derive(Default)]
pub struct DaftarIsi {
    pub judul: HashMap<String, String>,
    pub volume: HashMap<String, String>,
}

pub fn daftar_isi(nav: &Path) -> DaftarIsi {
    fn anak<'a, 'b>(n: Node<'a, 'b>, nama: &str) -> Option<Node<'a, 'b>> {
        n.children().find(|c| c.tag_name().name() == nama)
    }
    fn telusuri(ol: Node, vol: &str, hasil: &mut DaftarIsi) {
        for li in ol.children().filter(|c| c.is_element()) {
            let Some(a) = anak(li, "a") else { continue };
            let sub = anak(li, "ol");
            let teks = bersihkan(&semua_teks(a));
            let milik = if !vol.is_empty() { vol.to_string() } else if sub.is_some() { teks.clone() } else { String::new() };
            let href = a.attribute("href").unwrap_or("").split('#').next().unwrap_or("");
            let stem = Path::new(href).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            hasil.judul.insert(stem.clone(), teks);
            hasil.volume.insert(stem, milik.clone());
            if let Some(sub) = sub {
                telusuri(sub, &milik, hasil);
            }
        }
    }
    let mut hasil = DaftarIsi::default();
    let Ok(s) = baca_xml(nav) else { return hasil };
    let Ok(dok) = urai(&s) else { return hasil };
    if let Some(ol) = dok.descendants().find(|n| n.tag_name().name() == "nav").and_then(|n| anak(n, "ol")) {
        telusuri(ol, "", &mut hasil);
    }
    hasil
}

/// Judul buku dari content.opf.
pub fn judul_novel(opf: &Path) -> Option<String> {
    let s = baca_xml(opf).ok()?;
    let dok = urai(&s).ok()?;
    let el = dok.descendants().find(|n| n.tag_name().name() == "title")?;
    Some(bersihkan(el.text().unwrap_or("")))
}

fn tanpa_nomor(n: Node) -> String {
    n.children()
        .map(|c| {
            if c.is_text() {
                c.text().unwrap_or("").to_string()
            } else if c.is_element() && c.attribute((EPUB_NS, "type")) != Some("noteref") {
                tanpa_nomor(c)
            } else {
                String::new()
            }
        })
        .collect()
}

/// %20 dan sejenisnya di src/href.
pub fn url_asli(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub struct Bab {
    pub judul: String,
    /// Blok yang tampil di layar Baca.
    pub blok: Vec<Blok>,
    /// Blok untuk suara dan video: tanpa catatan kaki dan catatan penulis.
    pub suara: Vec<Blok>,
    /// Gambar yang ada di berkas bab (atau di media EPUB asli), untuk akhir video.
    pub gambar: Vec<PathBuf>,
}

/// `inggris`: judul dari daftar isi asli. `dihapus`: (nomor blok, teks) yang dibuang pengguna.
pub fn ekstrak(path: &Path, inggris: Option<&str>, dihapus: &[(usize, String)]) -> Result<Bab, String> {
    let s = baca_xml(path)?;
    let dok = urai(&s)?;
    let akar = dok.root_element();
    let body = akar.descendants().find(|n| n.tag_name().name() == "body").unwrap_or(akar);
    // (tag, teks, nomor)
    let mut blok: Vec<(String, String, usize)> = Vec::new();
    let mut suara: Vec<(String, String, usize)> = Vec::new();

    fn jalan(n: Node, di_catatan: bool, blok: &mut Vec<(String, String, usize)>, suara: &mut Vec<(String, String, usize)>) {
        let t = n.tag_name().name();
        if matches!(t, "head" | "figcaption" | "style" | "script") {
            return;
        }
        let di_catatan = di_catatan || matches!(n.attribute((EPUB_NS, "type")), Some("footnotes" | "footnote"));
        // div tanpa paragraf di dalamnya diperlakukan sebagai paragraf
        // shortcut: teks lepas di div yang juga berisi p tetap terlewat; tangani bila ada EPUB seperti itu
        let div = t == "div" && !n.descendants().skip(1).any(|d| matches!(d.tag_name().name(), "h1" | "h2" | "p" | "div" | "figcaption" | "style" | "script"));
        if div || matches!(t, "h1" | "h2" | "p") {
            let s = bersihkan(&semua_teks(n));
            if !pemisah(&s) {
                let tag = if div { "p" } else { t };
                // nomor div terpisah, supaya catatan hapus lama (nomor h1/h2/p) tidak bergeser
                let nomor = blok.iter().filter(|b| (b.2 >= NOMOR_DIV) == div).count() + if div { NOMOR_DIV } else { 0 };
                blok.push((tag.to_string(), s, nomor));
                let ucap = bersihkan(&tanpa_nomor(n));
                if !di_catatan && !pemisah(&ucap) {
                    suara.push((tag.to_string(), ucap, nomor));
                }
            }
            return;
        }
        for c in n.children().filter(|c| c.is_element()) {
            jalan(c, di_catatan, blok, suara);
        }
    }
    jalan(body, false, &mut blok, &mut suara);

    let catatan = Regex::new(r"(?i)^(Catatan (Penulis|Penerjemah|TL)|TL Catatan|TL Note|Author's Note)\s*:").unwrap();
    if let Some(i) = suara.iter().position(|(_, s, _)| catatan.is_match(s)) {
        suara.truncate(i);
    }
    if let Some(asli) = inggris.filter(|a| !a.is_empty()) {
        let i = blok.iter().position(|b| b.0 == "h2").or_else(|| blok.iter().position(|b| b.0 == "h1"));
        if let Some(i) = i {
            for x in suara.iter_mut().filter(|x| x.2 == blok[i].2) {
                x.1 = asli.to_string();
            }
            blok[i].1 = asli.to_string();
        }
    }
    // nomor dicocokkan dengan teksnya, jadi catatan lama tidak menghapus paragraf yang salah
    let buang = |n: usize| dihapus.iter().any(|(d, t)| *d == n && blok.iter().any(|b| b.2 == n && &b.1 == t));
    let suara = suara.iter().filter(|x| !buang(x.2)).map(|x| Blok { tag: x.0.clone(), teks: x.1.clone(), nomor: x.2 }).collect();
    let tampil: Vec<Blok> = blok
        .iter()
        .filter(|b| !buang(b.2))
        .map(|b| Blok { tag: b.0.clone(), teks: b.1.clone(), nomor: b.2 })
        .collect();
    let judul = ["h2", "h1"]
        .iter()
        .find_map(|t| tampil.iter().find(|b| b.tag == *t).map(|b| b.teks.clone()))
        .unwrap_or_else(|| path.file_stem().unwrap_or_default().to_string_lossy().into_owned());
    // hasil terjemahan menunjuk ../media/ yang hanya ada di EPUB asli
    let induk = path.parent().unwrap_or(Path::new("."));
    let media = induk.parent().unwrap_or(induk).join("epub_en/EPUB/media");
    let mut gambar = Vec::new();
    for el in akar.descendants().filter(|n| matches!(n.tag_name().name(), "img" | "image")) {
        let Some(src) = el.attributes().find(|a| matches!(a.name(), "src" | "href")).map(|a| url_asli(a.value())) else { continue };
        let calon = [Some(induk.join(&src)), Path::new(&src).file_name().map(|n| media.join(n))];
        if let Some(ada) = calon.into_iter().flatten().find(|c| !src.is_empty() && c.is_file()) {
            if !gambar.contains(&ada) {
                gambar.push(ada);
            }
        }
    }
    Ok(Bab { judul, blok: tampil, suara, gambar })
}

#[cfg(test)]
#[test]
fn div_dibaca_tanpa_menggeser_nomor() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("a.xhtml");
    std::fs::write(&p, "<html><body><div><h2>Bab</h2><div>Dalam <span>div</span>.</div><p>Satu.</p><p>Dua.</p></div></body></html>").unwrap();
    let bab = ekstrak(&p, None, &[(2, "Dua.".into())]).unwrap();
    let tampil: Vec<_> = bab.blok.iter().map(|b| (b.teks.as_str(), b.nomor)).collect();
    assert_eq!(tampil, [("Bab", 0), ("Dalam div.", NOMOR_DIV), ("Satu.", 1)]);
    assert_eq!(bab.suara.len(), 3);
}
