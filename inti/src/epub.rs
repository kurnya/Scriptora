//! Impor novel dari EPUB (dianggap sudah berbahasa Indonesia) menjadi proyek dengan susunan yang sama.
use crate::proyek::{self, Info, Tampilan};
use crate::teks::{bersihkan, url_asli};
use roxmltree::{Document, Node, ParsingOptions};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

type Arsip = zip::ZipArchive<File>;

/// Batas per berkas di dalam EPUB, supaya berkas rusak atau berbahaya tidak menghabiskan memori.
const MAKS_BERKAS: u64 = 50 << 20;

fn isi(z: &mut Arsip, nama: &str) -> Result<Vec<u8>, String> {
    let f = z.by_name(nama).map_err(|_| format!("EPUB tidak lengkap: {nama} tidak ada."))?;
    let mut out = Vec::new();
    f.take(MAKS_BERKAS + 1).read_to_end(&mut out).map_err(|e| format!("Gagal membaca {nama}: {e}"))?;
    if out.len() as u64 > MAKS_BERKAS {
        return Err(format!("Berkas di dalam EPUB terlalu besar: {nama}"));
    }
    Ok(out)
}

/// XHTML di EPUB sering memakai &nbsp; dan sejenisnya, yang tidak dikenal pembaca XML.
fn teks_xml(z: &mut Arsip, nama: &str) -> Result<String, String> {
    let s = String::from_utf8_lossy(&isi(z, nama)?).trim_start_matches('\u{feff}').to_string();
    let re = regex::Regex::new(r"&[a-zA-Z][a-zA-Z0-9]*;").unwrap();
    Ok(re
        .replace_all(&s, |c: &regex::Captures| match &c[0] {
            x @ ("&amp;" | "&lt;" | "&gt;" | "&quot;" | "&apos;") => x.to_string(),
            x => html_escape::decode_html_entities(x).into_owned(),
        })
        .into_owned())
}

fn urai(s: &str) -> Result<Document<'_>, String> {
    Document::parse_with_options(s, ParsingOptions { allow_dtd: true, ..Default::default() }).map_err(|e| format!("XML rusak: {e}"))
}

/// Gabungkan href relatif dengan folder berkas yang menyebutnya (tanpa fragmen).
fn gabung(dasar: &str, href: &str) -> String {
    let mut bagian: Vec<&str> = dasar.split('/').collect();
    bagian.pop();
    let href = url_asli(href.split('#').next().unwrap_or(""));
    for x in href.split('/') {
        match x {
            "" | "." => {}
            ".." => {
                bagian.pop();
            }
            x => bagian.push(x),
        }
    }
    bagian.join("/")
}

/// Gambar dinamai menurut jalur lengkapnya, supaya `bab1/a.jpg` dan `bab2/a.jpg` tidak saling timpa.
fn nama_gambar(jalur: &str) -> String {
    jalur.replace(['/', '\\', '%'], "_")
}

/// Arahkan src/href gambar di satu bab ke nama barunya.
fn arahkan_gambar(s: &str, dok: &Document, jalur: &str) -> String {
    let mut out = s.to_string();
    let gambar: Vec<_> = dok
        .descendants()
        .filter(|n| matches!(n.tag_name().name(), "img" | "image"))
        .filter_map(|n| n.attributes().find(|a| matches!(a.name(), "src" | "href")))
        .collect();
    // dari belakang, supaya posisi yang di depan tidak bergeser
    for a in gambar.iter().rev() {
        out.replace_range(a.range_value(), &lolos(&format!("../media/{}", nama_gambar(&gabung(jalur, a.value())))));
    }
    out
}

fn lolos(s: &str) -> String {
    html_escape::encode_double_quoted_attribute(s).into_owned()
}

fn teks_node(n: Node) -> String {
    bersihkan(&n.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect::<String>())
}

/// (judul, href, anak) dari daftar isi EPUB 3 (nav) atau EPUB 2 (ncx).
struct Butir {
    judul: String,
    berkas: String,
    anak: Vec<Butir>,
}

fn dari_ol(ol: Node, dasar: &str) -> Vec<Butir> {
    ol.children()
        .filter(|c| c.tag_name().name() == "li")
        .map(|li| {
            let a = li.children().find(|c| matches!(c.tag_name().name(), "a" | "span"));
            Butir {
                judul: a.map(teks_node).unwrap_or_default(),
                berkas: a.and_then(|a| a.attribute("href")).map(|h| gabung(dasar, h)).unwrap_or_default(),
                anak: li.children().find(|c| c.tag_name().name() == "ol").map(|o| dari_ol(o, dasar)).unwrap_or_default(),
            }
        })
        .collect()
}

fn dari_ncx(n: Node, dasar: &str) -> Vec<Butir> {
    n.children()
        .filter(|c| c.tag_name().name() == "navPoint")
        .map(|p| Butir {
            judul: p.children().find(|c| c.tag_name().name() == "navLabel").map(teks_node).unwrap_or_default(),
            berkas: p
                .children()
                .find(|c| c.tag_name().name() == "content")
                .and_then(|c| c.attribute("src"))
                .map(|h| gabung(dasar, h))
                .unwrap_or_default(),
            anak: dari_ncx(p, dasar),
        })
        .collect()
}

fn tulis_ol(butir: &[Butir], stem: &HashMap<String, String>, sudah: &mut Vec<String>) -> String {
    let mut out = String::new();
    for b in butir {
        let anak = tulis_ol(&b.anak, stem, sudah);
        let s = stem.get(&b.berkas).filter(|s| !sudah.contains(s)).cloned();
        if let Some(s) = &s {
            sudah.push(s.clone());
        }
        // judul bagian tanpa halaman sendiri tetap dicatat agar anak-anaknya terkelompok
        if s.is_some() || !anak.is_empty() {
            let href = s.map(|s| format!("{s}.xhtml")).unwrap_or_default();
            let sub = if anak.is_empty() { anak } else { format!("<ol>{anak}</ol>") };
            out.push_str(&format!("<li><a href=\"{href}\">{}</a>{sub}</li>", lolos(&b.judul)));
        }
    }
    out
}

/// Mengembalikan id proyek. Proyek dengan nama sama tidak ditimpa.
pub fn impor(epub: &Path, akar: &Path) -> Result<String, String> {
    let mut z = zip::ZipArchive::new(File::open(epub).map_err(|e| format!("Tidak bisa membuka EPUB: {e}"))?)
        .map_err(|e| format!("Bukan EPUB yang sah: {e}"))?;
    let wadah = teks_xml(&mut z, "META-INF/container.xml")?;
    let opf = urai(&wadah)?
        .descendants()
        .find(|n| n.tag_name().name() == "rootfile")
        .and_then(|n| n.attribute("full-path"))
        .ok_or("EPUB tidak lengkap: paket tidak ditemukan.")?
        .to_string();
    let isi_opf = teks_xml(&mut z, &opf)?;
    let dok = urai(&isi_opf)?;
    let cari = |nama: &str| dok.descendants().find(|n| n.tag_name().name() == nama).and_then(|n| n.text()).map(bersihkan);
    let nama = cari("title").filter(|n| !n.is_empty()).ok_or("EPUB ini tidak punya judul.")?;
    let penulis = cari("creator").unwrap_or_default();
    let id: String = nama.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(80).collect::<String>().trim().into();
    let tujuan = proyek::folder(akar, &id)?;
    if tujuan.exists() {
        return Err(format!("Proyek \"{id}\" sudah ada."));
    }

    // id -> (jalur di zip, jenis, properties)
    let berkas: HashMap<&str, (String, &str, &str)> = dok
        .descendants()
        .filter(|n| n.tag_name().name() == "item")
        .filter_map(|n| {
            let jalur = gabung(&opf, n.attribute("href")?);
            Some((n.attribute("id")?, (jalur, n.attribute("media-type").unwrap_or(""), n.attribute("properties").unwrap_or(""))))
        })
        .collect();
    let spine: Vec<&str> = dok.descendants().filter(|n| n.tag_name().name() == "itemref").filter_map(|n| n.attribute("idref")).collect();

    let nav = berkas.values().find(|b| b.2.split_whitespace().any(|p| p == "nav")).map(|b| b.0.clone());
    let ncx = berkas.values().find(|b| b.1 == "application/x-dtbncx+xml").map(|b| b.0.clone());
    let mut daftar_isi = Vec::new();
    if let Some(nav) = &nav {
        let s = teks_xml(&mut z, nav)?;
        if let Ok(d) = urai(&s) {
            let toc = d.descendants().find(|n| n.tag_name().name() == "nav");
            if let Some(ol) = toc.and_then(|n| n.children().find(|c| c.tag_name().name() == "ol")) {
                daftar_isi = dari_ol(ol, nav);
            }
        }
    }
    if daftar_isi.is_empty() {
        if let Some(ncx) = &ncx {
            let s = teks_xml(&mut z, ncx)?;
            if let Some(peta) = urai(&s)?.descendants().find(|n| n.tag_name().name() == "navMap") {
                daftar_isi = dari_ncx(peta, ncx);
            }
        }
    }

    let sementara = akar.join(format!("{id}.sedang"));
    let _ = fs::remove_dir_all(&sementara);
    let g = |e: std::io::Error| format!("Gagal menulis proyek: {e}");
    let (hasil, epub_en) = (sementara.join("hasil"), sementara.join("epub_en/EPUB"));
    fs::create_dir_all(&hasil).map_err(g)?;
    fs::create_dir_all(epub_en.join("media")).map_err(g)?;

    let mut stem: HashMap<String, String> = HashMap::new();
    for idref in &spine {
        let Some((jalur, jenis, prop)) = berkas.get(idref) else { continue };
        if !jenis.contains("html") || prop.split_whitespace().any(|p| p == "nav") {
            continue;
        }
        let s = teks_xml(&mut z, jalur)?;
        let bab = urai(&s).map_err(|e| format!("{jalur}: {e}"))?;
        let ada_isi = bab.descendants().any(|n| {
            matches!(n.tag_name().name(), "img" | "image") || (matches!(n.tag_name().name(), "h1" | "h2" | "p" | "div") && !teks_node(n).is_empty())
        });
        if !ada_isi {
            continue;
        }
        let nomor = format!("ch{:03}", stem.len() + 1);
        fs::write(hasil.join(format!("{nomor}.xhtml")), arahkan_gambar(&s, &bab, jalur)).map_err(g)?;
        stem.insert(jalur.clone(), nomor);
    }
    if stem.is_empty() {
        return Err("Tidak ada bab berisi teks di EPUB ini.".into());
    }
    for (jalur, jenis, _) in berkas.values() {
        if jenis.starts_with("image/") {
            // pemisah folder diganti, jadi jalur "../" di zip tidak bisa keluar folder
            fs::write(epub_en.join("media").join(nama_gambar(jalur)), isi(&mut z, jalur)?).map_err(g)?;
        }
    }
    let ol = tulis_ol(&daftar_isi, &stem, &mut Vec::new());
    fs::write(epub_en.join("nav.xhtml"), format!("<html xmlns=\"http://www.w3.org/1999/xhtml\"><body><nav><ol>{ol}</ol></nav></body></html>"))
        .map_err(g)?;
    fs::write(epub_en.join("content.opf"), format!("<package><metadata><title>{}</title></metadata></package>", lolos(&nama))).map_err(g)?;
    let info = Info { awalan: nama.to_uppercase(), penulis, nama, tampilan: Tampilan::default(), deskripsi: None };
    proyek::simpan_info(&sementara, &info)?;
    fs::rename(&sementara, &tujuan).map_err(g)?;
    Ok(id)
}

#[cfg(test)]
mod uji {
    use super::*;
    use std::io::Write;

    #[test]
    fn impor_epub_kecil() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("a.epub");
        let mut z = zip::ZipWriter::new(File::create(&p).unwrap());
        let mut tulis = |n: &str, s: &str| {
            z.start_file(n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(s.as_bytes()).unwrap();
        };
        tulis("META-INF/container.xml", r#"<container><rootfiles><rootfile full-path="O/p.opf"/></rootfiles></container>"#);
        tulis("O/p.opf", r#"<package><metadata><title>Novel: Uji</title><creator>Saya</creator></metadata><manifest>
            <item id="n" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
            <item id="a" href="t/a%201.xhtml" media-type="application/xhtml+xml"/>
            <item id="k" href="t/kosong.xhtml" media-type="application/xhtml+xml"/>
            <item id="g" href="img/x.png" media-type="image/png"/><item id="h" href="t/x.png" media-type="image/png"/></manifest>
            <spine><itemref idref="n"/><itemref idref="k"/><itemref idref="a"/></spine></package>"#);
        tulis("O/nav.xhtml", r#"<html><body><nav><ol><li><span>Volume 1: Awal</span><ol><li><a href="t/a%201.xhtml#x">Chapter 1 - Mula</a></li></ol></li></ol></nav></body></html>"#);
        tulis("O/t/a 1.xhtml", r#"<html><body><h2>Bab 1</h2><p>Halo&nbsp;dunia &amp; kamu.</p><img src="../img/x.png"/><img src="x.png"/></body></html>"#);
        tulis("O/t/kosong.xhtml", "<html><body><p> </p></body></html>");
        tulis("O/img/x.png", "png");
        tulis("O/t/x.png", "lain");
        z.finish().unwrap();

        let akar = t.path().join("proyek");
        let id = impor(&p, &akar).unwrap();
        assert_eq!(id, "Novel Uji");
        let dir = akar.join(&id);
        let bab = proyek::daftar_bab(&dir);
        assert_eq!(bab.len(), 1);
        assert_eq!((bab[0].judul.as_str(), bab[0].vol.as_str()), ("Chapter 1 - Mula", "Volume 1: Awal"));
        let b = proyek::baca_bab(&dir, "ch001").unwrap();
        assert_eq!(b.blok[1].teks, "Halo dunia & kamu.");
        let isi: Vec<_> = b.gambar.iter().map(|g| fs::read_to_string(g).unwrap()).collect();
        assert_eq!(isi, ["png", "lain"]);
        assert!(impor(&p, &akar).unwrap_err().contains("sudah ada"));
        // hapus paragraf lalu pulihkan
        proyek::hapus_blok(&dir, "ch001", 1, Some(b.blok[1].teks.clone())).unwrap();
        assert_eq!(proyek::baca_bab(&dir, "ch001").unwrap().blok.len(), 1);
        proyek::hapus_blok(&dir, "ch001", 0, None).unwrap();
        assert_eq!(proyek::baca_bab(&dir, "ch001").unwrap().blok.len(), 2);
    }
}
