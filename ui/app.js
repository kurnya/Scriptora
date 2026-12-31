const {invoke} = window.__TAURI__.core;
const {listen} = window.__TAURI__.event;
const $ = (s) => document.querySelector(s);
const el = (tag, prop = {}, ...anak) => { const e = Object.assign(document.createElement(tag), prop); e.append(...anak); return e; };
let id = '', aktif = '', urlAudio = '';
// Bila jalur IPC utama Tauri gagal, byte dari Rust tiba sebagai daftar angka, bukan ArrayBuffer.
const urlBerkas = (data, type) => URL.createObjectURL(new Blob([new Uint8Array(data)], {type}));
const status = (t) => { $('#status').textContent = t; };

async function tampilProyek() {
  try {
    const daftar = await invoke('daftar_proyek');
    $('#kisi').replaceChildren();
    for (const p of daftar) {
      const sampul = el('span', {className: 'sampul', textContent: p.info.nama.slice(0, 2).toUpperCase()});
      const inisial = sampul.textContent;
      if (p.maskot) invoke('gambar_maskot', {id: p.id}).then((b) => sampul.replaceChildren(
        el('img', {alt: '', src: urlBerkas(b, 'image/png'), onerror: () => { sampul.textContent = inisial; status(`Sampul ${p.info.nama} tidak bisa ditampilkan.`); }}))).catch((e) => status(String(e)));
      $('#kisi').append(el('div', {className: 'wadah'},
        el('button', {className: 'kartu', onclick: () => buka(p)}, sampul,
          el('span', {className: 'ket'}, el('b', {textContent: p.info.nama}), el('small', {textContent: `${p.audio} audio · ${p.video} video`}))),
        el('div', {className: 'aksikartu'},
          el('button', {className: 'editsampul', textContent: 'Edit sampul', ariaLabel: `Edit sampul ${p.info.nama}`, onclick: () => editSampul(p.id)}),
          el('button', {className: 'hapus', textContent: 'Hapus', ariaLabel: `Hapus ${p.info.nama}`, onclick: () => tanyaHapus(p)}))));
    }
    if (!daftar.length) status('Belum ada proyek. Impor novel dari EPUB untuk memulai.');
  } catch (e) { status(String(e)); }
}

const bar = new Map();
function centangVolume(vol) {
  return el('input', {type: 'checkbox', ariaLabel: `Pilih semua ${vol || 'bab'}`, onclick: (e) => e.stopPropagation(),
    onchange: (e) => { e.target.closest('details').querySelectorAll('.deret:not([hidden]) .pilih').forEach((c) => { c.checked = e.target.checked; }); hitung(); }});
}

async function buka(p) {
  bar.clear();
  pindah('tabbaca');
  id = p.id; aktif = '';
  $('#proyek').hidden = true; $('#kerja').hidden = false;
  $('#namaproyek').textContent = p.info.nama; document.title = `Scriptora — ${p.info.nama}`;
  $('#teks').replaceChildren(el('p', {textContent: 'Pilih satu bab di daftar.'}));
  $('#cari').value = '';
  $('#daftarbab').replaceChildren(el('p', {textContent: 'Memuat daftar bab…'}));
  try {
    const bab = await invoke('daftar_bab', {id});
    const grup = new Map();
    for (const b of bab) {
      if (!grup.has(b.vol)) grup.set(b.vol, []);
      grup.get(b.vol).push(b);
    }
    $('#daftarbab').replaceChildren(...[...grup].map(([vol, isi]) =>
      el('details', {open: grup.size === 1 || isi === [...grup.values()].find((g) => g.length > 1)},
        el('summary', {}, centangVolume(vol), vol || 'Bab'), ...isi.map(baris))));
    hitung();
    muatSuara();
  } catch (e) { $('#daftarbab').replaceChildren(el('p', {textContent: String(e)})); }
}

const labelSuara = (s) => s.startsWith('gemini:') ? s.slice(7) || 'Gemini' : s ? 'Edge' : 'MP3';
const tandaBab = (b) => [b.video.length ? `▶ Video ${b.video.join(', ')}` : '', b.status === 'mp3' ? labelSuara(b.suara || '') : ''].filter(Boolean).join(' · ');
function baris(b) {
  const m = b.judul.match(/^Chapter\s+(\d+)\s*[-:–]?\s*(.*)$/i);
  const tombol = el('button', {className: 'baris', title: b.judul, onclick: () => pilih(b, tombol)},
    el('span', {className: 'no', textContent: m ? m[1] : '–'}), el('span', {className: 'jd', textContent: m ? m[2] || b.judul : b.judul}), el('small', {textContent: tandaBab(b)}));
  const centang = el('input', {type: 'checkbox', className: 'pilih', value: b.stem, ariaLabel: `Pilih ${b.judul}`, onchange: hitung, onclick: pilihRentang});
  const e = el('div', {className: 'deret'}, centang, tombol);
  e.dataset.cari = b.judul.toLowerCase();
  b.tombol = tombol; bar.set(b.stem, b);
  return e;
}

// Shift+klik: semua bab antara klik sebelumnya dan yang ini ikut (yang disembunyikan pencarian dilewati)
let terakhirCentang = null;
function pilihRentang(e) {
  const c = e.target;
  if (e.shiftKey && terakhirCentang) {
    const semua = [...document.querySelectorAll('#daftarbab .deret:not([hidden]) .pilih')];
    const a = semua.indexOf(terakhirCentang), z = semua.indexOf(c);
    if (a >= 0) semua.slice(Math.min(a, z), Math.max(a, z) + 1).forEach((x) => { x.checked = c.checked; });
    hitung();
  }
  terakhirCentang = c;
}

$('#hapuscentang').onclick = () => {
  document.querySelectorAll('#daftarbab input[type=checkbox]').forEach((c) => { c.checked = false; });
  terakhirCentang = null;
  hitung();
};

async function pilih(b, tombol) {
  aktif = b.stem;
  document.querySelectorAll('.baris').forEach((x) => x.setAttribute('aria-current', x === tombol));
  hitung();
  try {
    const bab = await invoke('baca_bab', {id, stem: b.stem});
    if (aktif !== b.stem) return;
    tampilTeks(b, bab);
    if ($('#cerita').hidden) $('#isi').scrollTop = 0;
    hentikan();
    if (b.status !== 'mp3') { $('#judulaudio').textContent = `${b.judul}: belum ada audio`; return; }
    const data = await invoke('audio_bab', {id, stem: b.stem});
    if (aktif !== b.stem) return;
    urlAudio = urlBerkas(data, 'audio/mpeg');
    $('#audio').src = urlAudio;
    $('#audio').playbackRate = +$('#laju').value;
    $('#judulaudio').textContent = b.judul;
  } catch (e) { $('#teks').replaceChildren(el('p', {textContent: String(e)})); }
}

// tiap paragraf bisa dibuang dari suara dan video; berkas aslinya tidak diubah
function tampilTeks(b, bab) {
  const untuk = id;
  const ubah = async (nomor, teks) => {
    try {
      await invoke('hapus_blok', {id: untuk, stem: b.stem, nomor, teks});
      const baru = await invoke('baca_bab', {id: untuk, stem: b.stem});
      if (untuk !== id) return;
      // MP3 bab ini sudah disisihkan
      if (b.status === 'mp3') {
        b.status = 'teks';
        b.tombol.querySelector('small').textContent = tandaBab(b);
        if (aktif === b.stem) { hentikan(); $('#judulaudio').textContent = `${b.judul}: buat ulang MP3-nya`; }
      }
      if (aktif === b.stem) tampilTeks(b, baru);
    } catch (e) { $('#teks').prepend(el('p', {role: 'alert', textContent: String(e)})); }
  };
  $('#teks').replaceChildren(...bab.blok.map((x) => el('div', {className: 'blok'}, el(x.tag, {textContent: x.teks}),
    el('button', {className: 'buang', textContent: '✕', title: 'Hapus paragraf ini', ariaLabel: 'Hapus paragraf ini', onclick: (e) => {
      if (e.target.textContent === '✕') { e.target.textContent = 'Hapus?'; return; }
      ubah(x.nomor, x.teks);
    }}))), el('p', {}, el('button', {textContent: 'Pulihkan paragraf yang dihapus', onclick: () => ubah(0, null)})));
}

function hentikan() {
  $('#audio').pause(); $('#audio').removeAttribute('src'); $('#audio').load();
  if (urlAudio) URL.revokeObjectURL(urlAudio);
  urlAudio = ''; $('#judulaudio').textContent = 'Belum ada audio';
}

$('#cari').oninput = () => {
  const q = $('#cari').value.trim().toLowerCase();
  document.querySelectorAll('#daftarbab details').forEach((d) => {
    let ada = false;
    d.querySelectorAll('.deret').forEach((b) => { b.hidden = !b.dataset.cari.includes(q); ada ||= !b.hidden; });
    d.hidden = !ada; if (q) d.open = ada;
  });
};
// selesai satu bab: lanjut ke bab berikutnya bila sudah ada MP3-nya
$('#audio').onended = async () => {
  const semua = [...bar.values()];
  const b = semua[semua.findIndex((x) => x.stem === aktif) + 1];
  if (b?.status !== 'mp3') return;
  b.tombol.closest('details').open = true;
  b.tombol.scrollIntoView({block: 'nearest'});
  await pilih(b, b.tombol);
  $('#audio').play().catch(() => {});
};
const menit = (d) => isFinite(d) ? `${Math.floor(d / 60)}:${String(Math.floor(d % 60)).padStart(2, '0')}` : '0:00';
function segarkanPemutar() {
  const a = $('#audio'), ada = a.duration > 0;
  $('#main').disabled = $('#geser').disabled = !ada;
  $('#main').classList.toggle('jeda', !a.paused);
  $('#main').ariaLabel = a.paused ? 'Putar' : 'Jeda';
  $('#kini').textContent = menit(a.currentTime); $('#lama').textContent = menit(a.duration);
  const p = ada ? a.currentTime / a.duration : 0;
  $('#geser').value = p * 1000; $('#geser').style.setProperty('--p', `${p * 100}%`);
}
for (const n of ['timeupdate', 'durationchange', 'play', 'pause', 'emptied']) $('#audio').addEventListener(n, segarkanPemutar);
$('#main').onclick = () => { const a = $('#audio'); if (a.paused) a.play().catch(() => {}); else a.pause(); };
$('#geser').oninput = () => { $('#audio').currentTime = $('#geser').value / 1000 * $('#audio').duration; segarkanPemutar(); };
$('#bisu').onclick = () => { const m = $('#audio').muted = !$('#audio').muted; $('#bisu').ariaPressed = m; $('#bisu').textContent = m ? 'Bunyikan' : 'Bisukan'; };
function aturLaju(n) {
  const v = Math.min(3, Math.max(0.5, Math.round((n || 1) * 100) / 100));
  $('#laju').value = v.toFixed(2);
  $('#audio').playbackRate = v;
}
$('#laju').onchange = () => aturLaju(parseFloat($('#laju').value.replace(',', '.')));
$('#lambat').onclick = () => aturLaju(+$('#laju').value - 0.05);
$('#cepat').onclick = () => aturLaju(+$('#laju').value + 0.05);
async function muatProfil() {
  try {
    const p = await invoke('info_profil');
    $('#namapena').value = p.nama_pena;
    $('#maskotprofil').hidden = !p.maskot;
    if (p.maskot) $('#maskotprofil').src = urlBerkas(await invoke('maskot_profil'), 'image/png');
  } catch (e) { $('#pesanprofil').textContent = String(e); }
}
async function ubahProfil(perintah, arg) {
  try { await invoke(perintah, arg); $('#pesanprofil').textContent = 'Tersimpan.'; await muatProfil(); await tampilProyek(); } catch (e) { $('#pesanprofil').textContent = String(e); }
}
function layarGlobal(buka) {
  $('#global').hidden = !buka; $('#proyek').hidden = buka;
}
$('#bukaglobal').onclick = () => { layarGlobal(true); $('#pesanprofil').textContent = ''; muatProfil(); };
$('#tutupglobal').onclick = () => layarGlobal(false);
async function editSampul(untuk) {
  try { await invoke('gambar_proyek', {id: untuk, jenis: 'sampul', hapus: false}); await tampilProyek(); } catch (e) { status(String(e)); }
}
let akanHapus = null;
async function tanyaHapus(p) {
  akanHapus = p.id;
  const teks = (besar) => `${p.audio} audio, ${p.video} video, dan teks proyek ini${besar} akan dibuang dari disk. Tidak bisa dikembalikan.`;
  $('#judulyakin').textContent = `Hapus "${p.info.nama}"?`;
  $('#isiyakin').textContent = teks(''); $('#pesanhapus').textContent = '';
  $('#yakin').showModal();
  try {
    const b = await invoke('ukuran_proyek', {id: p.id});
    if (akanHapus === p.id) $('#isiyakin').textContent = teks(` (${(b / 1048576).toFixed(b < 10485760 ? 1 : 0)} MB)`);
  } catch {}
}
$('#batalhapus').onclick = () => $('#yakin').close();
$('#yahapus').onclick = async () => {
  $('#yahapus').disabled = true;
  try {
    await invoke('hapus_proyek', {id: akanHapus});
    $('#yakin').close(); status(''); await tampilProyek(); status('Proyek dihapus.');
  } catch (e) { $('#pesanhapus').textContent = String(e); }
  $('#yahapus').disabled = false;
};
$('#namapena').onchange = () => ubahProfil('simpan_profil', {namaPena: $('#namapena').value});
$('#pilihprofil').onclick = () => ubahProfil('gambar_profil', {hapus: false});
$('#hapusprofil').onclick = () => ubahProfil('gambar_profil', {hapus: true});
$('#impor').onclick = async () => {
  $('#impor').disabled = true;
  status('Mengimpor…');
  try {
    const baru = await invoke('impor_epub');
    status(baru ? `"${baru}" sudah diimpor.` : '');
    await tampilProyek();
  } catch (e) { status(String(e)); } finally { $('#impor').disabled = false; }
};
$('#kembali').onclick = () => { aktif = ''; hentikan(); $('#kerja').hidden = true; $('#proyek').hidden = false; document.title = 'Scriptora'; status(''); tampilProyek(); };
$('#folder').onclick = () => invoke('buka_folder', {id}).catch((e) => { $('#judulaudio').textContent = String(e); });
tampilProyek();

// Lebar daftar bab, diingat per komputer.
const simpan = (k, v) => { try { localStorage.setItem(k, v); } catch {} };
const ingat = (k) => { try { return localStorage.getItem(k); } catch { return null; } };
function aturLebar(px) {
  const l = Math.round(Math.min(Math.max(px, 220), Math.max(220, innerWidth / 2)));
  $('#kerja').style.setProperty('--lebar', `${l}px`);
  return l;
}
$('#gagang').onpointerdown = (e) => {
  const g = e.currentTarget;
  e.preventDefault();
  g.setPointerCapture(e.pointerId);
  g.onpointermove = (m) => aturLebar(m.clientX);
  g.onlostpointercapture = () => { g.onpointermove = null; simpan('lebar', $('#kerja nav').offsetWidth); };
};
$('#gagang').onkeydown = (e) => {
  const arah = {ArrowLeft: -20, ArrowRight: 20}[e.key];
  if (!arah) return;
  e.preventDefault();
  simpan('lebar', aturLebar($('#kerja nav').offsetWidth + arah));
};
if (ingat('lebar')) aturLebar(Number(ingat('lebar')));
