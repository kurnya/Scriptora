//! Naskah cerita per bab untuk animasi: narasi, adegan, dan tokoh, dari model teks Gemini.
use serde::{Deserialize, Serialize};

// daftar tetap, supaya gerakan yang sudah dibuat bisa dipakai ulang
pub const GERAKAN: &str = "diam, bicara, kaget, menoleh, menunjuk, berpikir, berjalan, duduk";
pub const EKSPRESI: &str = "biasa, senang, kaget, sedih";

// suara Gemini TTS di AI Studio beserta sifatnya, supaya model memilih sesuai gender dan watak tokoh
const SUARA_PRIA: &str = "Achird (friendly), Algenib (gravelly), Algieba (smooth), Alnilam (firm), Charon (informative), \
    Enceladus (breathy), Fenrir (excitable), Iapetus (clear), Orus (firm), Puck (upbeat), Rasalgethi (informative), \
    Sadachbia (lively), Sadaltager (knowledgeable), Schedar (even), Umbriel (easy-going), Zubenelgenubi (casual)";
const SUARA_WANITA: &str = "Achernar (soft), Aoede (breezy), Autonoe (bright), Callirrhoe (easy-going), Despina (smooth), \
    Erinome (clear), Gacrux (mature), Kore (firm), Laomedeia (upbeat), Leda (youthful), Pulcherrima (forward), \
    Sulafat (warm), Vindemiatrix (gentle), Zephyr (bright)";

/// Nama suara dengan ejaan resmi; `None` kalau model mengarang nama.
fn suara_sah(nama: &str) -> Option<&'static str> {
    SUARA_PRIA.split(',').chain(SUARA_WANITA.split(',')).filter_map(|s| s.split_whitespace().next())
        .find(|s| s.eq_ignore_ascii_case(nama.trim()))
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Tokoh {
    pub nama: String,
    /// Ciri kepala tokoh atau isi tempat, bahan prompt gambar. Latar memakai bentuk yang sama.
    pub ciri: String,
    /// Nama suara AI Studio untuk tokoh ini. Kalau kosong diisi saran model; pilihan pengguna tidak ditimpa.
    pub suara: String,
    /// Kamus karakter: satu atribut per baris, "jenis: rincian" (rambut, syal, topi, jas, barang, ...).
    #[serde(deserialize_with = "baris_atribut")]
    pub atribut: String,
    /// Nama lain bekas entri yang digabung ke sini, satu per baris.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub alias: String,
}

/// Nama utama atau salah satu nama lamanya (huruf besar-kecil dianggap sama).
pub fn cocok(t: &Tokoh, nama: &str) -> bool {
    let nama = nama.trim();
    std::iter::once(t.nama.as_str()).chain(t.alias.lines()).any(|x| x.trim().eq_ignore_ascii_case(nama))
}

// nama utama didahulukan daripada alias
fn letak(semua: &[Tokoh], nama: &str) -> Option<usize> {
    semua.iter().position(|t| t.nama.trim().eq_ignore_ascii_case(nama.trim())).or_else(|| semua.iter().position(|t| cocok(t, nama)))
}

/// Entri `dari` dilebur ke `ke`: isian tujuan menang, yang kosong diisi, nama lama jadi alias.
pub fn satukan(semua: &mut Vec<Tokoh>, dari: &str, ke: &str) -> bool {
    let (Some(a), Some(b)) = (semua.iter().position(|t| t.nama == dari), semua.iter().position(|t| t.nama == ke)) else { return false };
    if a == b {
        return false;
    }
    let lama = semua[a].clone();
    let t = &mut semua[b];
    if t.ciri.trim().is_empty() {
        t.ciri = lama.ciri;
    }
    if t.suara.is_empty() {
        t.suara = lama.suara;
    }
    gabung_atribut(&mut t.atribut, &lama.atribut);
    for n in std::iter::once(lama.nama.as_str()).chain(lama.alias.lines()) {
        if !cocok(t, n) {
            if !t.alias.is_empty() {
                t.alias.push('\n');
            }
            t.alias.push_str(n);
        }
    }
    semua.remove(a);
    true
}

/// Naskah lama masih menyebut nama yang sudah digabung: diganti nama utamanya (tidak disimpan).
pub fn pakai_nama_utama(c: &mut Cerita, tokoh: &[Tokoh], latar: &[Tokoh]) {
    let ganti = |n: &mut String, semua: &[Tokoh]| {
        if let Some(i) = letak(semua, n).filter(|_| !n.trim().is_empty()) {
            n.clone_from(&semua[i].nama);
        }
    };
    for a in &mut c.adegan {
        ganti(&mut a.latar, latar);
        ganti(&mut a.pembicara, tokoh);
        a.tokoh.iter_mut().for_each(|p| ganti(&mut p.nama, tokoh));
    }
    c.tokoh.iter_mut().for_each(|t| ganti(&mut t.nama, tokoh));
    c.latar.iter_mut().for_each(|t| ganti(&mut t.nama, latar));
}

/// Model kadang mengirim daftar, bukan satu teks; keduanya diterima supaya naskahnya tidak gagal.
fn baris_atribut<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match serde_json::Value::deserialize(d)? {
        serde_json::Value::String(s) => s,
        serde_json::Value::Array(a) => a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    })
}

/// Jenis yang belum ada ditambahkan; jenis yang sudah ada dibiarkan.
fn gabung_atribut(lama: &mut String, baru: &str) {
    let jenis = |b: &str| b.split(':').next().unwrap_or_default().trim().to_lowercase();
    let mut baris: Vec<String> = lama.lines().map(str::trim).filter(|b| !b.is_empty()).map(String::from).collect();
    for b in baru.split(['\n', ';']).map(|b| b.trim().trim_start_matches("- ")).filter(|b| !b.is_empty()) {
        if !baris.iter().any(|x| jenis(x) == jenis(b)) {
            baris.push(b.into());
        }
    }
    *lama = baris.join("\n");
}

/// Tempelan tidak menimpa: rincian lain untuk jenis yang sama disimpan sebagai "jenis 2", "jenis 3", ...
fn tambah_atribut(lama: &mut String, baris: &str) -> bool {
    let Some((jenis, rincian)) = baris.split_once(':') else { return false };
    let (jenis, rincian) = (jenis.trim(), rincian.trim());
    if jenis.is_empty() || rincian.is_empty() {
        return false;
    }
    let dasar = |j: &str| j.trim().trim_end_matches(|c: char| c.is_ascii_digit()).trim().to_lowercase();
    let sejenis: Vec<(String, String)> = lama.lines().filter_map(|b| b.split_once(':'))
        .filter(|(j, _)| dasar(j) == dasar(jenis)).map(|(j, r)| (j.trim().to_lowercase(), r.trim().to_lowercase())).collect();
    if sejenis.iter().any(|(_, r)| *r == rincian.to_lowercase()) {
        return false;
    }
    let mut nama = jenis.to_string();
    let mut i = 1;
    while sejenis.iter().any(|(j, _)| *j == nama.to_lowercase()) {
        i += 1;
        nama = format!("{} {i}", dasar(jenis));
    }
    if !lama.is_empty() {
        lama.push('\n');
    }
    lama.push_str(&format!("{nama}: {rincian}"));
    true
}

/// Templat {"kamus":[{"nama":"","atribut":["jenis: rincian"]}]} dari jawaban Claude; teks di sekitarnya diabaikan.
/// `None` kalau tidak ada JSON kamus yang terbaca.
pub fn tambah_kamus(lama: &mut Vec<Tokoh>, teks: &str) -> Option<usize> {
    let mulai = teks.find("\"kamus\"").and_then(|i| teks[..i].rfind('{'))?;
    let v = serde_json::Deserializer::from_str(&teks[mulai..]).into_iter::<serde_json::Value>().next()?.ok()?;
    let mut n = 0;
    for baru in Vec::<Tokoh>::deserialize(&v["kamus"]).ok()? {
        let nama = baru.nama.trim();
        if nama.is_empty() || !baru.atribut.contains(':') {
            continue;
        }
        gabung(lama, &[Tokoh { nama: nama.into(), ..Default::default() }]);
        if let Some(t) = letak(lama, nama).map(|i| &mut lama[i]) {
            n += baru.atribut.lines().filter(|b| tambah_atribut(&mut t.atribut, b.trim())).count();
        }
    }
    Some(n)
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Peran {
    pub nama: String,
    pub ekspresi: String,
    pub gerakan: String,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Adegan {
    /// Kalimat yang dibacakan.
    pub narasi: String,
    /// Kosong = narator; selain itu nama tokoh yang mengucapkannya.
    pub pembicara: String,
    /// Gaya bicara tokoh itu (bahasa Inggris); narator memakai `Cerita::gaya`.
    pub gaya: String,
    pub latar: String,
    pub tokoh: Vec<Peran>,
    /// Peragaan yang terlihat di layar, bahan prompt animasi.
    pub aksi: String,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Cerita {
    pub tokoh: Vec<Tokoh>,
    pub latar: Vec<Tokoh>,
    /// Gaya bicara narator untuk kolom Style di AI Studio.
    pub gaya: String,
    pub adegan: Vec<Adegan>,
    /// Keadaan di akhir bab, titik sambung bab berikutnya.
    pub cekpoin: String,
}

/// Titik akhir cerita. Naskah lama tanpa cekpoin: diambil dari adegan terakhir yang punya peragaan.
pub fn cekpoin(c: &Cerita) -> String {
    if !c.cekpoin.trim().is_empty() {
        return c.cekpoin.trim().into();
    }
    c.adegan.iter().rev().find(|a| !a.aksi.trim().is_empty())
        .map(|a| format!("Tempat: {}. {}", a.latar.trim(), a.aksi.trim())).unwrap_or_default()
}

pub fn susun_prompt(judul: &str, teks: &str, lama: &[Tokoh], tempat: &[Tokoh], sebelum: &str) -> String {
    let sambung = if sebelum.is_empty() {
        String::new()
    } else {
        format!("Cerita ini bersambung. Bab sebelumnya berakhir di titik ini: {sebelum}\n\
                 Adegan pertama melanjutkan dari titik itu (tempat, posisi tokoh, pakaian, dan barang yang sama), \
                 kecuali teks bab ini jelas memulai di tempat atau waktu lain; kalau begitu, perlihatkan perpindahannya. \
                 Jangan menceritakan ulang bab sebelumnya dan jangan menambah kejadian.\n")
    };
    let dikenal = lama.iter()
        .map(|t| if t.atribut.trim().is_empty() { t.nama.clone() } else { format!("{} [{}]", t.nama, t.atribut.trim().replace('\n', "; ")) })
        .collect::<Vec<_>>().join(", ");
    let terpakai = lama.iter().filter(|t| !t.suara.is_empty()).map(|t| format!("{} = {}", t.nama, t.suara))
        .collect::<Vec<_>>().join(", ");
    let tempat = tempat.iter().map(|t| format!("{} ({})", t.nama, t.ciri)).collect::<Vec<_>>().join("; ");
    format!("Adaptasi satu bab novel ini menjadi naskah video pendek dalam bahasa Indonesia, diceritakan oleh narator \
             dari sudut pandang orang ketiga, dengan kalimatmu sendiri: \
             ceritakan apa yang dialami para tokoh dengan menyebut namanya. Jangan pernah menyapa penonton sebagai tokoh \
             (jangan pakai \"kamu\" untuk tokoh cerita). Narasi seluruhnya 350 sampai 400 kata (sekitar 2 menit 45 detik), \
             dibuka dengan kalimat yang memancing rasa penasaran. Pecah menjadi adegan 1 atau 2 kalimat. Satu adegan hanya satu tempat, satu waktu, dan satu kejadian utama: begitu tempat atau waktu berganti, \
             mulai adegan baru dengan latarnya sendiri (berangkat, di dalam kendaraan, dan tiba adalah adegan terpisah). Jangan menambah kejadian \
             yang tidak ada di teks. Hindari gambaran luka, darah, atau cara menyakiti diri secara rinci.\n\
             Untuk tiap adegan tulis nama latar (tempat). Latar yang sudah ada: {tempat}. Kalau tempatnya sama atau mirip, \
             pakai nama itu persis; buat nama baru hanya untuk tempat yang benar-benar berbeda, dan sesedikit mungkin. \
             Di daftar latar, gambarkan tiap tempat secara rinci dalam 3 sampai 5 kalimat sesuai teks dan zaman ceritanya: \
             jenis tempat, waktu dan cahaya, dinding dan lantai, 5 sampai 8 benda khas beserta letak (kiri, tengah, kanan, belakang), \
             bahan, dan warnanya, serta orang lain atau kegiatan di sana. Untuk tiap tokoh yang tampak pilih ekspresi dari: {EKSPRESI}; \
             dan gerakan dari: {GERAKAN}.\n\
             Di \"aksi\" tiap adegan tulis 1 sampai 3 kalimat tentang apa yang TERLIHAT di layar, mencakup SEMUA kejadian dalam narasi adegan itu, berurutan: siapa masuk dari mana, \
             berjalan ke mana, menyentuh atau memakai apa (sebut bentuk benda pentingnya), ekspresinya, apa yang disorot kamera, \
             dan berakhir di posisi mana. Tulis setiap langkah antaranya, \
             contoh: \"Melissa membuka pintu, melangkah masuk, lalu berjalan mendekati Klein dengan wajah khawatir dan berhenti di sampingnya\" \
             atau \"Klein berjalan ke kereta kuda yang sedang berhenti, naik lewat pintunya, lalu kereta itu berjalan\". \
             Aksi adegan berikutnya melanjutkan posisi terakhir; pindah tempat harus didahului keluar atau berangkat. \
             Tokoh berdiri di lantai, di samping perabot, tidak di atas atau menimpanya. Aksi hanya memperjelas kejadian di teks, bukan menambah cerita.\n\
             Di daftar tokoh, tulis ciri kepala tiap tokoh (bentuk dan warna rambut, mata, topi, kacamata, kumis) sesuai teks. \
             Pakai nama yang sama persis untuk tokoh yang sudah dikenal (dalam kurung siku = kamus atributnya): {dikenal}\n\
             Di \"suara\" tiap tokoh sarankan satu suara yang cocok dengan gender, usia, dan wataknya. \
             Suara pria: {SUARA_PRIA}. Suara wanita: {SUARA_WANITA}. Jangan pakai Charon (suara narator). \
             Usahakan tiap tokoh berbeda; suara yang sudah dipakai: {terpakai}\n\
             Di \"atribut\" tiap tokoh tulis satu teks berisi rambut, pakaian, aksesori, dan barang yang dipakainya di bab ini, \
             bentuknya \"jenis: rincian\" dipisah titik koma (contoh jenis: rambut, mata, syal, topi, jas, barang jam saku). \
             Untuk tokoh yang sudah dikenal, tulis HANYA atribut baru yang belum ada di kamusnya; kalau tidak ada, kosongkan.\n\
             Narasi akan dibacakan Gemini TTS apa adanya: jangan tulis judul, nomor, atau petunjuk di dalamnya. \
             Kalau memang pas, sisipkan tag suara persis dalam kurung sudut: <short pause>, <breath>, <sigh>, \
             <gasp>, <chuckle>. Paling banyak satu tag per adegan. Di \"gaya\", tulis satu arahan singkat berbahasa Inggris \
             untuk cara narator membawakan cerita ini (nada dan suasana saja, jangan meminta tempo lambat atau jeda panjang).\n\
             Adegan terakhir selalu dibawakan narator: satu atau dua pertanyaan tentang kelanjutan ceritanya, \
             berdasarkan kejadian yang sudah diceritakan, untuk membuat penonton menunggu bab berikutnya. \
             Jangan dijawab dan jangan membocorkan bab berikutnya.\n\
             Sebagian besar dibawakan narator (\"pembicara\" dikosongkan). Sisipkan 3 sampai 5 ucapan tokoh yang benar-benar ada \
             di teks, masing-masing sebagai adegan sendiri dengan \"pembicara\" berisi nama tokohnya dan \"narasi\" berisi \
             ucapannya saja, tanpa tanda kutip. Utamakan tokoh utama; tokoh lain hanya kalau ucapannya penting. \
             Untuk ucapan tokoh, isi \"gaya\" adegan itu dengan arahan singkat berbahasa Inggris.\n\
             {sambung}\
             Di \"cekpoin\" tulis 2 sampai 3 kalimat tentang keadaan di AKHIR bab ini (bukan pertanyaan penutup): \
             tempat terakhir, siapa yang ada di sana dan posisinya, yang dipakai atau dipegang, dan urusan yang belum selesai.\n\
             Balas HANYA JSON tanpa format markdown, bentuknya: \
             {{\"gaya\":\"\",\"cekpoin\":\"\",\"tokoh\":[{{\"nama\":\"\",\"ciri\":\"\",\"suara\":\"\",\"atribut\":\"\"}}],\"latar\":[{{\"nama\":\"\",\"ciri\":\"\"}}],\"adegan\":[{{\"narasi\":\"\",\"pembicara\":\"\",\"gaya\":\"\",\"latar\":\"\",\"aksi\":\"\",\"tokoh\":[{{\"nama\":\"\",\"ekspresi\":\"\",\"gerakan\":\"\"}}]}}]}}\n\n\
             ### {judul}\n{teks}")
}

/// Jawaban model kadang dibungkus pagar kode; yang dipakai dari kurung pertama sampai terakhir.
pub fn baca(jawaban: &str) -> Result<Cerita, String> {
    let gagal = || "Model tidak mengirim naskah yang bisa dibaca. Tekan Buat cerita lagi.".to_string();
    let (a, b) = jawaban.find('{').zip(jawaban.rfind('}')).filter(|(a, b)| a < b).ok_or_else(gagal)?;
    let mut c: Cerita = serde_json::from_str(&jawaban[a..=b]).map_err(|_| gagal())?;
    if c.adegan.iter().all(|x| x.narasi.trim().is_empty()) {
        return Err(gagal());
    }
    // nama yang dipakai adegan tetapi lupa didaftar model tetap jadi aset
    for a in &c.adegan {
        gabung(&mut c.latar, &[Tokoh { nama: a.latar.clone(), ..Default::default() }]);
        gabung(&mut c.tokoh, &[Tokoh { nama: a.pembicara.clone(), ..Default::default() }]);
        for p in &a.tokoh {
            gabung(&mut c.tokoh, &[Tokoh { nama: p.nama.clone(), ..Default::default() }]);
        }
    }
    Ok(c)
}

/// Tokoh yang sudah ada tidak ditimpa (ciri hasil suntingan tetap); yang baru ditambahkan.
pub fn gabung(lama: &mut Vec<Tokoh>, baru: &[Tokoh]) {
    for t in baru {
        let nama = t.nama.trim();
        if nama.is_empty() {
            continue;
        }
        let i = letak(lama, nama).unwrap_or_else(|| {
            lama.push(Tokoh { nama: nama.into(), ciri: t.ciri.clone(), ..Default::default() });
            lama.len() - 1
        });
        if let Some(s) = suara_sah(&t.suara).filter(|_| lama[i].suara.is_empty()) {
            lama[i].suara = s.into();
        }
        gabung_atribut(&mut lama[i].atribut, &t.atribut);
    }
}

/// Tambah tokoh dari tabel kamus. Nama kosong atau sudah ada ditolak (huruf besar-kecil dianggap sama).
pub fn tambah_tokoh(semua: &mut Vec<Tokoh>, nama: &str) -> bool {
    let nama = nama.trim();
    if nama.is_empty() || semua.iter().any(|t| cocok(t, nama)) {
        return false;
    }
    semua.push(Tokoh { nama: nama.into(), ..Default::default() });
    true
}

/// Caption video pendek untuk tiga platform.
pub fn prompt_caption(judul: &str, teks: &str) -> String {
    let isi: String = teks.chars().take(6000).collect();
    format!(
        "Tulis caption singkat berbahasa Indonesia untuk video pendek animasi bab novel \"{judul}\". \
Buat penonton penasaran tanpa membocorkan akhir bab, tanpa ajakan donasi.\n\
youtube: baris pertama judul berbentuk \"{judul} | frasa pemancing singkat\" (maksimal 65 karakter), baris berikutnya 1-2 kalimat.\n\
tiktok: 1-2 kalimat.\n\
Jangan menulis tagar apa pun.\n\
Jawab hanya JSON: {{\"youtube\":\"...\",\"tiktok\":\"...\"}}\n\nISI BAB:\n{isi}"
    )
}

pub fn baca_caption(jawaban: &str) -> Result<serde_json::Value, String> {
    let gagal = || "Jawaban model tidak berisi caption. Coba lagi.".to_string();
    let (a, b) = (jawaban.find('{').ok_or_else(gagal)?, jawaban.rfind('}').ok_or_else(gagal)?);
    let v: serde_json::Value = serde_json::from_str(jawaban.get(a..=b).ok_or_else(gagal)?).map_err(|_| gagal())?;
    let mut hasil = serde_json::json!({});
    for p in ["youtube", "tiktok"] {
        // tagar datang dari pengaturan, jadi yang ditulis model dibuang
        let t = v[p].as_str().unwrap_or_default().lines()
            .map(|b| b.split_whitespace().filter(|k| !(k.starts_with('#') && k.chars().nth(1).is_some_and(char::is_alphabetic))).collect::<Vec<_>>().join(" "))
            .collect::<Vec<_>>().join("\n");
        let t = Some(t.trim()).filter(|t| !t.is_empty()).ok_or_else(gagal)?;
        hasil[p] = t.into();
    }
    Ok(hasil)
}

#[cfg(test)]
mod uji {
    use super::*;

    #[test]
    fn caption() {
        let c = baca_caption("ini: {\"youtube\":\"A #x\",\"tiktok\":\"B\"}").unwrap();
        assert!(c["tiktok"].as_str().unwrap().starts_with('B'));
        assert!(baca_caption("{\"youtube\":\"A\"}").is_err() && baca_caption("} {").is_err() && baca_caption("-").is_err());
    }

    #[test]
    fn gabung_entri_ganda() {
        let t = |nama: &str, atribut: &str| Tokoh { nama: nama.into(), atribut: atribut.into(), ..Default::default() };
        let mut k = vec![t("Orianna", "syal: hijau"), Tokoh { ciri: "sanggul".into(), suara: "Kore".into(), ..t("Nyonya Orianna", "syal: merah\njas: hitam") }];
        assert!(!satukan(&mut k, "Orianna", "orianna") && !satukan(&mut k, "Tidak Ada", "Orianna"));
        assert!(satukan(&mut k, "Nyonya Orianna", "Orianna"));
        // tujuan menang; yang kosong diisi dari asal
        assert_eq!((k.len(), k[0].atribut.as_str(), k[0].ciri.as_str(), k[0].suara.as_str()), (1, "syal: hijau\njas: hitam", "sanggul", "Kore"));
        // nama lama tidak muncul lagi sebagai entri baru
        gabung(&mut k, &[t("nyonya orianna", "topi: biru")]);
        assert!(k.len() == 1 && k[0].atribut.contains("topi: biru"));
        assert!(!tambah_tokoh(&mut k, "Nyonya Orianna"));
        assert_eq!(tambah_kamus(&mut k, "{\"kamus\":[{\"nama\":\"Nyonya Orianna\",\"atribut\":[\"mata: cokelat\"]}]}"), Some(1));
        // naskah lama tampil dengan nama utama
        let mut c = baca("{\"adegan\":[{\"narasi\":\"a\",\"pembicara\":\"Nyonya Orianna\",\"latar\":\"Kedai Lama\",\"tokoh\":[{\"nama\":\"Nyonya Orianna\"}]}]}").unwrap();
        let mut l = vec![t("Kedai", ""), t("Kedai Lama", "")];
        assert!(satukan(&mut l, "Kedai Lama", "Kedai"));
        pakai_nama_utama(&mut c, &k, &l);
        assert_eq!((c.adegan[0].pembicara.as_str(), c.adegan[0].latar.as_str(), c.adegan[0].tokoh[0].nama.as_str()), ("Orianna", "Kedai", "Orianna"));
    }

    #[test]
    fn kamus_karakter() {
        let mut k = Vec::new();
        let c = baca("{\"tokoh\":[{\"nama\":\"Klein\",\"atribut\":\"syal: hijau; rambut: hitam\"}],\"adegan\":[{\"narasi\":\"a\"}]}").unwrap();
        gabung(&mut k, &c.tokoh);
        // cerita berikutnya hanya menambah, tidak mengubah desain lama
        gabung(&mut k, &[Tokoh { nama: "klein".into(), atribut: "Syal: merah\njas: hitam".into(), ..Default::default() }]);
        assert_eq!(k[0].atribut, "syal: hijau\nrambut: hitam\njas: hitam");
        // tempelan dari Claude hanya menambah; yang lama tidak berubah
        let t = "Selesai.\n```json\n{\"kamus\":[{\"nama\":\"klein\",\"atribut\":[\"syal: merah\",\"bukan\"]},{\"nama\":\"Melissa\",\"atribut\":\"topi kerudung: abu #8a7a72\"}]}\n```\nfn a() { }";
        assert_eq!((tambah_kamus(&mut k, t), k.len()), (Some(2), 2));
        assert_eq!(k[0].atribut, "syal: hijau\nrambut: hitam\njas: hitam\nsyal 2: merah");
        assert_eq!(tambah_kamus(&mut k, t), Some(0));
        assert_eq!(tambah_kamus(&mut k, "{\"kamus\":[{\"nama\":\"Klein\",\"atribut\":[\"Syal: biru\"]}]}"), Some(1));
        assert!(k[0].atribut.ends_with("syal 3: biru") && k[1].atribut == "topi kerudung: abu #8a7a72");
        assert_eq!(tambah_kamus(&mut k, "{\"kamus\": rusak"), None);
        assert!(susun_prompt("b", "t", &k, &[], "").contains("Melissa [topi kerudung: abu #8a7a72]"));
        let d: Tokoh = serde_json::from_str("{\"atribut\":[\"a: 1\",\"b: 2\"]}").unwrap();
        assert_eq!(d.atribut, "a: 1\nb: 2");
    }

    #[test]
    fn saran_suara() {
        let tokoh = |nama: &str, suara: &str| Tokoh { nama: nama.into(), suara: suara.into(), ..Default::default() };
        let mut lama = vec![tokoh("Klein", "Puck"), tokoh("Melissa", "")];
        gabung(&mut lama, &[tokoh("Klein", "Orus"), tokoh("Melissa", "leda"), tokoh("Benson", "Suara Karangan")]);
        assert_eq!(lama.iter().map(|t| t.suara.as_str()).collect::<Vec<_>>(), ["Puck", "Leda", ""]);
        assert!(susun_prompt("b", "t", &lama, &[], "").contains("Klein = Puck, Melissa = Leda"));
    }

    #[test]
    fn cekpoin_menyambung_bab() {
        assert!(!susun_prompt("b", "t", &[], &[], "").contains("bersambung"));
        assert!(susun_prompt("b", "t", &[], &[], "Klein di tangga.").contains("berakhir di titik ini: Klein di tangga."));
        let mut c = baca(r#"{"adegan":[{"narasi":"a","latar":"Kantor","aksi":"Klein duduk."},{"narasi":"Lalu?"}]}"#).unwrap();
        assert_eq!(cekpoin(&c), "Tempat: Kantor. Klein duduk.");
        c.cekpoin = " Di lorong. ".into();
        assert_eq!(cekpoin(&c), "Di lorong.");
    }

    #[test]
    fn baca_dan_gabung() {
        let c = baca("```json\n{\"tokoh\":[{\"nama\":\"Klein\",\"ciri\":\"baru\"},{\"nama\":\"Melissa\"}],\"adegan\":[{\"narasi\":\"Halo\",\"latar\":\"kamar\"}]}\n```").unwrap();
        let mut lama = vec![Tokoh { nama: "klein".into(), ciri: "suntinganku".into(), suara: "Puck".into(), ..Default::default() }];
        gabung(&mut lama, &c.tokoh);
        assert_eq!((lama.len(), lama[0].ciri.as_str(), lama[1].nama.as_str()), (2, "suntinganku", "Melissa"));
        assert!(baca("maaf, tidak bisa").is_err() && baca("} {").is_err() && baca("{\"adegan\":[]}").is_err());
        assert_eq!((c.latar.len(), c.latar[0].nama.as_str()), (1, "kamar"));
        let p = susun_prompt("Bab 1", "isi", &lama, &c.latar, "");
        assert!(p.contains("klein, Melissa") && p.contains("kamar ()") && p.contains("\"aksi\":"));
        assert_eq!(baca("{\"adegan\":[{\"narasi\":\"a\",\"aksi\":\"masuk\"}]}").unwrap().adegan[0].aksi, "masuk");
    }

    #[test]
    fn tokoh_baru() {
        let mut k = Vec::new();
        assert!(tambah_tokoh(&mut k, " Klein "));
        assert!(!tambah_tokoh(&mut k, "klein"));
        assert!(!tambah_tokoh(&mut k, "  "));
        assert_eq!((k.len(), k[0].nama.as_str()), (1, "Klein"));
    }
}
