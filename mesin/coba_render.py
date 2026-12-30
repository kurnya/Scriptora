"""Percobaan perender.  Jendela: py mesin\\coba_render.py   Tanpa jendela: tambahkan paket.zip --tanpa-jendela

Zip berisi index.html (canvas #c + window.__RENDER__ {drawFrame, TOTAL, FPS}) dan satu .wav.
Frame digambar dan di-encode di dalam Edge/Chrome, ffmpeg hanya menggabungkan suaranya.
Zip tidak dihapus. Kode di zip berjalan di profil kosong tanpa akses internet.
"""
import argparse, http.server, json, os, queue, shutil, subprocess, sys, tempfile, threading, time, zipfile
from pathlib import Path

# default-src 'none': kode dari zip tidak bisa memuat atau mengirim apa pun ke luar
CSP = ('<meta http-equiv="Content-Security-Policy" content="default-src \'none\'; script-src \'unsafe-inline\' \'unsafe-eval\'; '
       'style-src \'unsafe-inline\'; img-src data: blob:; font-src data:; connect-src \'self\'">')

PEREKAM = """<script>
(async () => {
  const kirim = (jalur, isi) => fetch(jalur, {method: 'POST', body: isi});
  try {
    await document.fonts.ready;
    const R = window.__RENDER__, c = document.getElementById('c'), g = c.getContext('2d');
    const fps = R.FPS, total = Math.round(R.TOTAL * fps);
    const dasar = {codec: 'avc1.640033', width: c.width, height: c.height, framerate: fps, bitrate: __BITRATE__, avc: {format: 'annexb'}};
    let cfg = {...dasar, hardwareAcceleration: 'prefer-hardware'};
    if (!(await VideoEncoder.isConfigSupported(cfg)).supported) cfg = {...dasar, hardwareAcceleration: 'no-preference'};
    const gl = document.createElement('canvas').getContext('webgl');
    const info = gl && gl.getExtension('WEBGL_debug_renderer_info');
    await kirim('/info', JSON.stringify({total, fps, encoder: cfg.hardwareAcceleration, gpu: info ? gl.getParameter(info.UNMASKED_RENDERER_WEBGL) : 'tidak ada'}));
    let antre = [], galat;
    const enc = new VideoEncoder({
      output: (p) => { const b = new Uint8Array(p.byteLength); p.copyTo(b); antre.push(b); },
      error: (e) => { galat = e; },
    });
    enc.configure(cfg);
    for (let i = 0; i < total; i++) {
      g.clearRect(0, 0, c.width, c.height);
      R.drawFrame(g, i / fps);
      const f = new VideoFrame(c, {timestamp: Math.round(i * 1e6 / fps), duration: Math.round(1e6 / fps)});
      enc.encode(f, {keyFrame: i % (fps * 3) === 0});
      f.close();
      while (enc.encodeQueueSize > 8) await new Promise((r) => setTimeout(r, 1));
      if (galat) throw galat;
      if (i % fps === fps - 1) { await kirim('/video', new Blob(antre.splice(0))); await kirim('/maju', String(i + 1)); }
    }
    await enc.flush();
    await kirim('/video', new Blob(antre.splice(0)));
    await kirim('/selesai', '');
  } catch (e) { await kirim('/galat', String(e && e.stack || e)); }
})();
</script>"""


def cari_browser(pilihan):
    calon = [pilihan, shutil.which('msedge'), shutil.which('chrome'), shutil.which('chromium')]
    for akar in ('PROGRAMFILES(X86)', 'PROGRAMFILES', 'LOCALAPPDATA'):
        if os.environ.get(akar):
            calon += [os.path.join(os.environ[akar], r'Microsoft\Edge\Application\msedge.exe'),
                      os.path.join(os.environ[akar], r'Google\Chrome\Application\chrome.exe')]
    for p in calon:
        if p and os.path.isfile(p):
            return p
    raise RuntimeError('Edge/Chrome tidak ditemukan.')


def cari_ffmpeg():
    try:
        import imageio_ffmpeg
        return imageio_ffmpeg.get_ffmpeg_exe()
    except ImportError:
        if shutil.which('ffmpeg'):
            return shutil.which('ffmpeg')
        raise RuntimeError('ffmpeg tidak ada: py -3 -m pip install imageio-ffmpeg')


TANPA_JENDELA = getattr(subprocess, 'CREATE_NO_WINDOW', 0)
MUTU = {'Hemat (file kecil)': 2_500_000, 'Sedang': 4_000_000, 'Tajam (file besar)': 8_000_000}


def render(paket, catat, maju, bitrate=4_000_000, batal=None, browser=None, keluaran=None):
    """Zip menjadi MP4 di sebelahnya. Gagal atau dibatalkan = RuntimeError; zip tidak disentuh."""
    paket, browser, ffmpeg = Path(paket).resolve(), cari_browser(browser), cari_ffmpeg()
    batal = batal or threading.Event()
    hasil = Path(keluaran) if keluaran else paket.with_suffix('.mp4')
    mulai = time.time()

    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp, zipfile.ZipFile(paket) as z:
        # hanya dua berkas yang dibaca, dengan nama tujuan sendiri: isi zip tidak bisa menulis ke mana-mana
        nama = z.namelist()
        halaman = next((n for n in nama if n.split('/')[-1] == 'index.html'), None)
        suara = next((n for n in nama if n.lower().endswith('.wav')), None)
        if not halaman or not suara:
            raise RuntimeError('Zip harus berisi index.html dan satu berkas .wav.')
        html = (CSP + z.read(halaman).decode('utf-8') + PEREKAM.replace('__BITRATE__', str(bitrate))).encode('utf-8')
        wav, video = Path(tmp, 'suara.wav'), Path(tmp, 'video.h264')
        wav.write_bytes(z.read(suara))

        keadaan = {'akhir': None, 'kabar': time.time(), 'total': 0}
        with video.open('wb') as keluar:
            class Layani(http.server.BaseHTTPRequestHandler):
                def log_message(self, *_):
                    pass

                def do_GET(self):
                    self.send_response(200 if self.path == '/' else 404)
                    self.send_header('Content-Type', 'text/html; charset=utf-8')
                    self.end_headers()
                    if self.path == '/':
                        self.wfile.write(html)

                def do_POST(self):
                    isi = self.rfile.read(int(self.headers.get('Content-Length', 0)))
                    keadaan['kabar'] = time.time()
                    if self.path == '/video':
                        keluar.write(isi)
                    elif self.path == '/info':
                        d = json.loads(isi)
                        keadaan.update(total=d['total'], fps=d['fps'])
                        catat(f"GPU     : {d['gpu']}\nEncoder : {d['encoder']}\nFrame   : {d['total']}")
                    elif self.path == '/maju':
                        n = int(isi)
                        maju(n, keadaan['total'], n / (time.time() - mulai))
                    elif self.path in ('/selesai', '/galat'):
                        keadaan['akhir'] = isi.decode('utf-8', 'replace') if self.path == '/galat' else ''
                    self.send_response(204)
                    self.end_headers()

            server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Layani)
            threading.Thread(target=server.serve_forever, daemon=True).start()
            proses = subprocess.Popen([
                browser, '--headless=new', '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1', '--enable-gpu', '--ignore-gpu-blocklist', '--no-first-run',
                f'--user-data-dir={Path(tmp, "profil")}', f'http://127.0.0.1:{server.server_port}/',
                *(['--no-sandbox'] if hasattr(os, 'geteuid') and os.geteuid() == 0 else []),
            ], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            try:
                while keadaan['akhir'] is None:
                    if batal.is_set():
                        keadaan['akhir'] = 'Dibatalkan.'
                        break
                    if time.time() - keadaan['kabar'] > 120 or proses.poll() is not None:
                        keadaan['akhir'] = 'Browser berhenti atau tidak memberi kabar 2 menit.'
                        break
                    time.sleep(0.5)
            finally:
                proses.kill()
                proses.wait()
                server.shutdown()
        if keadaan['akhir']:
            raise RuntimeError(keadaan['akhir'])
        subprocess.run([ffmpeg, '-v', 'error', '-y', '-framerate', str(keadaan['fps']), '-i', str(video), '-i', str(wav),
                        # aliran mentah tidak membawa waktu; diberi ulang dari nomor frame
                        '-c:v', 'copy', '-bsf:v', f"setts=ts=N/({keadaan['fps']}*TB)", '-c:a', 'aac', '-b:a', '192k', '-shortest', '-movflags', '+faststart', str(hasil)], check=True, creationflags=TANPA_JENDELA)

    catat(f'Selesai dalam {time.time() - mulai:.0f} detik, {hasil.stat().st_size / 1e6:.0f} MB -> {hasil}')
    return hasil


def jendela(browser=None, awal=''):
    import tkinter as tk
    from tkinter import filedialog, ttk

    akar = tk.Tk()
    akar.title('Scriptora: coba render')
    akar.minsize(560, 380)
    kabar, batal = queue.Queue(), threading.Event()
    berkas, mutu, hasil = tk.StringVar(value=awal), tk.StringVar(value='Sedang'), []

    isi = ttk.Frame(akar, padding=14)
    isi.pack(fill='both', expand=True)
    isi.columnconfigure(0, weight=1)
    isi.rowconfigure(5, weight=1)

    ttk.Label(isi, text='Berkas zip dari AI').grid(row=0, column=0, sticky='w')
    ttk.Entry(isi, textvariable=berkas).grid(row=1, column=0, sticky='ew', padx=(0, 8))

    def pilih():
        p = filedialog.askopenfilename(filetypes=[('Zip', '*.zip')])
        if p:
            berkas.set(p)

    tombol_pilih = ttk.Button(isi, text='Pilih zip…', command=pilih)
    tombol_pilih.grid(row=1, column=1, sticky='ew')

    baris = ttk.Frame(isi)
    baris.grid(row=2, column=0, columnspan=2, sticky='w', pady=10)
    ttk.Label(baris, text='Mutu').pack(side='left')
    ttk.Combobox(baris, textvariable=mutu, values=list(MUTU), state='readonly', width=20).pack(side='left', padx=8)
    tombol_render = ttk.Button(baris, text='Render')
    tombol_render.pack(side='left')
    tombol_batal = ttk.Button(baris, text='Batal', command=batal.set, state='disabled')
    tombol_batal.pack(side='left', padx=8)

    batang = ttk.Progressbar(isi)
    batang.grid(row=3, column=0, columnspan=2, sticky='ew')
    status = ttk.Label(isi, text='Siap.')
    status.grid(row=4, column=0, columnspan=2, sticky='w', pady=4)
    log = tk.Text(isi, height=10, wrap='word', state='disabled')
    log.grid(row=5, column=0, columnspan=2, sticky='nsew')

    def buka(p):
        if hasattr(os, 'startfile'):
            os.startfile(p)

    bawah = ttk.Frame(isi)
    bawah.grid(row=6, column=0, columnspan=2, sticky='w', pady=(10, 0))
    tombol_putar = ttk.Button(bawah, text='Putar video', state='disabled', command=lambda: buka(hasil[0]))
    tombol_putar.pack(side='left')
    tombol_folder = ttk.Button(bawah, text='Buka folder', state='disabled', command=lambda: buka(hasil[0].parent))
    tombol_folder.pack(side='left', padx=8)

    def tulis(teks):
        log.configure(state='normal')
        log.insert('end', teks + '\n')
        log.see('end')
        log.configure(state='disabled')

    def kerja(paket, bitrate):
        try:
            kabar.put(('jadi', render(paket, lambda t: kabar.put(('catat', t)), lambda *a: kabar.put(('maju', a)),
                                      bitrate, batal, browser)))
        except Exception as e:
            kabar.put(('gagal', str(e)))

    utas = []

    def sibuk(ya):
        for t in (tombol_render, tombol_pilih):
            t.configure(state='disabled' if ya else 'normal')
        tombol_batal.configure(state='normal' if ya else 'disabled')

    def mulai():
        if not Path(berkas.get()).is_file():
            status.configure(text='Pilih berkas zip dulu.')
            return
        batal.clear()
        sibuk(True)
        for t in (tombol_putar, tombol_folder):
            t.configure(state='disabled')
        batang.configure(value=0)
        status.configure(text='Menyiapkan…')
        utas[:] = [threading.Thread(target=kerja, args=(berkas.get(), MUTU[mutu.get()]))]
        utas[0].start()

    tombol_render.configure(command=mulai)

    # Tk hanya boleh disentuh dari utas utama; kabar dari perender diambil di sini
    def periksa():
        while not kabar.empty():
            jenis, nilai = kabar.get()
            if jenis == 'catat':
                tulis(nilai)
            elif jenis == 'maju':
                n, total, fps = nilai
                batang.configure(maximum=total, value=n)
                status.configure(text=f'{n} dari {total} frame, {fps:.0f} fps, sisa sekitar {(total - n) / max(fps, 1):.0f} detik')
            else:
                sibuk(False)
                if jenis == 'jadi':
                    hasil[:] = [nilai]
                    status.configure(text='Selesai.')
                    for t in (tombol_putar, tombol_folder):
                        t.configure(state='normal')
                else:
                    status.configure(text='Tidak jadi.')
                    tulis('Gagal: ' + nilai)
        akar.after(200, periksa)

    def tutup():
        batal.set()
        for u in utas:
            u.join(10)  # browser dimatikan dan folder sementara dibersihkan dulu
        akar.destroy()

    akar.protocol('WM_DELETE_WINDOW', tutup)
    periksa()
    return akar, mulai, status


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('zip', nargs='?')
    ap.add_argument('--browser')
    ap.add_argument('--tanpa-jendela', action='store_true')
    ap.add_argument('--keluar', help='tujuan MP4; bawaan: di sebelah zip')
    ap.add_argument('--pipa', action='store_true', help='dipakai aplikasi: baris apa pun di stdin, atau stdin ditutup, = batal')
    a = ap.parse_args()
    if a.zip and a.tanpa_jendela:
        batal = threading.Event()
        if a.pipa:
            # aplikasi ditutup = stdin ditutup, jadi browsernya ikut dimatikan
            threading.Thread(target=lambda: (sys.stdin.readline(), batal.set()), daemon=True).start()
        try:
            render(a.zip, lambda t: print(t, flush=True), lambda n, total, fps: print(f'MAJU {n} {total} {fps:.0f}', flush=True),
                   batal=batal, browser=a.browser, keluaran=a.keluar)
        except Exception as e:
            print('GALAT ' + ' '.join(str(e).split()), flush=True)
            sys.exit(1)
    else:
        jendela(a.browser, a.zip or '')[0].mainloop()


if __name__ == '__main__':
    main()
