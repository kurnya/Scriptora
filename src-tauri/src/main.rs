// Tanpa jendela konsol pada versi rilis Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod suara;
mod video;

use inti::proyek;
use std::{path::PathBuf, sync::{atomic::Ordering, OnceLock}};
use tauri::{ipc::Response, AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

/// Folder aplikasi terpasang (ditandai uninstall.exe). Saat dijalankan dari hasil build,
/// dipakai SCRIPTORA_PASANG atau isi folder_instalasi.txt di akar proyek. `None` kalau tidak ada.
pub(crate) fn pasang() -> Option<PathBuf> {
    let env = std::env::var_os("SCRIPTORA_PASANG").map(PathBuf::from);
    let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(PathBuf::from));
    let berkas = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../folder_instalasi.txt"));
    pilih_pasang([env, exe, berkas.ok().map(|t| dari_teks(&t))])
}

/// Notepad bisa menambah BOM dan baris baru.
fn dari_teks(t: &str) -> PathBuf {
    PathBuf::from(t.trim_start_matches('\u{feff}').trim())
}

fn pilih_pasang(calon: [Option<PathBuf>; 3]) -> Option<PathBuf> {
    calon.into_iter().flatten().find(|d| d.join("uninstall.exe").is_file())
}

pub(crate) fn dokumen(app: &AppHandle) -> Result<PathBuf, String> {
    let dok = app.path().document_dir().map_err(|e| format!("Folder Dokumen tidak ditemukan: {e}"))?;
    Ok(dok.join("PembacaBab"))
}

fn akar(app: &AppHandle) -> Result<PathBuf, String> {
    static AKAR: OnceLock<PathBuf> = OnceLock::new();
    let lama = dokumen(app)?;
    Ok(AKAR.get_or_init(|| match pasang() {
        Some(d) => proyek::folder_data(&d.join("data"), &lama),
        None => lama,
    }).clone())
}

fn dir(app: &AppHandle, id: &str) -> Result<PathBuf, String> {
    proyek::folder(&akar(app)?, id)
}

#[tauri::command(async)]
fn daftar_proyek(app: AppHandle) -> Result<Vec<proyek::Ringkas>, String> {
    let akar = akar(&app)?;
    proyek::profil(&akar);
    Ok(proyek::daftar(&akar))
}

#[tauri::command(async)]
fn daftar_bab(app: AppHandle, id: String) -> Result<Vec<proyek::BarisBab>, String> {
    Ok(proyek::daftar_bab(&dir(&app, &id)?))
}

#[tauri::command(async)]
fn baca_bab(app: AppHandle, id: String, stem: String) -> Result<serde_json::Value, String> {
    let b = proyek::baca_bab(&dir(&app, &id)?, &stem)?;
    Ok(serde_json::json!({ "judul": b.judul, "blok": b.blok }))
}

#[tauri::command(async)]
fn audio_bab(app: AppHandle, id: String, stem: String) -> Result<Response, String> {
    Ok(Response::new(proyek::audio(&dir(&app, &id)?, &stem)?))
}

#[tauri::command(async)]
fn gambar_maskot(app: AppHandle, id: String) -> Result<Response, String> {
    let folder = dir(&app, &id)?;
    let sampul = folder.join("sampul.png");
    let p = if sampul.is_file() { sampul } else { proyek::maskot(&akar(&app)?, &folder) };
    Ok(Response::new(std::fs::read(p).map_err(|e| e.to_string())?))
}

#[tauri::command(async)]
fn hapus_proyek(app: AppHandle, suara: State<suara::Tugas>, video: State<video::TugasVideo>, id: String) -> Result<(), String> {
    if suara.jalan.load(Ordering::SeqCst) || video.0.load(Ordering::SeqCst) {
        return Err("Masih ada MP3 atau video yang sedang dibuat. Tunggu selesai atau batalkan dulu.".into());
    }
    proyek::hapus(&akar(&app)?, &id)
}

#[tauri::command(async)]
fn ukuran_proyek(app: AppHandle, id: String) -> Result<u64, String> {
    proyek::ukuran(&akar(&app)?, &id)
}

#[tauri::command(async)]
fn buka_folder(app: AppHandle, id: String) -> Result<(), String> {
    let p = dir(&app, &id)?;
    app.opener().open_path(p.to_string_lossy(), None::<&str>).map_err(|e| format!("Tidak bisa membuka folder: {e}"))
}

fn main() {
    tauri::Builder::default()
        // harus plugin pertama; dibuka lagi = jendela yang sudah ada dimunculkan
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(suara::Tugas::default())
        .manage(video::TugasVideo::default())
        .invoke_handler(tauri::generate_handler![
            daftar_proyek, daftar_bab, baca_bab, audio_bab, gambar_maskot, buka_folder, hapus_proyek, ukuran_proyek,
            suara::info_suara, suara::simpan_suara, suara::simpan_kamus, suara::tambah_kunci, suara::ubah_kunci,
            suara::buat_mp3, suara::batal_mp3, suara::kunci_groq, suara::tambah_kunci_groq, suara::hapus_kunci_groq, video::periksa_groq, video::pilih_mode,
            video::info_proyek, video::simpan_proyek, video::gambar_proyek, video::pratinjau_video, video::model_whisper, video::pasang_gpu, video::cek_gpu, video::pilih_model, video::buat_video,
            video::batal_video, video::daftar_video, video::buat_thumbnail, video::simpan_desk, video::tandai_unggah, video::putar_video, video::buka_unggah, video::buka_studio, video::buat_deskripsi,
            video::info_cerita, video::semua_tokoh, video::tambah_tokoh, video::semua_latar, video::hapus_aset, video::gabung_aset, video::perabot_bab, video::atur_perabot, video::perabot_disetujui, video::daftar_cerita, video::buat_cerita, video::simpan_aset, video::tambah_kamus, video::pilih_gambar_aset, video::gambar_aset,
            video::daftar_short, video::tambah_short, video::ganti_short, video::render_short, video::batal_render, video::simpan_render, video::putar_short, video::buat_caption, video::simpan_caption, video::tandai_short,
            video::model_teks, video::hapus_blok, video::info_profil, video::simpan_profil, video::gambar_profil, video::maskot_profil, video::impor_epub, video::buka_video, video::ekspor_prompt
        ])
        .build(tauri::generate_context!())
        .expect("aplikasi gagal dijalankan")
        .run(|app, peristiwa| {
            // aplikasi ditutup: hentikan mesin video, jangan biarkan Python terus bekerja sendirian
            if matches!(peristiwa, tauri::RunEvent::Exit) && app.state::<video::TugasVideo>().0.load(std::sync::atomic::Ordering::SeqCst) {
                let _ = video::batal_video(app.clone());
            }
        });
}

#[cfg(test)]
mod uji_pasang {
    use super::*;

    #[test]
    fn memakai_folder_dari_berkas_kalau_exe_bukan_instalasi() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("uninstall.exe"), "").unwrap();
        let isi = format!("\u{feff}{}\r\n", t.path().display());
        let calon = [None, Some(t.path().join("build")), Some(dari_teks(&isi))];
        assert_eq!(pilih_pasang(calon), Some(t.path().to_path_buf()));
        assert_eq!(pilih_pasang([None, None, None]), None);
    }
}
