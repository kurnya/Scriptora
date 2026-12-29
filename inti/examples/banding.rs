//! Cetak hasil ekstraksi sebagai JSON, untuk dibandingkan dengan aplikasi Python.
fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("folder"));
    for b in inti::proyek::daftar_bab(&dir) {
        let bab = inti::proyek::baca_bab(&dir, &b.stem).unwrap();
        println!("{}", serde_json::json!({"stem": b.stem, "vol": b.vol, "blok": bab.blok, "suara": bab.suara}));
    }
}
