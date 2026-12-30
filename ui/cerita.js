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
    const jalur = await invoke('render_short', {id: untuk, stem, ganti});
    if (jalur) {
      tinjauan = {untuk, stem, ganti, nama: judulRender};
      $('#videorender').src = window.__TAURI__.core.convertFileSrc(jalur);
      tampilTinjauan();
    }
    pesan.textContent = jalur ? `${judulRender}: selesai. Tinjau videonya di bawah.` : '';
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
    const semua = await invoke('semua_tokoh', {id: untuk});
    if (untuk !== id || halamanCerita !== 'kamus') return;
    $('#daftartokoh').replaceChildren(...(semua.length ? semua.map((t) => kartuTokoh(untuk, t))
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
  const semua = [...$('#daftartokoh').querySelectorAll('details.karakter')];
  for (const d of semua) {
    const isi = [d.querySelector('summary b').textContent, ...[...d.querySelectorAll('input,textarea')].map((x) => x.value)].join(' ').toLowerCase();
    d.hidden = !kata.every((k) => isi.includes(k));
  }
  const cocok = semua.filter((d) => !d.hidden).length;
  $('#hasilcari').textContent = kata.length ? (cocok ? `${cocok} dari ${semua.length} karakter` : 'Tidak ada karakter yang cocok.') : '';
}
$('#caritokoh').oninput = saringTokoh;

// satu karakter di daftar, detailnya muncul saat ditekan; setiap perubahan langsung disimpan
function kartuTokoh(untuk, t) {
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
  // klik dua kali supaya tidak terhapus tak sengaja
  const hapus = el('button', {type: 'button', className: 'hapus', textContent: 'Hapus', onclick: () => coba(async () => {
    if (hapus.textContent === 'Hapus') { hapus.textContent = 'Yakin hapus?'; return; }
    await invoke('hapus_tokoh', {id: untuk, nama: t.nama});
    await tampilKamus();
  })});
  hapus.onblur = () => { hapus.textContent = 'Hapus'; };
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
        ket, hapus)));
  d.ontoggle = () => { if (d.open) tokohTerbuka.add(`${untuk}/${t.nama}`); else tokohTerbuka.delete(`${untuk}/${t.nama}`); };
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
    efek: '- Boleh menambahkan efek suara yang sesuai adegan (ketukan pintu, langkah kaki, detak jam, dan sebagainya) yang dibuat dengan code dan dicampur ke .wav itu, dengan volume pelan supaya tidak menutupi atau mengganggu narasi.',
    periksa: '- Sebelum mengirim, periksa cuplikan gambar tiap adegan lewat drawFrame dan perbaiki yang tumpang tindih.',
  },
  video: {
    format: '- Video potrait 1080x1920, 30 fps. Hasil akhirnya satu berkas MP4 siap unggah yang sudah bersuara.\n- Render sendiri dengan HTML5 Canvas + ffmpeg (bukan tipe Motion, karena tipe itu tidak bisa memuat rekaman suara saya) dan gabungkan dengan suara saya.',
    suara: '- Suara narasi dan dialog jangan dibuat sendiri. Pakai berkas suara terlampir (Bagian 1, Bagian 2, dst. diputar berurutan menurut nomornya, mulai setelah pembuka) sebagai suara video, dan cocokkan waktu tiap adegan dan gerak mulut dengannya. Kalau tidak ada berkas suara terlampir, minta dulu sebelum merender.',
    efek: '- Boleh menambahkan efek suara yang sesuai adegan (ketukan pintu, langkah kaki, detak jam, dan sebagainya) yang dibuat dengan code, dengan volume pelan supaya tidak menutupi atau mengganggu narasi.',
    periksa: '- Sebelum merender video penuh, periksa cuplikan gambar tiap adegan dan perbaiki yang tumpang tindih.',
  },
};

const aturan = (v) => `ATURAN GAYA (wajib sama di setiap bab, standar 2.5D v2 terkunci):
${v.format}
- Tokoh dan latar digambar dengan code (canvas), bergaya kartun hangat 2.5D berlapis supaya hidup: kamera paralaks yang lembut, arsitektur perspektif 3/4, cahaya volumetrik, bayangan jatuh yang searah, rim light pada tokoh, dan debu melayang. Panggung, lantai, tangga, dan pintu WAJIB satu bidang dengan tokoh (depth 1.00) supaya tidak bergeser dari kaki tokoh; adegan tangga wajib mengikuti kemiringan anak tangga lewat fungsi stairFloorY(x).
- Badan semua tokoh identik dan terkunci: stickman, garis hitam membulat tebal 21 dengan lapisan luar krem tebal 36, pada kotak 600x900. Kepala bulat krem radius 150 bergaris tebal, mata oval besar berkilau, pipi merona, kedip otomatis. Font Nunito (pakai yang ada di komputer lewat local(), cadangan sans-serif).
- Tiap tokoh dibedakan oleh bentuk dan warna rambut serta warna syalnya, sesuai cirinya. Sekali dirancang, desainnya tidak diubah lagi di bab berikutnya.
- Gerak harus luwes: tangan dan kaki melengkung, ada napas halus, kedip, ancang-ancang sebelum bergerak, dan berhenti dengan lembut. Pergantian adegan halus.
- Latar berlapis (belakang, tengah, panggung, depan) dengan gerak kecil (lampu berkelip, bulan berpendar). Kalau suatu tokoh atau latar punya gambar terlampir, pakai gambar itu sebagai acuan bentuk dan warnanya. Teks narasi tampil di atas, mudah dibaca.
- Pembuka kaya sekitar 4 detik: judul novel dan judul bab di atas adegan yang hidup (belum ada narasi). Penutup sesudah cerita: pertanyaan narator di adegan terakhir ditampilkan sebagai tulisan selama dibacakan, lalu sekitar 4 detik penutup yang sesuai konteks akhir bab dengan tulisan "Bersambung" dan ajakan mengikuti bab berikutnya. Jangan berakhir mendadak.
${v.suara}
${v.efek}
- Mulut bergerak hanya pada tokoh yang tertulis sedang berbicara; saat Narator bicara, mulut tokoh diam.
- Kalau di percakapan ini sudah ada animasi bab sebelumnya, pakai ulang code karakter, gerakan, dan latarnya.
- Tata letak rapi, tidak boleh ada yang tumpang tindih. Teks narasi hanya di area atas (y 100 sampai 500), rata tengah, paling banyak 4 baris; kalimat panjang dipecah dan tampil bergantian.
- Isi setiap adegan (tokoh, benda, tulisan, dan efek) ditata rapi dengan jarak yang cukup dan tidak saling tumpang tindih.
${v.periksa}
- Atribut di bawah tiap tokoh adalah kamus karakter. Semua atribut penampilan tokoh (juga yang sudah dipakai di bab sebelumnya) dipertahankan penuh, persis sesuai rinciannya (bentuk, ukuran, kode warna). Barang yang dipegang muncul saat adegan memerlukannya, digambar lewat callback held() supaya menempel di tangan.
- Kalau kamu merancang tokoh atau atribut yang belum ada di kamus (atau belum punya kode warna), akhiri jawaban dengan satu blok kode json persis berbentuk ini, hanya berisi yang baru (atribut lama tidak ditimpa, jadi varian lain diberi nama jenis lain, misalnya "topi pesta"), satu teks "jenis: rincian" per atribut, tanpa titik koma di rincian. Templatnya: {"kamus":[{"nama":"Nama tokoh","atribut":["jenis: rincian bentuk dan kode warna"]}]}`;

const hasilAnimasi = () => (ingat('hasilanimasi') === 'video' ? 'video' : 'kode');
function tampilHasil() {
  for (const r of document.querySelectorAll('[name=hasilanimasi]')) r.checked = r.value === hasilAnimasi();
}
$('#hasilanimasi').onchange = (e) => {
  try { localStorage.setItem('hasilanimasi', e.target.value); } catch {}
  $('#pesananimasi').textContent = '';
  tampilHasil();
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

function tampilSuara(h) {
  // nama unduhan di ekstensi: nomor chapter, atau nama berkas bab bila judulnya tanpa nomor
  const nomor = bar.get(ceritaStem)?.judul.match(/^Chapter\s+(\d+)/i)?.[1];
  const namaBab = nomor ? `Ch ${nomor}` : ceritaStem;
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

function promptAnimasi(judul, h) {
  const daftar = (aset) => aset.map((a) => `- ${a.nama}: ${a.ciri}${a.gambar ? ` [acuan terlampir: ${a.berkas}]` : ''}`
    + (a.atribut || '').split('\n').filter((b) => b.trim()).map((b) => `\n  - ${b.trim()}`).join('')).join('\n');
  return `Buatkan animasi cerita "${judul}" dari naskah di bawah.\n\n${aturan(HASIL[hasilAnimasi()])}\n\nTOKOH:\n${daftar(h.tokoh)}\n\nLATAR:\n${daftar(h.latar)}\n\nNASKAH ADEGAN:\n${$('#adegan').value}`;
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
  $('#adegan').value = h.adegan.map((a, i) => `${i + 1}. [${a.latar}] ${(a.tokoh || []).map((t) => `${t.nama}: ${t.ekspresi}, ${t.gerakan}`).join('; ') || 'tanpa tokoh'}\n${a.pembicara ? `${a.pembicara} berbicara` : 'Narator'}: ${tanpaTag(a.narasi)}`).join('\n\n');
  $('#daftaradegan').replaceChildren(...h.adegan.map((a) => el('li', {},
    el('p', {className: 'info'}, el('b', {textContent: a.pembicara || 'Narator'}), el('span', {textContent: a.latar})),
    el('p', {textContent: tanpaTag(a.narasi)}),
    el('small', {textContent: (a.tokoh || []).map((t) => `${t.nama}: ${t.ekspresi}, ${t.gerakan}`).join(' · ') || 'tanpa tokoh'}))));
  tampilSuara(h);
  $('#daftarlatar').replaceChildren(...h.latar.map((t) => barisLatar(untuk, t)));
  $('#salinanimasi').onclick = async () => {
    try {
      await navigator.clipboard.writeText(promptAnimasi(judul, h));
      $('#pesananimasi').textContent = 'Disalin. Lampirkan berkas suara narasinya.';
    } catch (e) { $('#pesananimasi').textContent = String(e); }
  };
  $('#pesananimasi').textContent = '';
  if (!judulRender) $('#pesanrender').textContent = '';
  tampilVideoBab();
  tampilHasil();
  $('#hasilcerita').hidden = false;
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
  let galat = '';
  try { await invoke('buat_cerita', {id: untuk, stem, model: modelCerita}); } catch (e) { galat = String(e); catat(galat, 'deskripsi'); }
  cerita.sibuk = '';
  await tampilCerita();
  if (galat && id === untuk && ceritaStem === stem) $('#pesancerita').textContent = galat;
};
const salinTeks = async (s) => { try { await navigator.clipboard.writeText($(s).value); $('#pesancerita').textContent = 'Disalin.'; } catch (e) { $('#pesancerita').textContent = String(e); } };
$('#salinadegan').onclick = () => salinTeks('#adegan');
