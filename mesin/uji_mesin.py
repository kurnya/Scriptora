"""Uji jembatan mesin video dengan suara dari MP3 tiruan (nada pendek). Jalankan: python uji_mesin.py"""
import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import imageio_ffmpeg
from PIL import Image

SINI = Path(__file__).resolve().parent
with tempfile.TemporaryDirectory() as d:
    d = Path(d)
    proyek = d / "proyek"
    proyek.mkdir()
    Image.new("RGBA", (200, 300), (80, 60, 60, 255)).save(proyek / "maskot.png")
    Image.new("RGB", (400, 400), (20, 90, 90)).save(proyek / "latar.png")
    nada = d / "nada.mp3"
    subprocess.run([imageio_ffmpeg.get_ffmpeg_exe(), "-v", "error", "-f", "lavfi", "-i", "sine=duration=1.5", str(nada)], check=True)
    def jalan(perintah, **tambah):
        t = {"proyek": str(proyek), "novel": "Novel Uji", "awalan": "[UJI]", "bab": {"ch001": ["Chapter 1 - Mula", "Volume 1: Awal"]},
             "tampilan": {"latar": "#101820", "tinta": "#f0f0f0", "redup": "#999999", "nama_tanda": "Saya", "latar_gambar": "latar.png"}, **tambah}
        (d / "t.json").write_text(json.dumps(t), encoding="utf-8")
        p = subprocess.run([sys.executable, str(SINI / "mesin.py"), perintah, str(d / "t.json")], capture_output=True,
                           text=True, encoding="utf-8", env={**os.environ, "PYTHONDONTWRITEBYTECODE": "1"})
        baris = [json.loads(x) for x in p.stdout.splitlines() if x.startswith("{")]
        assert baris, p.stderr
        return baris[-1]

    pilih = [{"stem": "ch001", "judul": "Chapter 1 - Mula", "volume": "Volume 1: Awal",
              "paragraf": ["Klein membuka mata. " * 8, "Lalu ia berdiri."], "gambar": [str(proyek / "latar.png")]}]
    h = jalan("pratinjau", pilih=pilih, i=0)["hasil"]
    assert sorted(map(int, h["lain"])) == list(range(1, min(h["total"], 10))), "halaman sekitar ikut digambar"
    assert h["total"] >= 1 and h["src"].startswith("data:image/png") and h["sampul"].startswith("data:image/jpeg")
    assert [m["id"] for m in jalan("model")["hasil"]][-1] == "turbo"
    # sisa folder kerja yang tidak bisa dihapus tidak boleh menggagalkan video berikutnya
    (proyek / "video").mkdir(parents=True, exist_ok=True)
    (proyek / "video" / "_kerja").write_text("sisa")
    video = {"pilih": pilih, "suara": "id-ID-ArdiNeural", "kecepatan": -5, "bacakan_judul": True, "kamus": {"Klein": "Klain"},
             "detik_gambar": 1, "batal": str(d / "batal")}
    # tanpa MP3 video ditolak, apa pun suara yang dipilih: tidak pernah membuat suara sendiri
    h = jalan("video", **video)
    assert "Belum ada MP3" in h.get("galat", ""), h
    sys.path.insert(0, str(SINI))
    import mesin, video_bab
    (proyek / "audio" / "mp3").mkdir(parents=True, exist_ok=True)
    (proyek / "audio" / "mp3" / "ch001.mp3").write_bytes(nada.read_bytes())
    # pengenal suara tiruan, supaya uji ini tidak butuh model Whisper
    asli, video_bab.siapkan_model = video_bab.buat_video_mp3, lambda *a: None
    video_bab.buat_video_mp3 = lambda *a, **k: asli(*a, **{**k, "pengenal": lambda m, b: [(k, i * 0.05, i * 0.05 + 0.05) for i, k in enumerate(("chapter 1 mula " + "klain membuka mata " * 8 + "lalu ia berdiri").split())], "kunci_groq": []})
    tugas = {"proyek": str(proyek), "novel": "Novel Uji", "tampilan": {}, **video}
    nama = mesin.video(tugas)
    video_bab.buat_video_mp3 = asli
    assert nama == "Volume 1 - Chapter 1 - Mula.mp4", nama
    mp4_nama = nama[:-4]
    mp4 = proyek / "video" / "Volume 1" / mp4_nama / nama
    assert mp4.stat().st_size > 10000
    daftar = jalan("daftar")["hasil"]
    assert daftar[0]["judul"] == "[UJI] Vol. 1 Chapter 1 \u2022 Versi BAHASA INDONESIA", daftar
    assert jalan("daftar", bab={"ch001": ["Chapter 1 - Mula", "Volume 1: Awal"]}, pola_judul="{chapter} | {awalan}")["hasil"][0]["judul"] == "Chapter 1 | [UJI]"
    kecil = jalan("thumbnail", no=1, tegak=False)["hasil"]["file"]
    assert kecil.endswith("thumbnail 16x9.jpg") and (mp4.parent / kecil).is_file()
    assert daftar[0]["file"] == nama
    (d / "batal").write_text("")
    try:
        mesin.video(tugas)
        raise AssertionError("harus batal")
    except mesin.Dibatalkan:
        pass
    assert mp4.exists(), "video lama tidak boleh hilang saat dibatalkan"
    # pembagian kerja Groq/lokal: Groq limit di bab kedua, lokal mengambil sisanya, tiap bab sekali saja
    for limit_pada in (None, 2):  # panggilan Groq ke-2 kena limit
        lokal_kerja, groq_kerja = [], []

        def lokal(mp3):
            time.sleep(0.05)
            lokal_kerja.append(mp3)
            return [["a", 0, 1]]

        def awan(mp3):
            if limit_pada and len(groq_kerja) == limit_pada - 1:
                raise RuntimeError("limit Groq habis")
            groq_kerja.append(mp3)
            return [["a", 0, 1]]

        antre = [(f"bab {i}", f"c{i}.mp3", d / f"{limit_pada}-{i}.json") for i in range(5)]
        video_bab.kenali_semua(antre, lokal, awan, lambda: False, lambda _: None, lambda: None)
        assert sorted(lokal_kerja + groq_kerja) == [f"c{i}.mp3" for i in range(5)], (lokal_kerja, groq_kerja)
        assert all(a[2].exists() for a in antre) and "c0.mp3" in groq_kerja
        assert limit_pada is None or groq_kerja == ["c0.mp3"]
    # video dari MP3, sebagian lewat Groq tiruan (server lokal): urutan bab tetap, permintaannya sah
    import email, http.server, threading
    diterima = []
    jawab = [{"word": k, "start": i * 0.1, "end": i * 0.1 + 0.1} for i, k in enumerate("chapter satu klein membuka mata lalu ia berdiri".split())]

    class Groq(http.server.BaseHTTPRequestHandler):
        def do_POST(self):
            isi = self.rfile.read(int(self.headers["Content-Length"]))
            pesan = email.message_from_bytes(f"Content-Type: {self.headers['Content-Type']}\r\n\r\n".encode() + isi)
            diterima.append((self.headers["Authorization"], {x.get_param("name", header="content-disposition"): x.get_payload(decode=True) for x in pesan.get_payload()}))
            self.send_response(429 if self.headers["Authorization"] == "Bearer habis" else 200)
            self.end_headers()
            self.wfile.write(json.dumps({"words": jawab}).encode())

        def log_message(self, *a):
            pass

    server = http.server.HTTPServer(("127.0.0.1", 0), Groq)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    video_bab.URL_GROQ = f"http://127.0.0.1:{server.server_port}/"
    video_bab.atur({}, str(proyek), "UJI")
    bab = []
    for i in (1, 2):
        m = d / f"bab{i}.mp3"
        m.write_bytes(nada.read_bytes())
        bab.append(("Chapter Satu", ["Klein membuka mata.", "Lalu ia berdiri."], str(m)))
    log = []
    video_bab.buat_video_mp3(bab, d / "gabung.mp4", lambda t: t, lambda: None, lambda: False, lambda *a: None, log.append,
                             pengenal=lambda mp3, batal: [(x["word"], x["start"], x["end"]) for x in jawab], kunci_groq=["habis", "rahasia"])
    hasil = video_bab.periksa_groq(["habis", "rahasia"])
    server.shutdown()
    assert [x["ok"] for x in hasil] == [False, True] and hasil[0]["ket"].count("limit habis") == 2, hasil
    # turbo limit di semua key -> large-v3 dipakai; key yang ditolak hilang dari kedua model
    pilihan = video_bab.antrean_groq(["a", "b"])
    galat = {("a", "whisper-large-v3-turbo"): 429, ("b", "whisper-large-v3-turbo"): 401}

    def kirim_tiruan(k, m, audio, *x):
        if (k, m) in galat:
            raise video_bab.urllib.error.HTTPError("", galat[k, m], "", None, None)
        return [{"word": m, "start": 0, "end": 1}]

    video_bab._kirim_groq = kirim_tiruan
    assert video_bab.kenali_groq(bab[0][2], pilihan, lambda _: None)[0][0] == "whisper-large-v3"
    assert pilihan == [("a", "whisper-large-v3")], pilihan
    assert (d / "gabung.mp4").stat().st_size > 10000 and not list((d / "_cache").iterdir())
    kepala, isian = diterima[1]
    # key pertama limit -> pindah ke key kedua, tanpa jatuh ke lokal
    assert diterima[0][0] == "Bearer habis" and kepala == "Bearer rahasia" and isian["file"] == nada.read_bytes(), log
    assert isian["timestamp_granularities[]"] == b"word" and isian["response_format"] == b"verbose_json"
    # mode normal: semua lewat Groq; sesudah Groq gagal, sisanya lokal
    urutan = []

    def awan_normal(mp3):
        if len(urutan) == 2:
            raise RuntimeError("limit Groq habis")
        urutan.append("groq " + mp3)

    antre = [(f"bab {i}", f"n{i}", d / f"normal-{i}.json") for i in range(4)]
    video_bab.kenali_semua(antre, lambda m: urutan.append("lokal " + m), awan_normal, lambda: False, lambda _: None, lambda: None, paralel=False)
    assert urutan == ["groq n0", "groq n1", "lokal n2", "lokal n3"], urutan
    # Whisper lokal rusak di mode paralel: semua bab tetap dikerjakan Groq
    def lokal_rusak(mp3):
        raise RuntimeError("Paket pywhispercpp belum terpasang")

    for n in (2, 5):
        urutan = []
        antre = [(f"bab {i}", f"r{i}", d / f"rusak{n}-{i}.json") for i in range(n)]
        video_bab.kenali_semua(antre, lokal_rusak, lambda m: urutan.append(m), lambda: False, lambda _: None, lambda: None)
        assert sorted(urutan) == [f"r{i}" for i in range(n)], urutan
    print("uji_mesin OK")
    if len(sys.argv) > 1:
        subprocess.run([imageio_ffmpeg.get_ffmpeg_exe(), "-v", "error", "-y", "-ss", "5", "-i", str(mp4), "-frames:v", "1", sys.argv[1]], check=True)
