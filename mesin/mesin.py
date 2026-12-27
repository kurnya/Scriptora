"""Jembatan antara aplikasi Tauri dan mesin video: `mesin.py <perintah> <tugas.json>`.

Keluaran: satu JSON per baris ({"progres"}, {"log"}, lalu {"hasil"} atau {"galat"}).
"""
import asyncio
import base64
import json
import os
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import video_bab  # noqa: E402


class Dibatalkan(Exception):
    pass


def kirim(**isi):
    # satu write per baris: pekerja Groq dan lokal bisa melapor bersamaan
    sys.stdout.write(json.dumps(isi, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def _rentang(nilai):
    return str(nilai[0]) if nilai[0] == nilai[-1] else f"{nilai[0]}-{nilai[-1]}"


def info_video(novel, judul, volume):
    """(data halaman depan, nama berkas tanpa .mp4); penamaannya sama dengan aplikasi lama."""
    nomor = [m.group(1) if (m := re.match(r"Chapter\s+(\d+)", j)) else None for j in judul]
    if all(nomor) and [int(n) for n in nomor] != list(range(int(nomor[0]), int(nomor[0]) + len(nomor))):
        bab = "Chapter " + ",".join(nomor)
    else:
        bab = f"Chapter {_rentang(nomor)}" if all(nomor) else " - ".join(dict.fromkeys((judul[0], judul[-1])))
    nama_vol = [v.partition(":") for v in dict.fromkeys(volume) if v]
    vol = f"Volume {_rentang([v[0].replace('Volume', '').strip() for v in nama_vol])}" if nama_vol else ""
    pembuka = {"novel": novel, "volume": vol,
               "judul_volume": " / ".join(v[2].strip() for v in nama_vol if v[2]), "bab": bab}
    nama = " - ".join(x for x in (vol, judul[0] if len(judul) == 1 else bab) if x)
    return pembuka, " ".join(re.sub(r'[<>:"/\\|?*\x00-\x1f]', " ", nama).split())[:150].rstrip(". ")


def baca_catatan(folder):
    try:
        return json.loads((folder / "daftar_video.json").read_text(encoding="utf-8"))
    except FileNotFoundError:
        return []
    # berkas rusak sengaja dibiarkan melempar error: jangan sampai ditimpa


def tulis_catatan(folder, catatan):
    folder.mkdir(parents=True, exist_ok=True)
    tmp = folder / "daftar_video.json.tmp"
    tmp.write_text(json.dumps(catatan, ensure_ascii=False), encoding="utf-8")
    os.replace(tmp, folder / "daftar_video.json")


def catat(folder, nama, stems):
    catatan = baca_catatan(folder)
    ada = next((c for c in catatan if c["file"] == nama), None)
    if ada:
        ada["bab"] = stems
    else:
        catatan.append({"no": max((c["no"] for c in catatan), default=0) + 1, "file": nama, "bab": stems})
    tulis_catatan(folder, catatan)


def daftar(t):
    """t["bab"]: {stem: [judul, volume]}."""
    folder = Path(t["proyek"]) / "audio" / "video"
    hasil = []
    ada = [c for c in sorted(baca_catatan(folder), key=lambda c: c["no"]) if c["bab"] and (folder / c["file"]).is_file()]
    # "urut" (tampilan) selalu 1..n; "no" tetap, sebagai pengenal
    for urut, c in reversed(list(enumerate(ada, 1))):
        bab = [t["bab"].get(s, [s, ""]) for s in c["bab"]]
        judul = [b[0] for b in bab]
        info = info_video(t["novel"], judul, [b[1] for b in bab])[0]
        unggah = t.get("pola_judul") or "{awalan} {volume} {chapter} \u2022 Versi BAHASA INDONESIA"
        for k, v in (("awalan", t["awalan"]), ("volume", info["volume"].replace("Volume", "Vol.")), ("chapter", info["bab"])):
            unggah = unggah.replace("{" + k + "}", v)
        unggah = " ".join(unggah.split())
        hasil.append({"no": c["no"], "urut": urut, "file": c["file"], "desk": c.get("desk", ""), "tiktok": c.get("tiktok", ""), "bab": judul,
                      "yt": c.get("unggah_yt", False), "tt": c.get("unggah_tt", False),
                      "stems": c["bab"], "judul": unggah})
    return hasil


def thumbnail(t):
    folder = Path(t["proyek"]) / "audio" / "video"
    c = next(c for c in baca_catatan(folder) if c["no"] == t["no"])
    bab = [t["bab"].get(s, [s, ""]) for s in c["bab"]]
    info = info_video(t["novel"], [b[0] for b in bab], [b[1] for b in bab])[0]
    data = video_bab.thumbnail(info, t["tegak"])
    berkas = folder / f"{Path(c['file']).stem} - thumbnail{'' if t['tegak'] else ' 16x9'}.jpg"
    berkas.write_bytes(data)
    return {"file": berkas.name, "src": "data:image/jpeg;base64," + base64.b64encode(data).decode("ascii")}


def pratinjau(t):
    """Satu layar dari bab pertama yang dipilih, plus contoh thumbnail."""
    b = t["pilih"][0]
    lihat = lambda i: video_bab.pratinjau(b["judul"], b["paragraf"], i, b["volume"].partition(":")[0])
    halaman = lihat(t["i"])
    # tata letak bab itu yang mahal; sekalian gambar halaman sekitarnya agar pindah halaman langsung tampil
    halaman["lain"] = {j: lihat(j)["src"] for j in range(max(0, halaman["i"] - 3), min(halaman["total"], halaman["i"] + 10))
                       if j != halaman["i"] and not t.get("satu")}
    info = info_video(t["novel"], [b["judul"]], [b["volume"]])[0]
    halaman["sampul"] = "data:image/jpeg;base64," + base64.b64encode(video_bab.thumbnail(info, True)).decode("ascii")
    return halaman


def _ganti(kamus):
    """Sama dengan kamus aplikasi: kata utuh, peka huruf besar, frasa terpanjang dulu."""
    if not kamus:
        return lambda teks: teks
    pola = re.compile(r"(?<!\w)(?:" + "|".join(map(re.escape, sorted(kamus, key=len, reverse=True))) + r")(?!\w)")
    return lambda teks: pola.sub(lambda m: kamus[m.group(0)], teks)


def video(t):
    proyek = Path(t["proyek"])
    folder = proyek / "audio" / "video"
    pilih = t["pilih"]
    ganti = _ganti(t["kamus"])
    suara = t["suara"]

    def cek_batal():
        if os.path.exists(t["batal"]):
            raise Dibatalkan()

    gambar = []
    for b in pilih:
        gambar += [g for g in b["gambar"] if g not in gambar]  # termasuk halaman galeri tanpa teks
    pakai = [b for b in pilih if b["paragraf"]]
    if not pakai:
        raise ValueError("Bab yang dipilih tidak punya teks untuk ditampilkan.")
    judul = [b["judul"] for b in pakai]
    pembuka, nama = info_video(t["novel"], judul, [b["volume"] for b in pakai])
    tambahan = {"pembuka": pembuka, "gambar": gambar, "detik_gambar": t["detik_gambar"],
                "volume": {b["judul"]: b["volume"].partition(":")[0] for b in pakai}}
    tujuan = folder / f"{nama}.mp4"
    progres = lambda i, n, ket: kirim(progres=[i, n, ket])
    log = lambda teks: kirim(log=teks)
    mp3 = [proyek / "audio" / "mp3" / f"{b['stem']}.mp3" for b in pakai]
    kurang = [b["judul"] for b, m in zip(pakai, mp3) if not (m.exists() and m.stat().st_size > 0)]
    # MP3 yang sudah jadi selalu dipakai, apa pun suara yang sedang dipilih di tab Buat suara
    dari_mp3 = not kurang or suara.startswith("gemini:")
    sumber = "memakai MP3 yang sudah ada" if dari_mp3 else f"suara Edge {suara}"
    log(f"Membuat video {tujuan.name} ({len(pakai)} bab, {sumber})...")

    if dari_mp3:
        # video tidak pernah meminta suara ke Gemini: semua bab harus sudah punya MP3
        if kurang:
            sisa = f" (dan {len(kurang) - 5} lagi)" if len(kurang) > 5 else ""
            raise ValueError(f"Belum ada MP3 untuk {', '.join(kurang[:5])}{sisa}. "
                             "Buat MP3 bab itu dulu, lalu tekan Buat Video lagi.")
        video_bab.siapkan_model(t.get("folder_model"), log, cek_batal, progres)
        layar, detik = video_bab.buat_video_mp3(
            [(b["judul"], b["paragraf"], m) for b, m in zip(pakai, mp3)], tujuan, ganti, cek_batal,
            lambda: os.path.exists(t["batal"]), progres, log,
            kunci_groq=os.environ.get("GROQ_API_KEY", "").split(),
            paralel=t.get("mode") != "normal", **tambahan)
    else:
        import edge_tts

        def sintesis(teks, mp3):
            part = mp3.with_name(mp3.name + ".part")
            for coba in (1, 2, 3):
                cek_batal()
                try:
                    asyncio.run(edge_tts.Communicate(ganti(teks), voice=suara,
                                                     rate=f"{t['kecepatan']:+d}%").save(str(part)))
                    os.replace(part, mp3)
                    return
                except Exception as exc:
                    log(f"Suara gagal ({coba}/3): {exc}")
            raise RuntimeError("Suara gagal dibuat. Tekan Buat Video lagi untuk melanjutkan.")

        layar, detik = video_bab.buat_video(
            [(b["judul"], b["paragraf"]) for b in pakai], tujuan, sintesis,
            f"{suara}|{t['kecepatan']}|{sorted(t['kamus'].items())}", t["bacakan_judul"], cek_batal,
            progres, log=log, **tambahan)
    catat(folder, tujuan.name, [b["stem"] for b in pakai])
    log(f"Berhasil: {tujuan} ({layar} layar, {int(detik // 60)} menit {int(detik % 60)} detik)")
    return tujuan.name


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    perintah, berkas = sys.argv[1], sys.argv[2]
    t = json.loads(Path(berkas).read_text(encoding="utf-8"))
    try:
        video_bab.atur(t.get("tampilan", {}), t["proyek"], t["novel"].upper())
        if t.get("folder_model"):
            video_bab.FOLDER_MODEL.insert(0, Path(t["folder_model"]))
        if t.get("folder_model_lain"):
            video_bab.FOLDER_MODEL.insert(1, Path(t["folder_model_lain"]))
        video_bab.PILIHAN = t.get("model", "")
        kirim(hasil={"daftar": daftar, "thumbnail": thumbnail, "pratinjau": pratinjau, "video": video,
                     "model": lambda _: video_bab.daftar_model(),
                     "periksa_groq": lambda _: video_bab.periksa_groq(os.environ.get("GROQ_API_KEY", "").split())}[perintah](t))
    except Dibatalkan:
        kirim(galat="DIBATALKAN")
        sys.exit(1)
    except Exception as exc:
        kirim(galat=str(exc) or type(exc).__name__)
        sys.exit(1)


if __name__ == "__main__":
    main()
