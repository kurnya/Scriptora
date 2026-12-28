//! Naskah cerita per bab untuk animasi: narasi, adegan, dan tokoh, dari model teks Gemini.
use serde::{Deserialize, Serialize};

// daftar tetap, supaya gerakan yang sudah dibuat bisa dipakai ulang
pub const GERAKAN: &str = "diam, bicara, kaget, menoleh, menunjuk, berpikir, berjalan, duduk";
pub const EKSPRESI: &str = "biasa, senang, kaget, sedih";

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Tokoh {
    pub nama: String,
    /// Ciri kepala tokoh atau isi tempat, bahan prompt gambar. Latar memakai bentuk yang sama.
    pub ciri: String,
    /// Nama suara AI Studio untuk tokoh ini; diisi pengguna, bukan model.
    pub suara: String,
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
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Cerita {
    pub tokoh: Vec<Tokoh>,
    pub latar: Vec<Tokoh>,
    /// Gaya bicara narator untuk kolom Style di AI Studio.
    pub gaya: String,
    pub adegan: Vec<Adegan>,
}

pub fn susun_prompt(judul: &str, teks: &str, lama: &[Tokoh], tempat: &[Tokoh]) -> String {
    let dikenal = lama.iter().map(|t| t.nama.as_str()).collect::<Vec<_>>().join(", ");
    let tempat = tempat.iter().map(|t| format!("{} ({})", t.nama, t.ciri)).collect::<Vec<_>>().join("; ");
    format!("Adaptasi satu bab novel ini menjadi naskah video pendek dalam bahasa Indonesia, diceritakan oleh narator \
             dari sudut pandang orang ketiga, dengan kalimatmu sendiri: \
             ceritakan apa yang dialami para tokoh dengan menyebut namanya. Jangan pernah menyapa penonton sebagai tokoh \
             (jangan pakai \"kamu\" untuk tokoh cerita). Narasi seluruhnya 350 sampai 400 kata (sekitar 2 menit 45 detik), \
             dibuka dengan kalimat yang memancing rasa penasaran. Pecah menjadi adegan 1 atau 2 kalimat. Jangan menambah kejadian \
             yang tidak ada di teks. Hindari gambaran luka, darah, atau cara menyakiti diri secara rinci.\n\
             Untuk tiap adegan tulis nama latar (tempat). Latar yang sudah ada: {tempat}. Kalau tempatnya sama atau mirip, \
             pakai nama itu persis; buat nama baru hanya untuk tempat yang benar-benar berbeda, dan sesedikit mungkin. \
             Di daftar latar, tulis isi tempat itu (benda, warna, waktu siang atau malam). Untuk tiap tokoh yang tampak pilih ekspresi dari: {EKSPRESI}; \
             dan gerakan dari: {GERAKAN}.\n\
             Di daftar tokoh, tulis ciri kepala tiap tokoh (bentuk dan warna rambut, mata, topi, kacamata, kumis) sesuai teks. \
             Pakai nama yang sama persis untuk tokoh yang sudah dikenal: {dikenal}\n\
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
             Balas HANYA JSON tanpa format markdown, bentuknya: \
             {{\"gaya\":\"\",\"tokoh\":[{{\"nama\":\"\",\"ciri\":\"\"}}],\"latar\":[{{\"nama\":\"\",\"ciri\":\"\"}}],\"adegan\":[{{\"narasi\":\"\",\"pembicara\":\"\",\"gaya\":\"\",\"latar\":\"\",\"tokoh\":[{{\"nama\":\"\",\"ekspresi\":\"\",\"gerakan\":\"\"}}]}}]}}\n\n\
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
        if !t.nama.trim().is_empty() && !lama.iter().any(|x| x.nama.eq_ignore_ascii_case(t.nama.trim())) {
            lama.push(Tokoh { nama: t.nama.trim().into(), ciri: t.ciri.clone(), ..Default::default() });
        }
    }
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
    fn baca_dan_gabung() {
        let c = baca("```json\n{\"tokoh\":[{\"nama\":\"Klein\",\"ciri\":\"baru\"},{\"nama\":\"Melissa\"}],\"adegan\":[{\"narasi\":\"Halo\",\"latar\":\"kamar\"}]}\n```").unwrap();
        let mut lama = vec![Tokoh { nama: "klein".into(), ciri: "suntinganku".into(), suara: "Puck".into() }];
        gabung(&mut lama, &c.tokoh);
        assert_eq!((lama.len(), lama[0].ciri.as_str(), lama[1].nama.as_str()), (2, "suntinganku", "Melissa"));
        assert!(baca("maaf, tidak bisa").is_err() && baca("} {").is_err() && baca("{\"adegan\":[]}").is_err());
        assert_eq!((c.latar.len(), c.latar[0].nama.as_str()), (1, "kamar"));
        let p = susun_prompt("Bab 1", "isi", &lama, &c.latar);
        assert!(p.contains("klein, Melissa") && p.contains("kamar ()"));
    }
}
