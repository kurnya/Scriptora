// Tab Cerita: naskah per bab dan desain karakter.
let naskahUntuk = '';
const cerita = {sibuk: ''};
let judulRender = ''; // bab yang sedang dirender; kosong = tidak ada

// video yang sudah dirender tetapi belum disimpan
let tinjauan = null;

function tampilTinjauan() {
  const ada = tinjauan && tinjauan.untuk === id && tinjauan.stem === ceritaStem;
  $('#tinjau').hidden = !ada;
  if (ada) {
    $('#judultinjau').textContent = tinjauan.nama;
    $('#simpanrender').textContent = tinjauan.ganti ? 'Simpan, ganti video lama' : 'Simpan ke tab Video';
  }
  tampilKartuBuat();
}

// bab yang sudah punya video tidak menawarkan render baru; kartu render hanya muncul untuk kemajuan dan pesan
function tampilKartuBuat() {
  const ada = !$('#videobab').hidden;
  $('#renderzip').hidden = ada;
  $('#kartubuat').hidden = ada && !judulRender && !$('#pesanrender').textContent;
}

const lepas = (v) => { v.pause(); v.removeAttribute('src'); v.load(); };

// video tersimpan milik bab yang sedang dibuka
async function tampilVideoBab() {
  const untuk = id, stem = ceritaStem, kartu = $('#videobab');
  const kini = () => untuk === id && stem === ceritaStem;
  kartu.querySelectorAll('video').forEach(lepas);
  kartu.hidden = true; kartu.replaceChildren(); tampilKartuBuat();
  try {
    const daftar = (await invoke('daftar_short', {id: untuk})).filter((v) => v.stem === stem);
    const isi = await Promise.all(daftar.map(async (v) => {
      const pemutar = el('video', {controls: true, preload: 'metadata', ariaLabel: `Video ${v.file}`});
      pemutar.src = window.__TAURI__.core.convertFileSrc(await invoke('putar_short', {id: untuk, no: v.no}));
      return el('div', {className: 'videosimpan'}, pemutar, el('small', {textContent: v.file}),
        // yang sudah diunggah tidak bisa diganti lagi
        v.unggah?.youtube || v.unggah?.tiktok
          ? el('small', {textContent: `Sudah diunggah ke ${[v.unggah.youtube && 'YouTube', v.unggah.tiktok && 'TikTok'].filter(Boolean).join(' dan ')}, jadi tidak bisa diganti.`})
          : el('p', {className: 'tombol'},
            el('button', {textContent: 'Ganti dengan video…', onclick: () => gantiVideo(untuk, v.no)}),
            el('button', {textContent: 'Ganti dengan zip…', onclick: () => mulaiRender(untuk, stem, v.no)})));
    }));
    if (!kini() || !isi.length) return;
    kartu.replaceChildren(el('h2', {textContent: 'Video bab ini'}), ...isi);
    kartu.hidden = false; tampilKartuBuat();
  } catch (e) {
    if (kini()) { $('#pesanrender').textContent = String(e); tampilKartuBuat(); }
  }
}

async function gantiVideo(untuk, no) {
  // pemutar dilepas dulu supaya berkasnya bisa diganti
  document.querySelectorAll('#videobab video').forEach(lepas);
  $('#kartushort').replaceChildren();
  let pesan = '';
  try { pesan = await invoke('ganti_short', {id: untuk, no}) || ''; } catch (e) { pesan = String(e); }
  if (untuk !== id) return;
  $('#pesanrender').textContent = pesan;
  tampilVideoBab();
}

const lepasVideo = () => lepas($('#videorender')); // supaya berkasnya bisa dipindahkan

async function mulaiRender(untuk, stem, ganti = null) {
  const pesan = $('#pesanrender'), maju = $('#majurender');
  judulRender = bar.get(stem)?.judul || stem;
  for (const e of ['#renderzip', '#ulangrender', '#simpanrender']) $(e).disabled = true;
  $('#batalrender').hidden = false; maju.hidden = false; maju.value = 0;
  pesan.textContent = `${judulRender}: menunggu zip…`;
  tampilKartuBuat();
  try {
    const jalur = await proses(`render ${judulRender} (pilih zip, lalu render)`, 'render', () => invoke('render_short', {id: untuk, stem, ganti, proyek: folderProyek()}));
    if (!jalur) catat('Render dibatalkan, tidak ada video baru.', 'render');
    if (jalur) {
      tinjauan = {untuk, stem, ganti, nama: judulRender};
      $('#videorender').src = window.__TAURI__.core.convertFileSrc(jalur);
      tampilTinjauan();
    }
    pesan.textContent = jalur ? `${judulRender}: selesai. Tinjau videonya di bawah.` : '';
    if (jalur) tampilPerabot();
  } catch (e) {
    // gagal atau dibatalkan: hasil sebelumnya sudah diganti, jadi tidak ada yang bisa disimpan
    tinjauan = null; lepasVideo(); tampilTinjauan();
    pesan.textContent = `${judulRender}: ${e}`;
  }
  judulRender = ''; maju.hidden = true;
  for (const e of ['#renderzip', '#ulangrender', '#simpanrender']) $(e).disabled = false;
  $('#batalrender').hidden = true;
  tampilKartuBuat();
}
$('#renderzip').onclick = () => mulaiRender(id, ceritaStem);
$('#ulangrender').onclick = () => { $('#videorender').pause(); mulaiRender(tinjauan.untuk, tinjauan.stem, tinjauan.ganti); };
$('#batalrender').onclick = () => invoke('batal_render');
listen('render-maju', (e) => {
  if (!judulRender) return;
  const {n, total, fps} = e.payload;
  $('#majurender').max = total || 1; $('#majurender').value = n;
  catatMaju('render', `merender ${judulRender}`, n, total, ` (frame ${n}/${total}, ${fps} fps${fps > 0 ? `, sisa sekitar ${lama((total - n) / fps * 1000)}` : ''})`);
  $('#pesanrender').textContent = `${judulRender}: ${n} dari ${total} frame, ${fps} fps`;
  if (tinjauan) { tinjauan = null; lepasVideo(); tampilTinjauan(); }
});
$('#simpanrender').onclick = async () => {
  const tombol = $('#simpanrender'), src = $('#videorender').src;
  tombol.disabled = true; lepasVideo();
  if (tinjauan.ganti) { document.querySelectorAll('#videobab video').forEach(lepas); $('#kartushort').replaceChildren(); }
  try {
    $('#pesanrender').textContent = `${tinjauan.nama}: ${await invoke('simpan_render')}`;
    tinjauan = null; tampilTinjauan();
  } catch (e) { $('#videorender').src = src; $('#pesanrender').textContent = String(e); }
  tampilVideoBab();
  tombol.disabled = false;
};

// bab yang halaman detailnya terbuka; kosong = daftar bab
let ceritaStem = '', gulirDaftar = 0;
const volumeTerbuka = new Set();
let halamanCerita = ''; // '' = daftar/detail, atau 'kamus'

function bukaHalaman(h) {
  halamanCerita = h;
  hentikanShort(); $('#videorender').pause();
  tampilCerita();
  $('#isi').scrollTop = 0;
}
$('#bukakamus').onclick = $('#jeniscerita-kamus').onclick = () => bukaHalaman('kamus');
$('#balikkamus').onclick = () => bukaHalaman('');

async function tampilKamus() {
  const untuk = id;
  $('#balikkamus').parentElement.hidden = !ceritaStem;
  try {
    const [semua, latar] = await Promise.all([invoke('semua_tokoh', {id: untuk}), invoke('semua_latar', {id: untuk})]);
    if (untuk !== id || halamanCerita !== 'kamus') return;
    $('#daftarlatarkamus').replaceChildren(...latar.map((t) => kartuLatar(untuk, t, latar)));
    $('#daftartokoh').replaceChildren(...(semua.length ? semua.map((t) => kartuTokoh(untuk, t, semua))
      : [el('p', {textContent: 'Belum ada karakter. Tambahkan di atas, atau buat cerita pertama.'})]));
    saringTokoh();
  } catch (e) { $('#pesankamus').textContent = String(e); }
}

$('#tambahtokoh').onsubmit = async (e) => {
  e.preventDefault();
  try {
    await invoke('tambah_tokoh', {id, nama: $('#namatokoh').value});
    tokohTerbuka.add(`${id}/${$('#namatokoh').value.trim()}`);
    $('#namatokoh').value = $('#caritokoh').value = ''; $('#pesankamus').textContent = 'Karakter ditambahkan.';
    await tampilKamus();
  } catch (x) { $('#pesankamus').textContent = String(x); }
};

const tokohTerbuka = new Set();

// semua kata harus ada di nama atau isian karakter itu
function saringTokoh() {
  const kata = $('#caritokoh').value.toLowerCase().split(/\s+/).filter(Boolean);
  const semua = [...$('#halamankamus').querySelectorAll('details.karakter')];
  for (const d of semua) {
    const isi = [d.querySelector('summary b').textContent, ...[...d.querySelectorAll('input,textarea')].map((x) => x.value)].join(' ').toLowerCase();
    d.hidden = !kata.every((k) => isi.includes(k));
  }
  const cocok = semua.filter((d) => !d.hidden).length;
  $('#hasilcari').textContent = kata.length ? (cocok ? `${cocok} dari ${semua.length} entri` : 'Tidak ada entri yang cocok.') : '';
}
$('#caritokoh').oninput = saringTokoh;

// satu karakter di daftar, detailnya muncul saat ditekan; setiap perubahan langsung disimpan
function kartuTokoh(untuk, t, semua) {
  const arg = {id: untuk, jenis: 'tokoh', nama: t.nama};
  const ket = el('small', {role: 'status'});
  const coba = async (kerja) => { try { await kerja(); } catch (e) { ket.textContent = String(e); } };
  const gambar = el('img', {alt: `Gambar ${t.nama}`, hidden: true});
  const muat = async () => { gambar.src = urlBerkas(await invoke('gambar_aset', arg), 'image/png'); gambar.hidden = false; };
  const ciri = el('textarea', {rows: 3, value: t.ciri || '', ariaLabel: `Ciri ${t.nama}`, placeholder: 'Ciri kepala: rambut, mata, topi'});
  const suara = el('input', {value: t.suara || '', ariaLabel: `Suara ${t.nama}`});
  const comboSuara = pilihSuara(suara);
  const atribut = el('tbody', {});
  const ringkas = el('small', {});
  const tampilRingkas = () => { ringkas.textContent = [suara.value.trim() || 'Suara bawaan', `${atribut.children.length} atribut`].join(' · '); };
  // disimpan tetap sebagai "jenis: rincian" per baris, seperti yang dibaca prompt
  const simpan = () => coba(async () => {
    const teks = [...atribut.children].map((b) => {
      const [j, r] = [...b.querySelectorAll('input,textarea')].map((x) => x.value.replace(/\s+/g, ' ').trim());
      return j && r ? `${j}: ${r}` : r;
    }).filter(Boolean).join('\n');
    await invoke('simpan_aset', {...arg, ciri: ciri.value, suara: suara.value.trim(), atribut: teks});
    ket.textContent = 'Tersimpan.'; tampilRingkas();
  });
  const barisAtribut = (teks) => {
    const i = teks.indexOf(':');
    const jenis = el('input', {value: i < 0 ? '' : teks.slice(0, i).trim(), placeholder: 'jenis', ariaLabel: `Jenis atribut ${t.nama}`});
    const rincian = el('textarea', {rows: 2, value: teks.slice(i + 1).trim(), placeholder: 'rincian, mis. hijau toska #2f7f78', ariaLabel: `Rincian atribut ${t.nama}`});
    const warna = el('span', {});
    const tampilWarna = () => warna.replaceChildren(...(rincian.value.match(/#[0-9a-f]{6}/gi) || []).map((p) => {
      const w = el('span', {className: 'warna', title: p});
      w.style.background = p;
      return w;
    }));
    const baris = el('tr', {}, el('td', {}, jenis), el('td', {}, rincian, warna),
      el('td', {}, el('button', {type: 'button', textContent: '×', ariaLabel: `Hapus atribut ${t.nama}`, onclick: () => { baris.remove(); simpan(); }})));
    jenis.onchange = simpan;
    rincian.onchange = () => { tampilWarna(); simpan(); };
    tampilWarna();
    return baris;
  };
  atribut.replaceChildren(...(t.atribut || '').split('\n').filter((b) => b.trim()).map(barisAtribut));
  ciri.onchange = suara.onchange = simpan;
  if (t.gambar) coba(muat);
  tampilRingkas();
  const isian = (label, isi) => el('div', {className: 'isian'}, el('span', {textContent: label}), isi);
  const tabel = el('table', {},
    el('thead', {}, el('tr', {}, ...['Jenis', 'Rincian', ''].map((textContent) => el('th', {textContent, scope: 'col'})))), atribut);
  const d = el('details', {className: 'karakter', open: tokohTerbuka.has(`${untuk}/${t.nama}`)},
    el('summary', {}, el('b', {textContent: t.nama}), ringkas),
    el('div', {className: 'isikarakter'},
      el('div', {className: 'duaisian'},
        el('div', {}, isian('Suara', comboSuara), isian('Ciri kepala', ciri)),
        el('div', {className: 'gambartokoh'}, gambar,
          el('button', {type: 'button', textContent: 'Salin prompt', onclick: () => coba(async () => { await navigator.clipboard.writeText(GAMBAR.tokoh(t.nama, ciri.value)); ket.textContent = 'Prompt disalin.'; })}),
          el('button', {type: 'button', textContent: 'Pilih gambar', onclick: () => coba(async () => { if (await invoke('pilih_gambar_aset', arg)) await muat(); })}))),
      tabel,
      el('div', {className: 'kakitokoh'},
        el('button', {type: 'button', textContent: '+ Tambah atribut', onclick: () => { atribut.append(barisAtribut('')); tampilRingkas(); atribut.lastChild.querySelector('input').focus(); }}),
        ket),
      aturEntri(untuk, 'tokoh', t, semua, ket)));
  d.ontoggle = () => { if (d.open) tokohTerbuka.add(`${untuk}/${t.nama}`); else tokohTerbuka.delete(`${untuk}/${t.nama}`); };
  return d;
}

// gabung dan hapus, sama untuk tokoh dan latar; keduanya perlu ditekan dua kali
function aturEntri(untuk, jenis, t, semua, ket) {
  const duaKali = (label, yakin, kerja) => {
    const b = el('button', {type: 'button', className: 'hapus', textContent: label, onclick: async () => {
      if (b.textContent === label) { b.textContent = yakin(); return; }
      try { await kerja(); await tampilKamus(); } catch (e) { ket.textContent = String(e); }
    }});
    b.onblur = () => { b.textContent = label; };
    return b;
  };
  const ke = el('select', {ariaLabel: `Gabung ${t.nama} ke`}, el('option', {value: '', textContent: 'Gabung ke…'}),
    ...semua.filter((x) => x.nama !== t.nama).map((x) => el('option', {value: x.nama, textContent: x.nama})));
  const gabung = duaKali('Gabung', () => `Yakin? "${t.nama}" lebur ke "${ke.value}"`, () => invoke('gabung_aset', {id: untuk, jenis, dari: t.nama, ke: ke.value}));
  gabung.disabled = true;
  ke.onchange = () => { gabung.disabled = !ke.value; gabung.textContent = 'Gabung'; };
  return el('div', {className: 'aturentri'},
    t.alias ? el('small', {textContent: `Juga dikenal sebagai: ${t.alias.split('\n').join(', ')}`}) : '',
    el('p', {className: 'tombol'}, ke, gabung, duaKali('Hapus', () => 'Yakin hapus?', () => invoke('hapus_aset', {id: untuk, jenis, nama: t.nama}))));
}

function kartuLatar(untuk, t, semua) {
  const kunci = `${untuk}/latar/${t.nama}`;
  const isi = barisLatar(untuk, t);
  isi.querySelector('b').remove();
  isi.append(aturEntri(untuk, 'latar', t, semua, isi.querySelector('[role=status]')));
  const d = el('details', {className: 'karakter', open: tokohTerbuka.has(kunci)},
    el('summary', {}, el('b', {textContent: t.nama})), el('div', {className: 'isikarakter'}, isi));
  d.ontoggle = () => { if (d.open) tokohTerbuka.add(kunci); else tokohTerbuka.delete(kunci); };
  return d;
}

function bukaCerita(stem) {
  if (!ceritaStem) gulirDaftar = $('#isi').scrollTop;
  ceritaStem = stem; shortBab = ''; halamanCerita = '';
  tampilCerita();
  $('#isi').scrollTop = stem ? 0 : gulirDaftar;
}
$('#balikcerita').onclick = () => bukaCerita('');

// bab di luar volume (pengantar) tidak ikut didaftar, kecuali novelnya memang tidak punya volume
function babCerita() {
  const semua = [...bar.values()];
  return semua.some((b) => b.vol) ? semua.filter((b) => b.vol) : semua;
}

async function tampilDaftarCerita() {
  const untuk = id;
  const [berkas, video] = await Promise.all(['daftar_cerita', 'daftar_short'].map((c) => invoke(c, {id: untuk}).catch(() => [])));
  const ada = new Set(berkas), terbit = babTerbit(video);
  if (untuk !== id || ceritaStem) return;
  const grup = new Map();
  for (const b of babCerita()) {
    if (!grup.has(b.vol)) grup.set(b.vol, []);
    grup.get(b.vol).push(b);
  }
  $('#pilihcerita').replaceChildren(...[...grup].map(([vol, isi]) => {
    const kunci = `${untuk}/${vol}`, jadi = isi.filter((b) => ada.has(b.stem)).length;
    const d = el('details', {className: 'kotak', open: grup.size === 1 || volumeTerbuka.has(kunci)},
      el('summary', {}, vol || 'Bab', el('small', {textContent: `${jadi} dari ${isi.length} bab ada cerita`})),
      // yang videonya sudah publish turun ke bawah; urutan selebihnya tetap
      ...[...isi].sort((a, b) => terbit.has(a.stem) - terbit.has(b.stem)).map((b) => el('button', {className: 'baris', title: b.judul, onclick: () => bukaCerita(b.stem)},
        el('span', {className: 'jd', textContent: b.judul}),
        el('small', {textContent: cerita.sibuk === `${untuk}/${b.stem}` ? 'menulis…' : [ada.has(b.stem) && '✓ ada cerita', terbit.has(b.stem) && '✓ publish'].filter(Boolean).join(' · ')}))));
    d.ontoggle = () => { if (d.open) volumeTerbuka.add(kunci); else volumeTerbuka.delete(kunci); };
    return d;
  }));
}

// teks tetap: sama di setiap bab supaya gambar dan animasinya konsisten
const GAMBAR = {
  tokoh: (nama, ciri) => `Character sheet for a 2D animation: the HEAD ONLY of an original cartoon character named ${nama}. `
    + `Features: ${ciri}. Flat colors, thick dark outline, big round head, cream skin, cute simple face, no neck, no body, no text. `
    + `Four views of the same head in a 2x2 grid, all facing front, in this order: top left neutral, top right happy, `
    + `bottom left surprised, bottom right sad. Plain pure white background.`,
  latar: (nama, ciri) => `Background for a vertical 9:16 2D animation: ${nama}. ${ciri}. Flat colors, thick dark outline, `
    + `simple shapes, soft limited palette, no characters, no text. Keep the lower third as an open floor for characters to stand on.`,
};

// bagian yang berbeda antara "hanya kode" (zip, dirender aplikasi) dan "dengan video"
const HASIL = {
  kode: {
    format: '- Video potrait 1080x1920, 30 fps. JANGAN merender video: aplikasi saya yang merender. Kirim satu berkas ZIP berisi kodenya saja.\n- Isi ZIP hanya dua berkas: index.html dan satu berkas .wav. index.html berdiri sendiri (semua JavaScript, data, dan gaya ditulis di dalamnya; tanpa berkas lain, tanpa CDN, tanpa internet, tanpa font unduhan). Jangan pakai tipe Motion.\n- Kontrak perender (wajib persis): ada <canvas id="c" width="1080" height="1920">, dan window.__RENDER__ = {TOTAL: durasi dalam detik, FPS: 30, drawFrame(g, t)}. drawFrame menggambar satu frame utuh pada waktu t di context 2D g, langsung selesai (tanpa async), dan hasilnya hanya bergantung pada t: jangan pakai requestAnimationFrame, Date.now, atau Math.random tanpa benih.',
    suara: '- Suara narasi dan dialog jangan dibuat sendiri. Pakai berkas suara terlampir (Bagian 1, Bagian 2, dst. diurutkan menurut nomornya) dan gabungkan menjadi satu .wav di ZIP, dengan jeda pembuka dan penutup, sehingga panjangnya sama dengan TOTAL. Cocokkan waktu tiap adegan dan gerak mulut dengannya (data gerak mulut ditulis di index.html). Kalau tidak ada berkas suara terlampir, minta dulu.',
    efek: '- WAJIB beri suara latar dan efek suara yang halus dan ringan sesuai konteks cerita, dibuat dengan code (tanpa berkas unduhan), lalu dicampur ke .wav itu.\n  - Suara latar lembut menurut tempat (ruangan: detak jam dan desis lampu gas; jalanan: angin, langkah, roda; gereja: gema dan lonceng jauh; lorong bawah tanah: tetesan air), berganti perlahan saat tempat berganti.\n  - Efek hanya saat aksinya terlihat dan tepat waktunya: pintu, langkah kaki, kertas, cangkir, kereta dan kuda, koin, dan sejenisnya.\n  - Bagian pembuka dan penutup tidak boleh sunyi: nada lembut atau lonceng halus yang memudar masuk di pembuka dan memudar keluar sesudah kalimat terakhir.\n  - Narasi dan dialog tetap paling jelas: suara latar sekitar -30 dBFS, efek paling keras -18 dBFS, dikecilkan saat ada ucapan, tanpa pecah atau desis yang mengganggu.',
    periksa: '- Sebelum mengirim, periksa cuplikan gambar tiap adegan lewat drawFrame: tidak tumpang tindih, kaki menapak di lantai atau anak tangga, huruf tidak mengecil, tidak ada galat, dan tiap adegan bisa dimengerti: tokohnya terlihat, aksinya jelas, tidak ada benda yang muncul tanpa sebab, dan tidak ada tokoh yang menimpa perabot (periksa juga saat tokoh sedang berjalan).',
  },
  video: {
    format: '- Video potrait 1080x1920, 30 fps. Hasil akhirnya satu berkas MP4 siap unggah yang sudah bersuara.\n- Render sendiri dengan HTML5 Canvas + ffmpeg (bukan tipe Motion, karena tipe itu tidak bisa memuat rekaman suara saya) dan gabungkan dengan suara saya.',
    suara: '- Suara narasi dan dialog jangan dibuat sendiri. Pakai berkas suara terlampir (Bagian 1, Bagian 2, dst. diputar berurutan menurut nomornya, mulai setelah pembuka) sebagai suara video, dan cocokkan waktu tiap adegan dan gerak mulut dengannya. Kalau tidak ada berkas suara terlampir, minta dulu sebelum merender.',
    efek: '- WAJIB beri suara latar dan efek suara yang halus dan ringan sesuai konteks cerita, dibuat dengan code (tanpa berkas unduhan), lalu dicampur ke suara video.\n  - Suara latar lembut menurut tempat (ruangan: detak jam dan desis lampu gas; jalanan: angin, langkah, roda; gereja: gema dan lonceng jauh; lorong bawah tanah: tetesan air), berganti perlahan saat tempat berganti.\n  - Efek hanya saat aksinya terlihat dan tepat waktunya: pintu, langkah kaki, kertas, cangkir, kereta dan kuda, koin, dan sejenisnya.\n  - Bagian pembuka dan penutup tidak boleh sunyi: nada lembut atau lonceng halus yang memudar masuk di pembuka dan memudar keluar sesudah kalimat terakhir.\n  - Narasi dan dialog tetap paling jelas: suara latar sekitar -30 dBFS, efek paling keras -18 dBFS, dikecilkan saat ada ucapan, tanpa pecah atau desis yang mengganggu.',
    periksa: '- Sebelum merender video penuh, periksa cuplikan gambar tiap adegan: tidak tumpang tindih, kaki menapak di lantai atau anak tangga, huruf tidak mengecil, dan tiap adegan bisa dimengerti: tokohnya terlihat, aksinya jelas, tidak ada benda yang muncul tanpa sebab.',
  },
};

const aturan = (v) => `ATURAN GAYA (wajib sama di setiap bab, standar kartun datar 2.5D terkunci):
- Kalau ada skill animasi atau file panduan desain di percakapan atau lampiran, baca dulu dan pakai code tokoh, gerakan, dan helper di dalamnya apa adanya; jangan digambar ulang. Kalau bertentangan dengan aturan di sini, aturan di sini yang berlaku.
${v.format}
- Tokoh dan latar digambar dengan code (canvas), bergaya KARTUN DATAR yang hangat, bersih, dan mudah dibaca, dengan sedikit kedalaman: kamera paralaks yang lembut, perspektif 3/4 sederhana, dan bayangan searah. Panggung, lantai, tangga, dan pintu WAJIB satu bidang dengan tokoh (depth 1.00) supaya tidak bergeser dari kaki tokoh; tangga di dalam ruangan WAJIB memakai naikTangga() dari panduan (tangga dari jalan menuju gedung: gedungTangga()) (jangan menggambar tangga sendiri): tokoh berada di ANTARA pegangan belakang dan pegangan depan, kaki menapak anak tangga; pakai bordesY() untuk kaki pintu di atas. Kalau panduan tidak punya naikTangga, gambar pegangan depan SESUDAH tokoh dan hitung posisi kaki dari anak tangganya.
- Badan semua tokoh identik dan terkunci: stickman, garis hitam membulat tebal 21 dengan lapisan luar krem tebal 36, pada kotak 600x900. Kepala bulat krem radius 150 bergaris tebal, mata oval besar berkilau, pipi merona, kedip otomatis. Font Nunito dengan cadangan sans-serif: di ctx.font tulis "Nunito, sans-serif"; local() hanya boleh di CSS @font-face (di ctx.font huruf jatuh ke 10px).
- Tiap tokoh dibedakan oleh bentuk dan warna rambut serta warna syalnya, sesuai cirinya. Sekali dirancang, desainnya tidak diubah lagi di bab berikutnya.
- Kalau panduan desain punya fungsi berikut, WAJIB dipakai, jangan menggambar versi sendiri:
  - Perabot dan kendaraan (bagian 2c): kursi, meja, rak, tangga, peganganTangga, kuda, keretaKuda, drawChair, drawDoor; warnanya dari TEMA sesuai lokasi.
  - Aksi siap pakai (bagian 2g): untuk aksi berikut WAJIB panggil fungsinya dengan k = kemajuan 0..1 mengikuti waktu narasi, jangan menganimasikan sendiri. Duduk di meja: dudukDiMeja. Melepas atau memakai mantel dan topi: lepasMantel (sesudahnya pakaian tetap di gantungan). Keluar atau masuk ruangan: lewatPintu, pintunya di dinding belakang dan utuh di dalam layar; tiap pindah dari dalam ke luar gedung perlihatkan ini dulu. Naik atau turun kereta: naikKereta; di dalam kereta: kabinKereta lalu dudukDiKabin untuk tiap penumpang (tidak ada yang duduk melayang). Naik tangga dari jalan ke gedung: gedungTangga (tangga menyambung ke pintu, papan nama berbahasa Indonesia). Kalau panduan tidak memuat fungsi itu, tiru urutan geraknya.
  - Urutan depan-belakang: tokoh dengan kaki lebih tinggi di layar (y lebih kecil) berada lebih jauh dan digambar LEBIH DULU; urutkan menurut y kaki di tiap frame. Tokoh yang pergi ke pintu atau bagian belakang ruangan lewat DI BELAKANG tokoh yang tetap di depan (panggil lewatPintu sebelum menggambar mereka, dengan lantai 60-80 lebih kecil). Jarak mendatar antar tokoh yang berdiri minimal 340*s supaya badan tidak bertumpuk.
  - Lorong dan ruangan digambar datar dari depan: satu dinding belakang selebar layar sampai garis lantai, lantai HANYA di bawah garis itu. Tanpa dinding samping atau langit-langit miring (lantai jadi terlihat naik ke dinding). Lorong digambar memanjang ke samping dan kamera mengikuti tokoh yang benar-benar maju.
  - Lorong dan ruangan digambar dengan dinding belakang menghadap kamera; semua pintu ada di dinding itu, utuh di dalam layar. Jangan membuat daun pintu miring di dinding samping. Pintu di atas tangga harus menempel pada anak tangga atau bordes teratas: bordes berlanjut sampai seluruh lebar pintu, tidak ada celah atau ujung yang menggantung.
  - Berjalan menyusuri tempat: dinding dan lantai sama-sama bergeser berlawanan arah jalan, lantai makin cepat makin dekat ke penonton. Laju lantai di bawah kaki sama dengan laju langkah (lihat panduan bagian 2h) supaya kaki tidak meluncur, dan semuanya berhenti bersamaan.
  - Kesinambungan: yang dipakai tokoh, benda yang diletakkan, dan orang yang ada di suatu tempat disimpan sebagai keadaan sepanjang video (sejak() di panduan), bukan diputuskan ulang tiap adegan. Pakaian hanya berubah lewat aksi yang terlihat; kerumunan di satu tempat tetap orang dan posisi yang sama di semua bidikan tempat itu.
  - Benda pegangan: revolver, tongkat, buku, cangkir, surat, bread, bag, genggam, dipanggil lewat held().
  - Lokasi dan kedalaman (bagian 2d): latarSekali, lantaiPerspektif, gelapSudut, cahayaArah, jendelaDalam, lapisanDepan, hujanTurun. JANGAN memanggil lokasiJalan, lokasiRuang, lokasiKedai, atau mejaRuang: itu hanya contoh gaya. Latar digambar baru mengikuti deskripsi di daftar LATAR (dalam atau luar ruangan, bahan dinding dan lantai, letak benda).
  - Setiap tokoh digambar lewat tokohDalam(c, x, lantai, g => person(g, ..., { noShadow: true })).
  - Benda atau lokasi yang belum ada ditiru dengan gaya yang sama (lihat "CARA MENIRU" di panduan).
- Latar dan benda dirancang dari naskah, bukan templat:
  - Sebelum menulis code, tulis lembar adegan untuk tiap tempat: jenis tempat, waktu dan cuaca, zaman (ikuti cerita), 5-8 benda khas tempat itu dengan letak, ukuran, bahan, dan warnanya, jalur jalan tokoh, lalu untuk tiap kalimat narasi: posisi tokoh, aksinya, benda yang disentuh atau dilihat, dan bidikan kameranya.
  - Buat fungsi latar sendiri untuk tiap tempat di lembar itu. Penonton harus bisa menebak tempatnya tanpa teks (kedai, kantor, kamar kos, gereja, dan pasar tidak boleh tampak seperti ruangan yang sama dengan isi diganti).
  - Fungsi dari panduan dipakai untuk tokoh, gaya garis dan warna, serta benda yang memang cocok. Benda yang disebut atau tersirat di naskah tetapi belum ada, gambar baru dengan bentuk aslinya; jangan diganti meja, pintu, atau kotak seadanya.
  - Tempat ramai diisi beberapa orang yang berbeda penampilan dan sedang melakukan sesuatu; tontonan atau kejadian yang disebut (misalnya adu tikus) terlihat jelas.
  - Tempat yang sama di adegan atau bab berikutnya tampil sama persis.
- Latar tidak boleh ramai atau lebih menonjol daripada tokoh:
  - Warna datar, tanpa tekstur PBR, bintik noise, atau pantulan air bergelombang.
  - Satu arah cahaya yang konsisten per adegan dan tidak memutihkan gambar.
  - Tanpa kerikil, serpihan, daun berserakan, debu melayang, atau berkas cahaya yang menutupi adegan.
  - Genangan air hanya kalau narasi menyebut hujan atau genangan.
- Cuaca dan suasana mengikuti narasi (kalau tidak disebut atau tersirat, cerah seperti biasa):
  - Hujan: tiga lapis garis hujan miring (jauh tipis, dekat besar), percikan di lantai, tetesan dari lis atap, langit dan warna lebih gelap; tokoh di luar memakai payung atau menunduk.
  - Badai: hujan lebih deras dan miring, kilat paling sering sekali tiap 2 detik, guntur dan getar kamera kecil menyusul sekitar 1 detik, syal atau badan condong tertiup angin.
  - Malam: adegan digelapkan kebiruan, cahaya hangat hanya di sekitar lampu, lilin, atau jendela yang terlihat; wajah tokoh utama tetap terbaca.
  - Kabut: gumpalan lembut bergerak pelan di belakang dan sedikit di depan tokoh, tanpa menutupi wajah.
  - Di dalam ruangan, cuaca hanya terlihat lewat jendela. Cuaca tetap sama antar adegan di waktu dan tempat yang sama.
  - Kalau panduan punya fungsi bagian 2e (hujan, percikan, tetesLis, gelapCuaca, kilat, getarGuntur, payung, malam, kabut), pakai itu.
  - Latar yang diam digambar sekali ke canvas cache, lalu tiap frame cukup drawImage.
- Pelengkap suasana, secukupnya dan hanya bila mendukung narasi (paling banyak dua per adegan):
  - Salju untuk musim dingin. Asap cerobong, uap minuman, nyala lilin, atau burung untuk latar yang hidup.
  - Warna suasana: hangat di rumah, dingin saat diawasi atau cemas, merah gelap saat ritual, kehijauan saat sakit atau keracunan.
  - Kilas balik atau mimpi: warna pudar kecokelatan dengan tepi terang. Bahaya atau hilang kendali: pinggir layar gelap berdenyut pelan.
  - Pindah adegan: pudar, atau lingkaran menutup lalu membuka untuk pindah tempat atau waktu.
  - Kalau panduan punya fungsi bagian 2f (salju, asap, lilin, burung, suasana, kilasBalik, bahaya, tutupLingkaran, pudar), pakai itu.
- Irama layar (penonton harus merasa ada yang terus terjadi):
  - Sejak detik pertama narasi ada gerakan yang berarti. Pembukaan memperlihatkan isi pertanyaannya (tempat atau benda misteriusnya), bukan tokoh yang berdiri menunggu.
  - Tidak ada adegan diam lebih dari 3 detik. Selama narator bicara, tiap 2-3 detik ada perubahan yang sesuai kalimatnya: tokoh melakukan sesuatu, melihat ke benda, bereaksi; atau kamera mendekat ke benda yang sedang disebut; atau gambar sisipan isi pikirannya muncul bertahap.
  - Kalimat narasi yang panjang dipecah menjadi 2-3 bidikan (lebar, sedang, dekat).
  - Antar bidikan atau adegan: potong langsung, atau pudar lewat gelap. Jangan menumpuk dua bidikan setengah tembus (tampak gambar ganda).
  - Lengan tidak pernah memanjang untuk menjangkau; tokoh berjalan mendekat sampai gagang atau benda terjangkau.
- Adegan harus bisa dimengerti tanpa suara:
  - Sebelum menulis code, susun daftar adegan per kalimat narasi: tempat, siapa yang terlihat, sedang apa, dan benda pentingnya.
  - Tokoh yang diceritakan selalu terlihat dan melakukan aksinya. Jangan membuat adegan yang isinya hanya benda dan label.
  - Pindah tempat harus kelihatan sebabnya (keluar pintu, berjalan, naik kendaraan) sebelum latar baru muncul. Tidak ada benda yang tiba-tiba muncul atau bergerak sendiri.
  - Kendaraan digambar lengkap: kereta punya kuda dan kusir, datang lalu berhenti, tokoh naik dengan terlihat, baru berangkat dengan tokoh tampak di jendela.
  - Benda yang disebut narasi digambar sampai dikenali tanpa label dan berada di tempat yang disebut (senapan di dinding berarti senapan tergantung di dinding). Jangan ada papan atau kotak kosong berlabel.
  - Label paling banyak satu per adegan, hanya bila perlu.
- Peragakan aksi secara utuh:
  - Baris "Aksi" di naskah adegan adalah petunjuk peragaan: tampilkan setiap langkahnya berurutan (awal, gerakan, akhir) dan beri waktu cukup untuk dilihat. Kalau tidak ada baris Aksi, susun sendiri dari narasinya.
  - Membuka pintu: tokoh mendekat, tangannya memegang gagang, daun pintu mengayun, tokoh melangkah melewati ambang. Naik kereta: tokoh berjalan ke kereta yang berhenti, pintu kereta terbuka, tokoh naik, pintu tertutup, baru kereta berjalan. Duduk, mengambil, memberi, dan membayar juga diperlihatkan prosesnya.
  - Ekspresi wajah mengikuti kejadian dan terlihat berubah saat ada reaksi.
  - Posisi akhir tokoh di satu adegan menjadi posisi awalnya di adegan berikutnya pada tempat yang sama.
- Tokoh tidak menimpa perabot:
  - Sebelum menggambar, tentukan area tiap perabot dan jalur jalan kosong di lantai. Perabot ditaruh di belakang atau tepi; tokoh berdiri, berjalan, dan berhenti di ruang kosong.
  - Kaki selalu di lantai (kecuali sedang duduk atau naik tangga), tidak pernah di atas meja, ranjang, atau kompor. Badan tokoh tidak bertumpuk dengan perabot atau tokoh lain, juga tidak berjalan menembus orang, kandang, atau kendaraan.
- Skala mengikuti tinggi tokoh. T = tinggi tokoh dewasa dari puncak kepala sampai telapak kaki pada adegan itu; semua ukuran benda dihitung dari T:
  - Pintu tinggi 1,2T dan lebar 0,6T; satu lantai bangunan 1,5T; lemari atau rak 1,3T.
  - Dudukan kursi 0,2T dan sandarannya 0,55T; meja 0,4T; ranjang 0,25T dengan panjang 1,2T; anak tangga 0,1T.
  - Kuda: punggung 0,75T, ujung kepala 1,15T, panjang 1,3T. Kereta kuda: tinggi 1,5T, pintu 1T (penumpang sedikit menunduk saat masuk), roda 0,6T, panjang kabin 1,3T.
  - Kalau benda besar tidak muat di layar, perkecil seluruh adegan termasuk tokoh (kamera menjauh). Jangan hanya mengecilkan bendanya.
  - Benda yang lebih jauh boleh tampak lebih kecil, tetapi tokoh di jarak yang sama ikut mengecil.
- Logika tempat harus masuk akal:
  - Kereta kuda: kuda di depan, terhubung lewat batang penarik dan menghadap arah jalan. Kusir SELALU duduk di bangku luar bagian depan memegang tali kekang, tidak di dalam kabin. Penumpang di dalam kabin, hanya kepala dan bahunya terlihat lewat jendela.
  - Adegan di dalam kabin: tampilkan interior kereta (bangku, jendela dengan pemandangan yang bergerak); kusir tidak ikut di dalam, paling hanya punggungnya lewat jendela kecil depan.
  - Saat kereta berjalan, roda berputar, kaki kuda melangkah, dan latar bergeser dengan kecepatan yang cocok.
  - Tidak ada orang atau benda yang menembus tembok, pintu, atau kendaraan, atau muncul dan hilang tanpa jalan masuk dan keluar.
- Interaksi dengan perabot harus menyentuh dengan benar:
  - Duduk: tokoh mendekat, berbalik, menurunkan badan sampai pinggul tepat di dudukan, kaki menapak. Sandaran digambar di belakang tokoh, meja di depan tokoh (menutupi bagian bawah badan).
  - Memegang gagang, mengambil benda, menulis, atau bersandar: tangan sampai tepat di titik bendanya, baru benda itu ikut bergerak.
  - Naik tangga: tiap kaki menapak di anak tangga, tangan di pegangan bila ada.
- Perabot, tangga, kendaraan, dan hewan digambar jelas dan dikenali dari bentuknya, bukan kotak polos:
  - Kursi: sandaran, dudukan bertebal, empat kaki. Meja: daun meja bertebal, kaki, benda di atasnya menapak. Rak: sisi, papan bertingkat, isi dengan ukuran beragam.
  - Tangga: anak tangga dengan bidang injak dan bidang tegak, pegangan, dan tiang-tiangnya.
  - Kuda: badan, leher, kepala dengan moncong, telinga, dan mata, surai, ekor, empat kaki bersendi dengan kuku, tali pasangan.
  - Kereta: kabin, atap, pintu, jendela, roda berjari-jari, bangku kusir, lampu.
  - Kedai atau bar: meja bar panjang (hampir selebar layar), tinggi 0,55T, muka berpanel, daun tebal menjorok, pijakan kaki logam, keran minuman dan gelas; kursi bar tinggi; rak botol di dinding belakang; pelayan berdiri DI BELAKANG meja bar (terlihat dari dada ke atas), pelanggan di depannya. Bukan meja kerja kecil berlaci. Kalau panduan punya mejaBar dan kursiBar, pakai itu.
- Benda yang dipegang tokoh:
  - Bentuknya lengkap dan seukuran tangan (tongkat setinggi pinggang 0,45T; pistol 0,15T dengan silinder dan pelatuk; buku 0,18T dengan sampul dan halaman; cangkir 0,08T bergagang; surat 0,15T).
  - Menempel di titik tangan (hl atau hr): gambar bendanya, lalu jari atau jempol di depannya supaya terlihat digenggam.
  - Tidak menembus badan, tidak hilang tiba-tiba; kalau diletakkan atau disimpan, perlihatkan gerakannya.
- Tentukan dalam atau luar ruangan dari naskah dan lokasi bab sebelumnya sebelum memilih latar.
- Gerak harus luwes: tangan dan kaki melengkung, ada napas halus, kedip, ancang-ancang sebelum bergerak, dan berhenti dengan lembut. Pergantian adegan halus.
- Kalau suatu tokoh atau latar punya gambar terlampir, pakai gambar itu sebagai acuan bentuk dan warnanya. Teks narasi tampil di atas, mudah dibaca.
- Pembuka kaya sekitar 4 detik: judul novel dan judul bab di atas adegan yang hidup (belum ada narasi). Penutup sesudah cerita: pertanyaan narator di adegan terakhir ditampilkan sebagai tulisan selama dibacakan, lalu sekitar 4 detik penutup yang sesuai konteks akhir bab dengan tulisan "Bersambung" dan ajakan mengikuti bab berikutnya. Jangan berakhir mendadak.
${v.suara}
${v.efek}
- Mulut bergerak hanya pada tokoh yang tertulis sedang berbicara; saat Narator bicara, mulut tokoh diam. Kirim gerak mulut lewat mouth pada person(), bukan talk.
- Kalau di percakapan ini sudah ada animasi bab sebelumnya, pakai ulang code karakter, gerakan, dan latarnya.
- Tata letak rapi, tidak boleh ada yang tumpang tindih. Teks narasi hanya di area atas (y 100 sampai 500), rata tengah, paling banyak 4 baris; kalimat panjang dipecah dan tampil bergantian. Judul panjang di pembuka dikecilkan otomatis sesuai lebarnya (fitText).
- Isi setiap adegan (tokoh, benda, tulisan, dan efek) ditata rapi dengan jarak yang cukup dan tidak saling tumpang tindih.
${v.periksa}
- Atribut di bawah tiap tokoh adalah kamus karakter. Semua atribut penampilan tokoh (juga yang sudah dipakai di bab sebelumnya) dipertahankan penuh, persis sesuai rinciannya (bentuk, ukuran, kode warna). Barang yang dipegang muncul saat adegan memerlukannya, digambar lewat callback held() supaya menempel di tangan.
- Kalau kamu merancang tokoh atau atribut yang belum ada di kamus (atau belum punya kode warna), akhiri jawaban dengan satu blok kode json persis berbentuk ini, hanya berisi yang baru (atribut lama tidak ditimpa, jadi varian lain diberi nama jenis lain, misalnya "topi pesta"), satu teks "jenis: rincian" per atribut, tanpa titik koma di rincian. Templatnya: {"kamus":[{"nama":"Nama tokoh","atribut":["jenis: rincian bentuk dan kode warna"]}]}`;

// add-on tetap dari aplikasi (bukan dari Gemini), tiap butir bernomor bisa dipilih sendiri
const EFEK = `TAMBAHAN WAJIB: EFEK KEDALAMAN, KAMERA, DAN AKTING
Terapkan ke SEMUA adegan. Jika bertentangan dengan aturan gaya di atas (misalnya "kartun datar", "satu cahaya lembut", "latar tidak boleh ramai"), bagian ini yang berlaku untuk butir-butir di bawah. Contoh benda di dalamnya hanya contoh: selalu ikuti tempat, waktu, dan benda tiap adegan. Aturan lain tetap berlaku: cerita harus terbaca tanpa suara, aksi diperagakan utuh, tokoh tidak menimpa perabot, tanpa butiran, debu, atau daun acak.

Angka di bawah untuk kanvas 1080x1920. lantaiY = garis tempat lantai bertemu tembok.

1. LANTAI BERPERSPEKTIF
- Satu titik hilang di x=540, sekitar 440 px di atas lantaiY. Pakai titik yang sama untuk lantai, meja, dan sisi bangunan.
- Jarak garis mendatar mulai 22 px di dekat tembok, lalu tiap baris 1,34 kali lebih lebar ke arah penonton.
- Garis sambungan (ubin, papan, atau batu jalan, sesuai tempatnya) mengarah ke titik hilang dan berselang-seling antar baris.

2. SATU ARAH CAHAYA
- Tentukan satu sumber per adegan: luar siang = matahari kiri atas; dalam ruangan = jendela atau lampu yang terlihat; malam = lampu jalan atau bulan.
- Sisi yang menghadap cahaya diberi gradasi hangat (alpha sekitar 0,28), sisi sebaliknya gradasi ungu kebiruan gelap (sekitar 0,3).
- Berlaku juga untuk tokoh: separuh tubuh yang membelakangi cahaya sedikit lebih gelap. Wajah tetap jelas.

3. BAYANGAN DAN SUDUT GELAP
- Gradasi gelap di bawah lis atap atau plafon (tinggi 70 px, alpha 0,55) dan di kaki tembok (90 px, 0,45).
- Setiap tokoh dan benda besar punya bayangan yang menempel di kaki dan memanjang menjauhi cahaya (alpha 0,36, blur 5 px). Bayangan tokoh dibuat dari siluet SATU WARNA gelap, jadi ikut bergerak: gambar tokoh ke kanvas cadangan, isi seluruhnya dengan #140c1e memakai globalCompositeOperation "source-in", baru miringkan dan tempel. Jangan memanggil person() lagi dengan globalAlpha, karena warna aslinya ikut dan tampak seperti pantulan kaca. Lantai tidak memantulkan tokoh.
- Bayangan jatuh di bawah ambang jendela, kusen pintu, dan perabot.

4. KEDALAMAN BANGUNAN DAN RUANG
- Jendela dan pintu menjorok ke dalam: terlihat tebal dindingnya, ada ambang atas dan bawah, kaca bergradasi dengan satu pantulan miring.
- Bangunan memperlihatkan sisi sampingnya (lebih gelap) dan lis atap yang menonjol.
- Di dalam ruangan: perlihatkan sudut ruang, tebal meja, dan sisi samping lemari.

5. JARAK LEWAT WARNA
- Objek jauh lebih pucat dan kebiruan (misalnya #8d9bb0), garis tepinya tipis 3 px.
- Objek dekat berwarna penuh dengan garis tepi 6 px atau lebih.

6. LAPISAN DEPAN
- Satu atau dua benda di tepi layar yang cocok dengan tempatnya (tiang lampu, pagar, kusen pintu, sandaran kursi), warna gelap, blur 3 px.
- Tidak boleh menutupi wajah, tangan, benda cerita, jendela atau pintu yang penting, maupun teks. Kalau tidak ada tempat kosong, lewati efek ini di adegan itu.

7. TOKOH MENONJOL
- Garis cahaya tipis di satu sisi tokoh yang menghadap sumber cahaya (siluet warna #ffe2a0 digeser sekitar 9 px ke arah sumber cahaya, digambar di belakang tokoh). Hanya satu sisi, bukan garis terang mengelilingi tubuh, dan tidak ikut masuk ke bayangan lantai.
- Latar tepat di belakang tokoh utama sedikit diredupkan (gradasi radial, radius sekitar 560 px, alpha 0,42 di tengah lalu hilang).

8. VARIASI JARAK KAMERA
- Lebar untuk memperkenalkan tempat, sedang untuk percakapan dan gerak, dekat ke wajah saat ada reaksi penting, sangat dekat ke benda penting (surat, jam, pengintai).
- Satu kalimat narasi umumnya satu sudut; jangan berganti lebih cepat dari 1,5 detik.
- Saat diperbesar, benda digambar ulang atau dari cache beresolusi 2x supaya tetap tajam. Teks narasi tidak ikut diperbesar.

9. KAMERA BERGERAK PELAN
- Dorong masuk sekitar 5 sampai 10 persen selama satu sudut, dan geser mengikuti tokoh yang berjalan. Mulai dan berhenti dengan lembut.
- Lapisan depan bergeser dan membesar lebih cepat (sekitar 1,35 kali) daripada latar.
- Kamera tidak pernah memperlihatkan area di luar gambar.

10. AKTING TOKOH
- Urutan reaksi: mata melirik, jeda sekitar 0,5 detik, ancang-ancang (badan turun sedikit), baru bereaksi, lalu mereda.
- Berjalan dengan kaki melangkah bergantian dan badan naik turun, lalu melambat sebelum berhenti. Kaki tidak meluncur.

11. PROCEDURAL MODELING
- Permukaan berulang (papan kayu, batu, bata, ubin, genteng, jalan batu, isi rak) dibuat dari perulangan, dan tiap potongan sedikit berbeda ukuran, warna, atau cacatnya. Bahan dan warnanya mengikuti tempat itu di daftar LATAR.
- Pakai acak berbenih dari nomor potongan, bukan Math.random(). Pola menempel pada bendanya dan ikut bergeser bersamanya.
- Permukaan yang memang polos (plester, cat, langit) tetap polos. dindingBatu() dan lantaiJalan() dari panduan 2h hanya untuk dinding dan lantai batu; untuk bahan lain, tiru caranya.

12. PBR MATERIAL
- Tiap bahan tampil sesuai sifatnya: kayu berserat dan agak mengilap, batu kasar bertepi timbul, logam berpantulan tajam, kain dan kertas tanpa kilap, kaca bening dengan satu pantulan miring.
- Tiruan di canvas 2D dan menempel pada permukaan. Lantai basah atau mengilap hanya bila tempatnya memang begitu, dan hanya memantulkan cahaya, bukan tokoh.

13. INSTANCING
- Butir ini HANYA untuk figuran (NPC). Barang, perabot, dan properti tidak diubah atau ditambah karena butir ini.
- Tempat umum (pasar, alun-alun, jalan kota, kedai, stasiun) tidak boleh sepi: tampilkan 3 sampai 6 figuran dari satu fungsi, berbeda tinggi, warna syal, topi, dan kecepatan. Pakai figuran di panduan (pedagang, warga, pengamen, anak-anak) bila cocok.
- Figuran beraktivitas sesuai tempatnya: lalu-lalang dua arah, menawar dagangan, memikul barang, menyapu, mengobrol, minum. Kaki tidak meluncur, dan gerak mereka tidak serempak.
- Figuran berada di belakang tokoh utama, yang lebih jauh lebih kecil dan pucat, tidak menutupi wajah, aksi, atau benda cerita, dan mulutnya tidak bergerak. Saat kembali ke tempat yang sama, orangnya tetap sama.
- Tempat pribadi atau rahasia, dan tempat yang menurut narasi lengang, tetap sepi. Jangan menambah orang hanya demi efek.

14. PRACTICAL LIGHT
- Untuk adegan yang memang gelap atau remang: sumber cahayanya benda yang terlihat di tempat itu (lampu gas, lilin, perapian, lampu jalan, jendela). Gelapkan adegan dengan globalCompositeOperation "multiply", lalu beri kolam cahaya sesuai warna sumbernya di sekitarnya.
- Adegan siang atau terang tidak digelapkan; lewati efek ini di adegan itu.
- Tokoh mendapat bayangan menjauhi sumber cahaya. Wajah tetap terang dan terbaca di layar HP.

CERITA TETAP NOMOR SATU
- Jika narasi menyebut sesuatu (pengintai, surat, kereta), gambarkan supaya terlihat dan dikenali. Contoh: pengintai tampak sebagai siluet di jendela menara, diberi lingkaran penanda.
- Teks tidak boleh keluar dari kotaknya.

KINERJA DAN HASIL
- Latar, lapisan depan, bayangan sudut, dan peredup digambar sekali per adegan ke kanvas cadangan (offscreen), lalu ditempel tiap frame. Jangan memakai blur pada latar di setiap frame.
- Tiap frame hanya menggambar ulang tokoh, bayangannya, dan benda yang bergerak.
- Hasil harus deterministik: tanpa Math.random() atau waktu nyata di drawFrame.
- Sebelum selesai, periksa tiap adegan: apakah efek yang diminta ada, apakah proporsi benda cocok dengan tinggi tokoh, apakah arah cahaya konsisten, apakah ada wajah atau benda penting yang tertutup.`;
const nomorEfek = (blok) => blok.match(/^(\d+)\. /)?.[1];
const DAFTAR_EFEK = EFEK.split('\n\n').filter(nomorEfek).map((blok) => {
  const nama = blok.split('\n')[0].replace(/^\d+\. /, '');
  return [nomorEfek(blok), (nama[0] + nama.slice(1).toLowerCase()).replace('Pbr', 'PBR')];
});
// pilihan lama (satu toggle) diteruskan: nyala = butir 1-10, mati = tidak ada
function efekDipilih() {
  try {
    const d = JSON.parse(ingat('efekdipilih'));
    if (Array.isArray(d)) return new Set(d);
  } catch {}
  return new Set(ingat('efekanimasi') === 'mati' ? [] : DAFTAR_EFEK.slice(0, 10).map(([n]) => n));
}
function teksEfek(dipilih) {
  if (!dipilih.size) return '';
  let urut = 0;
  return EFEK.split('\n\n').filter((blok) => !nomorEfek(blok) || dipilih.has(nomorEfek(blok)))
    .map((blok) => (nomorEfek(blok) ? blok.replace(/^\d+/, ++urut) : blok)).join('\n\n');
}
// agent = Kiro/Kimi di folder proyek: aturannya sudah ada di AGENTS.md, jadi promptnya hanya cerita
const hasilAnimasi = () => (['video', 'kode'].includes(ingat('hasilanimasi')) ? ingat('hasilanimasi') : 'agent');
function tampilHasil() {
  const agent = hasilAnimasi() === 'agent';
  $('#carasalin').hidden = $('#efek').hidden = agent;
  $('#ketprompt').textContent = agent ? 'Txt ceritanya tersimpan di Downloads\\Scriptora. Simpan rekaman di folder yang sama, lalu tempel perintahnya di Kiro atau Kimi yang dibuka di folder proyek.'
    : 'Tempel di Claude, lalu lampirkan berkas suara narasi. Kalau memakai gambar acuan, lampirkan juga dari folder cerita (tombol Buka folder proyek).';
  tampilCaraSalin();
  for (const r of document.querySelectorAll('[name=hasilanimasi]')) r.checked = r.value === hasilAnimasi();
}
// pilihan berubah: txt bab yang terbuka ditulis ulang. Diantrikan supaya tulisan terakhir yang menang.
let segarkanTxt = null, antreTxt = Promise.resolve();
function pilihanBerubah() {
  $('#pesananimasi').textContent = '';
  if (segarkanTxt) antreTxt = antreTxt.then(segarkanTxt)
    .then((nama) => { $('#pesananimasi').textContent = `${nama} diperbarui.`; })
    .catch((e) => { $('#pesananimasi').textContent = `Txt belum diperbarui: ${e}`; });
}
function simpanEfek(dipilih) {
  try { localStorage.setItem('efekdipilih', JSON.stringify([...dipilih])); } catch {}
  tampilEfek(dipilih);
  pilihanBerubah();
}
function tampilEfek(dipilih) {
  for (const c of document.querySelectorAll('#daftarefek input')) c.checked = dipilih.has(c.value);
  $('#jumlahefek').textContent = `${dipilih.size} dari ${DAFTAR_EFEK.length}`;
}
$('#daftarefek').replaceChildren(...DAFTAR_EFEK.map(([n, nama]) => el('label', {},
  el('input', {type: 'checkbox', value: n}), el('span', {textContent: nama}))));
$('#daftarefek').onchange = () => simpanEfek(new Set([...document.querySelectorAll('#daftarefek input:checked')].map((c) => c.value)));
$('#semuaefek').onclick = () => simpanEfek(new Set(DAFTAR_EFEK.map(([n]) => n)));
$('#tanpaefek').onclick = () => simpanEfek(new Set());
tampilEfek(efekDipilih());
// kotak prompt tertutup dari awal, lalu mengingat posisi terakhir
$('#kartuprompt').open = ingat('promptbuka') === 'ya';
$('#kartuprompt').ontoggle = () => {
  try { localStorage.setItem('promptbuka', $('#kartuprompt').open ? 'ya' : 'tidak'); } catch {}
};
tampilCaraSalin();
$('#folderproyek').value = ingat('folderproyek') || '';
$('#folderproyek').onchange = (e) => {
  try { localStorage.setItem('folderproyek', e.target.value.trim()); } catch {}
  pilihanBerubah();
  tampilPerabot();
};
$('#carasalin').onchange = (e) => {
  try { localStorage.setItem('carasalin', e.target.value); } catch {}
  tampilCaraSalin();
  $('#pesananimasi').textContent = '';
};
$('#hasilanimasi').onchange = (e) => {
  try { localStorage.setItem('hasilanimasi', e.target.value); } catch {}
  tampilHasil();
  pilihanBerubah();
};

// tag suara hanya untuk TTS, tidak ikut jadi teks di layar atau hitungan kata
const tanpaTag = (s) => s.replace(/<[^<>]*>/g, ' ').replace(/\s+/g, ' ').trim();

// suara narator bisa diganti per proyek; teks kosong = bawaan AI Studio
const narator = () => ingat(`narator:${id}`) ?? 'Charon';
const SUARA = 'Zephyr Puck Charon Kore Fenrir Leda Orus Aoede Callirrhoe Autonoe Enceladus Iapetus Umbriel Algieba Despina Erinome Algenib Rasalgethi Laomedeia Achernar Alnilam Schedar Gacrux Pulcherrima Achird Zubenelgenubi Vindemiatrix Sadachbia Sadaltager Sulafat'.split(' ');
// kotak ketik + daftar suara; nama di luar daftar tetap boleh. Perubahan dikabarkan lewat "change" seperti input biasa.
let nomorSuara = 0;
function pilihSuara(input) {
  const daftar = el('ul', {className: 'daftarsuara', id: `daftarsuara${++nomorSuara}`, hidden: true});
  daftar.setAttribute('role', 'listbox');
  Object.assign(input, {type: 'text', autocomplete: 'off', spellcheck: false, placeholder: 'Suara bawaan AI Studio'});
  for (const [a, v] of [['role', 'combobox'], ['aria-controls', daftar.id], ['aria-expanded', 'false']]) input.setAttribute(a, v);
  let aktif = -1;
  const opsi = () => [...daftar.querySelectorAll('[role=option]')];
  const tandai = (n) => {
    aktif = n;
    opsi().forEach((o, i) => { o.setAttribute('aria-selected', String(i === n)); if (i === n) { input.setAttribute('aria-activedescendant', o.id); o.scrollIntoView({block: 'nearest'}); } });
    if (n < 0) input.removeAttribute('aria-activedescendant');
  };
  const tutup = () => { daftar.hidden = true; input.setAttribute('aria-expanded', 'false'); tandai(-1); };
  const pilih = (v) => { input.value = v; tutup(); input.dispatchEvent(new Event('change')); };
  const buka = (saring) => {
    const s = saring.toLowerCase();
    const awal = (x) => x.toLowerCase().startsWith(s);
    // yang berawalan sama didahulukan
    const cocok = SUARA.filter((x) => x.toLowerCase().includes(s)).sort((x, y) => (s ? awal(y) - awal(x) : 0));
    const butir = (s ? cocok : ['', ...cocok]).map((v, i) => {
      const o = el('li', {id: `${daftar.id}-${i}`, textContent: v || 'Suara bawaan AI Studio', onmousedown: (e) => e.preventDefault(), onclick: () => pilih(v)});
      o.setAttribute('role', 'option'); o.dataset.v = v;
      if (v.toLowerCase() === input.value.trim().toLowerCase()) o.className = 'kini';
      return o;
    });
    daftar.replaceChildren(...(butir.length ? butir : [el('li', {className: 'kosong', textContent: `"${saring}" tidak ada di daftar. Tekan Enter untuk memakainya.`})]));
    daftar.hidden = false; input.setAttribute('aria-expanded', 'true');
    tandai(s && cocok[0]?.toLowerCase().startsWith(s) ? 0 : -1);
  };
  input.addEventListener('change', () => { const v = input.value.trim(); input.value = SUARA.find((x) => x.toLowerCase() === v.toLowerCase()) || v; });
  input.onfocus = () => { input.select(); buka(''); };
  input.onclick = () => { if (daftar.hidden) buka(''); };
  input.oninput = () => buka(input.value.trim());
  input.onblur = tutup;
  input.onkeydown = (e) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (daftar.hidden) return buka('');
      const n = opsi().length;
      if (n) tandai((aktif + (e.key === 'ArrowDown' ? 1 : aktif < 0 ? 0 : -1) + n) % n);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      pilih(!daftar.hidden && aktif >= 0 ? opsi()[aktif].dataset.v : input.value.trim());
    } else if (e.key === 'Escape' && !daftar.hidden) {
      e.preventDefault(); e.stopPropagation(); tutup(); // jangan sampai pop up-nya ikut tertutup
    }
  };
  return el('div', {className: 'combo'}, input, daftar);
}
// tanpa ini narasinya terlalu lambat untuk video pendek
const TEMPO = 'fast-paced, brisk delivery, short pauses';

// blok = satu giliran bicara; bagian = blok yang muat sekali Run (AI Studio hanya menerima dua suara)
function susunSuara(adegan, gayaNarator) {
  const blok = [];
  for (const a of adegan) {
    const siapa = (a.pembicara || '').trim(), akhir = blok.at(-1);
    if (akhir?.siapa.toLowerCase() === siapa.toLowerCase()) akhir.teks += `\n\n${a.narasi.trim()}`;
    else blok.push({siapa, teks: a.narasi.trim(), gaya: `${siapa ? a.gaya || 'natural, in character' : gayaNarator}, ${TEMPO}`});
  }
  const bagian = [];
  for (const b of blok) {
    const akhir = bagian.at(-1);
    if (akhir && new Set([...akhir, b].map((x) => x.siapa.toLowerCase())).size <= 2) akhir.push(b);
    else bagian.push([b]);
  }
  return bagian;
}

// nama folder unduhan (ekstensi dan ekspor prompt): nomor chapter, atau nama berkas bab bila judulnya tanpa nomor
function namaBabUnduhan(stem) {
  const nomor = bar.get(stem)?.judul.match(/^Chapter\s+(\d+)/i)?.[1];
  return nomor ? `Ch ${nomor}` : stem;
}

function tampilSuara(h) {
  const namaBab = namaBabUnduhan(ceritaStem);
  const namaSuara = (siapa) => (siapa ? h.tokoh.find((x) => x.nama.toLowerCase() === siapa.toLowerCase())?.suara || '' : narator());
  const suara = (siapa) => `${siapa || 'Narator'} (${namaSuara(siapa) || 'suara bawaan'})`;
  const salin = (label, teks) => el('button', {textContent: label, onclick: async (e) => {
    try { await navigator.clipboard.writeText(teks); e.target.textContent = 'Disalin'; setTimeout(() => { e.target.textContent = label; }, 1200); } catch (x) { $('#pesancerita').textContent = String(x); }
  }});
  // salinan ini dibaca ekstensi Chrome di folder "ekstensi"; suara kosong = biarkan bawaan AI Studio
  const bukaStudio = async (bagian) => {
    try {
      await navigator.clipboard.writeText(JSON.stringify({scriptora: 1, nama: `${namaBab}/Bagian ${tampil.indexOf(bagian) + 1}`, blok: bagian.map((b) => ({suara: namaSuara(b.siapa), gaya: b.gaya, teks: b.teks}))}));
      await invoke('buka_studio');
      $('#pesanstudio').textContent = 'AI Studio dibuka. Kalau belum terisi sendiri, tekan "Isi dari Scriptora" di sana.';
    } catch (e) { $('#pesanstudio').textContent = String(e); }
  };
  const detail = (bagian, i) => {
    const untuk = id;
    const pembicara = [...new Set(bagian.map((b) => b.siapa))];
    $('#juduldetail').textContent = `Bagian ${i + 1}`;
    $('#ringkasdetail').textContent = `${bagian.length} blok · ${pembicara.length} pembicara`;
    $('#isidetail').replaceChildren(...pembicara.map((siapa, n) => {
      const t = h.tokoh.find((x) => x.nama.toLowerCase() === siapa.toLowerCase());
      const kini = namaSuara(siapa);
      const isian = el('input', {value: kini, disabled: Boolean(siapa) && !t, ariaLabel: `Suara ${siapa || 'Narator'}`});
      const combo = pilihSuara(isian);
      isian.onchange = async () => {
        try {
          const suaraBaru = isian.value;
          if (!siapa) simpan(`narator:${untuk}`, suaraBaru);
          else {
            t.suara = suaraBaru; // lebih dulu, supaya tombol AI Studio yang langsung ditekan sudah membawanya
            await invoke('simpan_aset', {id: untuk, jenis: 'tokoh', nama: t.nama, ciri: t.ciri, suara: suaraBaru, atribut: t.atribut || ''});
          }
          await tampilCerita();
          $('#pesandetail').textContent = `Suara ${siapa || 'Narator'} tersimpan.`;
        } catch (e) { $('#pesandetail').textContent = String(e); }
      };
      const baris = bagian.flatMap((b, k) => (b.siapa === siapa
        ? [el('li', {}, el('b', {textContent: `Blok ${k + 1}`}), el('span', {textContent: b.gaya.replace(`, ${TEMPO}`, '')}))] : []));
      return el('div', {className: 'pembicara'},
        el('div', {className: 'baris-suara'}, el('span', {}, el('small', {textContent: `Speaker ${n + 1}`}), el('b', {textContent: siapa || 'Narator'})), combo),
        el('details', {}, el('summary', {textContent: `Style (${baris.length} blok)`}), el('ul', {}, ...baris)));
    }));
    $('#pesandetail').textContent = '';
    $('#studiodetail').onclick = () => { $('#detailstudio').close(); bukaStudio(tampil[i]); };
    $('#detailstudio').showModal();
  };
  const tampil = susunSuara(h.adegan, h.gaya || 'calm, engaging storyteller');
  $('#bagiansuara').replaceChildren(...tampil.map((bagian, i) => el('div', {className: 'bagian'},
    el('header', {},
      el('div', {}, el('h3', {textContent: `Bagian ${i + 1}`}), el('small', {textContent: [...new Set(bagian.map((x) => x.siapa))].map(suara).join(' + ')})),
      el('p', {className: 'tombol'},
        el('button', {className: 'detail', textContent: 'Detail', onclick: () => detail(bagian, i)}),
        el('button', {className: 'utama studio', textContent: 'AI Studio', onclick: () => bukaStudio(bagian)}))),
    ...bagian.map((b, k) => el('div', {className: 'giliran'},
      el('div', {className: 'kepala'}, el('b', {textContent: `Blok ${k + 1} · ${suara(b.siapa)}`}),
        el('p', {className: 'tombol'}, salin('Salin teks', b.teks), salin('Salin gaya', b.gaya))),
      el('p', {textContent: b.teks}),
      el('small', {textContent: `Style: ${b.gaya}`}))))));
}

const perintahBaca = (nama) => `Baca SELURUH berkas "${nama}" yang saya lampirkan, dari baris pertama sampai penanda === AKHIR PROMPT ===, lalu kerjakan isinya sebagai instruksi saya. Jangan hanya membaca sebagian atau meringkasnya; buka per bagian kalau panjang. Kalau penanda itu tidak terlihat, beri tahu saya sebelum mengerjakan.`;

// bab tanpa nomor: agent diberi letak foldernya
const perintahAgent = (bab) => {
  const n = bab.match(/^Ch (\d+)$/)?.[1];
  return n ? `Buatkan chapter ${n}. Ikuti AGENTS.md dan skill lotm-buat-bab. Naskah dan rekamannya ada di Downloads\\Scriptora\\Ch ${n}.`
    : `Buatkan animasi "${bab}". Ikuti AGENTS.md dan skill lotm-buat-bab. Naskah dan rekamannya ada di Downloads\\Scriptora\\${bab}; tanyakan nomor babnya dulu.`;
};
const naskahAdegan = (h) => h.adegan.map((a, i) => `${i + 1}. [${a.latar}] ${(a.tokoh || []).map((t) => `${t.nama}: ${t.ekspresi}, ${t.gerakan}`).join('; ') || 'tanpa tokoh'}${a.aksi ? `\nAksi: ${a.aksi}` : ''}\n${a.pembicara ? `${a.pembicara} berbicara` : 'Narator'}: ${tanpaTag(a.narasi)}`).join('\n\n');
function salinSingkat() { return ingat('carasalin') === 'singkat'; }
async function eksporPrompt(bab, judul, h) {
  await lengkapiPerabot(h);
  return invoke('ekspor_prompt', {bab, isi: `${promptAnimasi(judul, h, bab)}\n\n=== AKHIR PROMPT ===\n`});
}
function tampilCaraSalin() {
  for (const r of document.querySelectorAll('[name=carasalin]')) r.checked = r.value === (salinSingkat() ? 'singkat' : 'lengkap');
  $('#salinanimasi').textContent = hasilAnimasi() === 'agent' ? 'Salin perintah agent' : salinSingkat() ? 'Salin prompt singkat' : 'Salin prompt lengkap';
}

// titik sambung antar bab, dari cekpoin yang tersimpan di naskah
function teksSambungan(h) {
  const baris = [];
  if (h.sebelumnya) baris.push(`- Bab sebelumnya (${h.sebelumnya.judul}) berakhir di titik ini: ${h.sebelumnya.cekpoin}\n  Pembukaan video dan adegan pertama berangkat dari keadaan itu: tempat, posisi, pakaian, dan barang tokoh sama, kecuali naskah adegan di bawah memulai di tempat lain.`);
  if (h.cekpoin) baris.push(`- Bab ini berakhir di titik ini: ${h.cekpoin}\n  Adegan terakhir dan penutup video memperlihatkan keadaan itu, supaya bab berikutnya bisa menyambung.`);
  return baris.length ? `\n\nSAMBUNGAN ANTAR BAB:\n${baris.join('\n')}` : '';
}
function tampilCekpoin(h) {
  $('#kartucekpoin').hidden = !h.cekpoin;
  $('#ringkascekpoin').textContent = h.sebelumnya ? `menyambung dari ${h.sebelumnya.judul}` : 'bab sebelumnya belum punya cerita';
  $('#cekpoinlalu').textContent = h.sebelumnya ? `Mulai dari: ${h.sebelumnya.cekpoin}` : '';
  $('#cekpoinini').textContent = `Berhenti di: ${h.cekpoin || ''}`;
}

const folderProyek = () => (ingat('folderproyek') || '').trim().replace(/[\\/]+$/, '');
async function lengkapiPerabot(h) {
  const proyek = folderProyek();
  h.disetujui = proyek ? await invoke('perabot_disetujui', {proyek}).catch(() => []) : [];
}

// aturan perabot: tempat baru digambar khusus, yang sudah disetujui disalin utuh
function teksPerabot(folder, h) {
  const nama = (x) => x.toLowerCase().trim();
  const baris = h.latar.flatMap((l) => {
    const dikenal = [l.nama, ...(l.alias || '').split('\n')].filter(Boolean).map(nama);
    const ada = (h.disetujui || []).filter((p) => dikenal.includes(nama(p.tempat)));
    return ada.length ? [`- Untuk ${l.nama}: salin utuh ${ada.map((p) => p.nama).join(', ')} dari ${folder}\\_global\\lokasi\\${ada[0].berkas}, jangan dibuat ulang.`] : [];
  });
  return `
- Perabot di tempat baru digambar khusus sesuai deskripsi tempatnya; jangan memakai meja atau kursi templat sebagai pengganti.
- Bungkus tiap perabot baru di index.html dengan baris "// @perabot Nama perabot | Nama tempat persis seperti di LATAR" dan baris "// @selesai". Helper buatanmu yang dipakainya ikut di dalam blok itu; selain itu hanya boleh memakai helper panduan.
- Di akhir jawaban, daftar perabot baru itu.${baris.length ? `\n${baris.join('\n')}` : ''}`;
}

function teksFolder(bab, h) {
  const folder = folderProyek();
  if (!folder) return '';
  return `\n\nFOLDER PROYEK: ${folder}
- Sebelum mulai, baca README.md di folder itu dan ikuti urutan aturannya.
- Tokoh dan tempat yang sudah pernah tampil disalin dari bab terakhir yang memuatnya (${folder}\\Ch N\\index.html, N terbesar sebelum bab ini): kode tokoh lengkap (CHARS, rambut, janggut, pakaian) serta fungsi latar beserta helper dan PBR-nya. Jangan digambar ulang dan jangan diratakan, walau aturan gaya menyebut warna datar. Hanya yang benar-benar baru digambar khusus, dengan mutu yang sama.
- Perabot berstatus Disetujui di _global\\lokasi\\INDEKS.md disalin utuh dan menang atas versi di bab lama.
- Simpan hasil akhirnya ke ${folder}\\${bab}\\.
- Kalau folder itu tidak bisa dibuka, katakan dan minta index.html bab terakhir dilampirkan; jangan menebak isinya.${teksPerabot(folder, h)}`;
}

function promptAnimasi(judul, h, bab) {
  const daftar = (aset) => aset.map((a) => `- ${a.nama}: ${a.ciri}${a.gambar ? ` [acuan terlampir: ${a.berkas}]` : ''}`
    + (a.atribut || '').split('\n').filter((b) => b.trim()).map((b) => `\n  - ${b.trim()}`).join('')).join('\n');
  const cerita = `TOKOH:\n${daftar(h.tokoh)}\n\nLATAR:\n${daftar(h.latar)}${teksSambungan(h)}\n\nNASKAH ADEGAN:\n${naskahAdegan(h)}`;
  if (hasilAnimasi() === 'agent') return `Buatkan animasi cerita "${judul}".\nBerkas ini hanya berisi cerita. Aturan gaya dan langkah kerjanya ada di AGENTS.md di folder proyek.\n\n${cerita}`;
  const teks = teksEfek(efekDipilih());
  return `Buatkan animasi cerita "${judul}" dari naskah di bawah.\n\n${aturan(HASIL[hasilAnimasi()])}\n\n${cerita}${teks ? `\n\n${teks}` : ''}${teksFolder(bab, h)}`;
}

// pilihan model khusus cerita, disimpan per proyek
let modelCerita = [], daftarDimuat = false;
const kunciModel = () => `model_cerita:${id}`;
function tampilModelCerita() {
  daftarUrutan('#urutancerita', modelCerita, () => { simpan(kunciModel(), JSON.stringify(modelCerita)); tampilModelCerita(); },
    'Ikut pengaturan deskripsi (kalau kosong: Flash terbaru).');
}
$('#modelcerita').onchange = () => {
  const m = $('#modelcerita').value;
  $('#modelcerita').value = '';
  if (m && !modelCerita.includes(m)) { modelCerita.push(m); simpan(kunciModel(), JSON.stringify(modelCerita)); tampilModelCerita(); }
};
$('#muatmodelcerita').onclick = async () => {
  daftarDimuat = true;
  $('#ketmodelcerita').textContent = 'Memuat daftar dari Google…';
  try {
    const m = await invoke('model_teks');
    $('#modelcerita').replaceChildren(el('option', {value: '', textContent: '+ Tambah model…'}), ...m.map((x) => el('option', {value: x, textContent: x})));
    $('#ketmodelcerita').textContent = m.length ? `${m.length} model gratis dari Google.` : 'Tidak ada model (cek API key).';
  } catch (e) { daftarDimuat = false; $('#ketmodelcerita').textContent = String(e); }
};

async function tampilCerita() {
  if ($('#cerita').hidden) return;
  $('#jeniscerita').hidden = Boolean(ceritaStem);
  for (const [s, ya] of [['teks', !pakaiShort && !halamanCerita], ['video', pakaiShort && !halamanCerita], ['kamus', halamanCerita === 'kamus']]) $(`#jeniscerita-${s}`).setAttribute('aria-pressed', ya);
  $('#halamankamus').hidden = halamanCerita !== 'kamus';
  $('#short').hidden = !pakaiShort || Boolean(halamanCerita);
  if (halamanCerita) {
    $('#pilihcerita').hidden = $('#detailcerita').hidden = true;
    return tampilKamus();
  }
  if (pakaiShort) { $('#pilihcerita').hidden = $('#detailcerita').hidden = true; return muatShort(); }
  $('#pilihcerita').hidden = Boolean(ceritaStem);
  $('#detailcerita').hidden = !ceritaStem;
  if (!ceritaStem) return tampilDaftarCerita();
  try { modelCerita = JSON.parse(ingat(kunciModel())) || []; } catch { modelCerita = []; }
  tampilModelCerita();
  if (!daftarDimuat) $('#muatmodelcerita').click();
  const untuk = id, stem = ceritaStem, kunci = `${untuk}/${stem}`;
  $('#buatcerita').disabled = Boolean(cerita.sibuk);
  // bab yang sama tetap tampil selagi dimuat ulang, kalau disembunyikan halaman melompat ke atas
  if (naskahUntuk !== kunci || cerita.sibuk === kunci) $('#hasilcerita').hidden = true;
  naskahUntuk = kunci;
  const judul = bar.get(stem)?.judul || stem;
  if (cerita.sibuk === kunci) { $('#pesancerita').textContent = `Menulis cerita ${judul}… bisa beberapa menit. Anda boleh pindah tab.`; return; }
  try {
    const h = await invoke('info_cerita', {id: untuk, stem});
    if (naskahUntuk !== kunci) return;
    $('#pesancerita').textContent = judul;
    $('#buatcerita').textContent = h.adegan ? 'Buat ulang cerita' : 'Buat cerita';
    if (h.adegan) isiCerita(untuk, h, judul);
  } catch (e) { $('#pesancerita').textContent = String(e); }
}

function isiCerita(untuk, h, judul) {
  const narasi = h.adegan.map((a) => a.narasi.trim()).join(' ');
  $('#katanarasi').textContent = `${tanpaTag(narasi).split(' ').filter(Boolean).length} kata`;
  $('#adegan').value = naskahAdegan(h);
  tampilCekpoin(h);
  $('#daftaradegan').replaceChildren(...h.adegan.map((a) => el('li', {},
    el('p', {className: 'info'}, el('b', {textContent: a.pembicara || 'Narator'}), el('span', {textContent: a.latar})),
    el('p', {textContent: tanpaTag(a.narasi)}),
    el('small', {textContent: a.aksi || (a.tokoh || []).map((t) => `${t.nama}: ${t.ekspresi}, ${t.gerakan}`).join(' · ') || 'tanpa tokoh'}))));
  tampilSuara(h);
  $('#daftarlatar').replaceChildren(...h.latar.map((t) => barisLatar(untuk, t)));
  const stem = ceritaStem;
  segarkanTxt = () => eksporPrompt(namaBabUnduhan(stem), judul, h);
  $('#salinanimasi').onclick = async (e) => {
    e.preventDefault(); // tombol ada di summary: jangan ikut buka/tutup
    try {
      if (hasilAnimasi() === 'agent') {
        const nama = await eksporPrompt(namaBabUnduhan(stem), judul, h);
        await navigator.clipboard.writeText(perintahAgent(namaBabUnduhan(stem)));
        $('#pesananimasi').textContent = `Perintah disalin dan ${nama} disimpan. Tempel di Kiro atau Kimi yang dibuka di ${folderProyek() || 'folder proyek'}.`;
      } else if (salinSingkat()) {
        // ditulis ulang tiap disalin, supaya isinya sesuai pilihan efek saat ini
        const nama = await eksporPrompt(namaBabUnduhan(stem), judul, h);
        await navigator.clipboard.writeText(perintahBaca(nama) + teksFolder(namaBabUnduhan(stem), h));
        $('#pesananimasi').textContent = `Disalin singkat. Lampirkan ${nama} dari Downloads\\Scriptora\\${namaBabUnduhan(stem)}, beserta panduan dan suara.`;
      } else {
        await lengkapiPerabot(h);
        await navigator.clipboard.writeText(promptAnimasi(judul, h, namaBabUnduhan(stem)));
        $('#pesananimasi').textContent = 'Disalin lengkap. Lampirkan berkas suara narasinya.';
      }
    } catch (x) { $('#pesananimasi').textContent = String(x); }
  };
  $('#pesananimasi').textContent = '';
  if (!judulRender) $('#pesanrender').textContent = '';
  tampilVideoBab();
  tampilPerabot();
  tampilHasil();
  $('#hasilcerita').hidden = false;
}

// tempat, tokoh, dan perabot dari zip yang dirender: disetujui = masuk pustaka di folder proyek
const JENIS_BARU = {lokasi: 'Tempat', tokoh: 'Tokoh', perabot: 'Perabot'};
const STATUS_BARU = {baru: 'Baru', diperbarui: 'Diperbarui', disetujui: 'Disetujui'};
let menyimpanBaru = false;
async function tampilPerabot() {
  const untuk = id, stem = ceritaStem, proyek = folderProyek();
  if (!stem) { $('#kartuperabot').hidden = true; return; }
  const daftar = await invoke('perabot_bab', {id: untuk, stem, proyek}).catch(() => []);
  if (untuk !== id || stem !== ceritaStem) return;
  $('#kartuperabot').hidden = !daftar?.length;
  if (!daftar?.length) return;
  if (!menyimpanBaru) $('#pesanperabot').textContent = proyek ? '' : 'Isi Folder proyek di kotak Prompt animasi dulu.';
  const atur = (label, isi, ya, utama) => el('button', {type: 'button', className: utama ? 'utama' : '', textContent: label, disabled: !proyek || menyimpanBaru, onclick: async () => {
    menyimpanBaru = true;
    for (const b of document.querySelectorAll('#daftarperabot .tombol button')) b.disabled = true;
    $('#pesanperabot').textContent = ya ? 'Menyimpan dan menguji pustaka…' : 'Membatalkan…';
    let pesan;
    try {
      await invoke('atur_perabot', {id: untuk, stem, proyek, bab: namaBabUnduhan(stem), kunci: isi.map((p) => p.kunci), ya});
      pesan = ya ? 'Tersimpan. Bab berikutnya sudah bisa memakainya.' : 'Persetujuan dibatalkan; versi sebelumnya kembali.';
      if (hasilAnimasi() !== 'agent') pilihanBerubah(); // txt prompt ikut memuat perabot yang baru disetujui
    } catch (e) { pesan = String(e); }
    menyimpanBaru = false;
    await tampilPerabot();
    if (stem === ceritaStem) $('#pesanperabot').textContent = pesan;
  }});
  const menunggu = daftar.filter((p) => p.status !== 'disetujui');
  $('#daftarperabot').replaceChildren(...daftar.map((p) => el('div', {className: 'perabot'},
    p.gambar ? el('button', {type: 'button', className: 'cuplikan', ariaLabel: `Perbesar gambar ${p.nama}`, onclick: () => { $('#gambarbesar').src = p.gambar; $('#gambarbesar').alt = p.nama; $('#lihatgambar').showModal(); }}, el('img', {src: p.gambar, alt: ''})) : el('span', {className: 'cuplikan', textContent: 'tanpa gambar'}),
    el('div', {},
      el('b', {textContent: p.nama}),
      el('small', {textContent: [JENIS_BARU[p.jenis], p.tempat].filter(Boolean).join(' · ')}),
      el('small', {className: `status ${p.status}`, textContent: STATUS_BARU[p.status]}),
      el('p', {className: 'tombol'}, p.status === 'disetujui' ? atur('Batalkan persetujuan', [p], false) : atur(p.status === 'diperbarui' ? 'Setujui versi baru' : 'Setujui', [p], true))))),
    menunggu.length > 1 ? el('p', {className: 'tombol'}, atur(`Setujui semua (${menunggu.length})`, menunggu, true, true)) : '');
}

function barisLatar(untuk, t) {
  const ciri = el('textarea', {rows: 2, value: t.ciri, ariaLabel: `Ciri ${t.nama}`});
  const gambar = el('img', {alt: `Gambar ${t.nama}`, hidden: true});
  const ket = el('small', {role: 'status'});
  const arg = {id: untuk, jenis: 'latar', nama: t.nama};
  const muat = async () => {
    const url = urlBerkas(await invoke('gambar_aset', arg), 'image/png');
    gambar.src = url; gambar.hidden = false; t.gambar = true;
  };
  const coba = async (kerja) => { try { await kerja(); } catch (e) { ket.textContent = String(e); } };
  ciri.onchange = () => coba(async () => {
    await invoke('simpan_aset', {...arg, ciri: ciri.value, suara: t.suara || '', atribut: t.atribut || ''});
    t.ciri = ciri.value; ket.textContent = 'Tersimpan.';
  });
  if (t.gambar) coba(muat);
  return el('div', {className: 'tokoh'}, el('b', {textContent: t.nama}), ciri,
    el('p', {className: 'tombol'},
      el('button', {textContent: 'Salin prompt', onclick: () => coba(async () => { await navigator.clipboard.writeText(GAMBAR.latar(t.nama, ciri.value)); ket.textContent = 'Prompt disalin.'; })}),
      el('button', {textContent: 'Pilih gambar', onclick: () => coba(async () => { if (await invoke('pilih_gambar_aset', arg)) await muat(); })})),
    ket, gambar);
}

const masukKamus = async () => {
  try {
    const n = await invoke('tambah_kamus', {id, teks: $('#tempelkamus').value});
    $('#tempelkamus').value = '';
    await tampilCerita();
    $('#pesanjson').textContent = `${n} atribut masuk kamus.`;
  } catch (e) { $('#pesanjson').textContent = String(e); }
};
$('#masukkamus').onclick = masukKamus;

$('#buatcerita').onclick = async () => {
  const untuk = id, stem = ceritaStem;
  cerita.sibuk = `${untuk}/${stem}`;
  tampilCerita();
  // diambil sekarang: selagi menunggu, pengguna boleh pindah bab atau proyek
  const judul = bar.get(stem)?.judul || stem, bab = namaBabUnduhan(stem);
  let galat = '';
  try { await proses(`naskah cerita ${bar.get(stem)?.judul || stem}`, 'cerita', () => invoke('buat_cerita', {id: untuk, stem, model: modelCerita})); } catch (e) { galat = String(e); }
  // txt prompt langsung dibuat begitu cerita jadi
  if (!galat) {
    try {
      const h = await invoke('info_cerita', {id: untuk, stem});
      if (h.adegan) await eksporPrompt(bab, judul, h);
    } catch (e) { galat = `Txt prompt belum tersimpan: ${e}`; }
  }
  cerita.sibuk = '';
  await tampilCerita();
  if (galat && id === untuk && ceritaStem === stem) $('#pesancerita').textContent = galat;
};
const salinTeks = async (s) => { try { await navigator.clipboard.writeText($(s).value); $('#pesancerita').textContent = 'Disalin.'; } catch (e) { $('#pesancerita').textContent = String(e); } };
$('#salinadegan').onclick = () => salinTeks('#adegan');
