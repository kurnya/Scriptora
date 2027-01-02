// Unduhan suara dari AI Studio disimpan sebagai Downloads/Scriptora/<nama bagian>.<akhiran asli>.
// Chrome hanya mengizinkan ekstensi menyimpan di dalam folder Downloads.
const berkasSuara = ({mime = '', filename = ''}) => mime.startsWith('audio/') || /\.(wav|mp3|ogg)$/i.test(filename);

function tujuan(unduhan, nama, diStudio = false) {
  const {url = '', finalUrl = '', referrer = '', filename = ''} = unduhan;
  const suara = berkasSuara(unduhan);
  // unduhan data: tidak membawa alamat halaman asal
  // AI Studio mengunduh dari bingkai terisolasi (blob:null/...), tidak membawa alamat; diterima hanya saat tab AI Studio di depan
  const dariStudio = url.startsWith('data:') || (diStudio && url.startsWith('blob:null/')) || [url, finalUrl, referrer].some((u) => /^(blob:)?https:\/\/aistudio\.google\.com\//.test(u));
  // "/" di nama = folder; titik di ujung dibuang supaya tidak ada ".." yang keluar folder
  const aman = String(nama || '').split('/')
    .map((b) => b.replace(/[<>:"\\|?*\x00-\x1f]/g, ' ').replace(/\s+/g, ' ').replace(/^[. ]+|[. ]+$/g, ''))
    .filter(Boolean);
  if (!suara || !dariStudio || !aman.length) return null;
  // nama berkas ikut memuat babnya ("Ch 12 Bagian 2"), jadi tetap jelas kalau dipindah dari foldernya
  if (aman.length > 1) aman.push(`${aman.at(-2)} ${aman.pop()}`);
  const akhiran = filename.match(/\.[a-z0-9]+$/i)?.[0] || '.wav';
  return `Scriptora/${aman.join('/')}${akhiran}`;
}

// ditampilkan di halaman AI Studio supaya kelihatan kenapa sebuah unduhan tidak berganti nama
function kabar(unduhan, nama, diStudio) {
  const filename = tujuan(unduhan, nama, diStudio);
  if (filename) return `Unduhan disimpan di Downloads/${filename}`;
  if (!nama) return 'Nama tidak diganti: tab ini belum diisi lewat Scriptora. Isi dulu dengan "Isi dari Scriptora", jangan muat ulang, baru unduh.';
  return `Nama tidak diganti: sumber unduhan tidak dikenali (${String(unduhan.url || '').slice(0, 60)}).`;
}

// tab Audio AI Studio yang paling terakhir dipakai, selain tab yang baru dibuka
function pilihTab(tab, baru) {
  return tab.filter((t) => t.id !== baru && t.url?.includes('/generate-speech'))
    .sort((a, b) => (b.lastAccessed || 0) - (a.lastAccessed || 0))[0];
}

async function oper(data, baru) {
  const tab = pilihTab(await chrome.tabs.query({url: 'https://aistudio.google.com/*'}), baru);
  // gagal di sini (tab lama belum dimuat ulang, sedang mengisi) = tab baru yang dipakai
  if (!tab || !await chrome.tabs.sendMessage(tab.id, data)) return false;
  await chrome.tabs.update(tab.id, {active: true});
  await chrome.windows.update(tab.windowId, {focused: true});
  await chrome.tabs.remove(baru);
  return true;
}

// Halaman upload. Kolom pertama sudah diisi nama berkas oleh situsnya, jadi ditunggu dulu supaya tidak ditimpa balik.
const KOLOM = {
  youtube: [['#title-textarea #textbox', (d) => d.judul], ['#description-textarea #textbox', (d) => d.desk]],
  tiktok: [['.public-DraftEditor-content, [contenteditable=true]', (d) => d.desk || d.judul]],
};

// salinan bisa ditulis siapa saja, jadi hanya video di folder "video" proyek yang boleh dilampirkan
const videoScriptora = (jalur) => typeof jalur === 'string' && /[\\/]video[\\/].+\.mp4$/i.test(jalur) && !/[\\/]\.\.[\\/]/.test(jalur);
const thumbnailScriptora = (jalur) => typeof jalur === 'string' && /[\\/]video[\\/].+\.(?:jpe?g|png)$/i.test(jalur) && !/[\\/]\.\.[\\/]/.test(jalur);

// potongan ganjil = hashtag
const pecahTagar = (teks) => teks.split(/(#[\p{L}\p{M}\p{N}_]+)/u);

// YouTube Shorts dikenali dari foldernya; video panjang cukup ditempel
const videoShort = (jalur) => /[\\/]video[\\/]short[\\/]/i.test(jalur);

// Titik tengah saran hashtag yang sama persis dan sedang terlihat, atau null.
const SARAN = {
  tiktok: `[...document.querySelectorAll('[class*=mention-list-popover] > *:first-child')]`,
  youtube: `[...document.querySelectorAll('[role=option], [role=option] *, [role=menuitem], tp-yt-paper-item, tp-yt-paper-item *, [role=listbox] *, [class*=suggestion] *')]`,
};
const cariSaran = (platform, tagar) => `(() => {
  const rapi = (e) => e.innerText?.trim().split('\\n')[0].replace(/^#/, '').toLowerCase();
  const e = ${SARAN[platform]}.find((x) => !x.closest('[contenteditable]') && x.getClientRects().length && rapi(x) === ${JSON.stringify(tagar.slice(1).toLowerCase())});
  if (!e) return null;
  e.scrollIntoView({block: 'nearest'});
  const r = e.getBoundingClientRect();
  return [r.x + r.width / 2, r.y + r.height / 2];
})()`;

async function klik(cdp, x, y) {
  for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) {
    await cdp('Input.dispatchMouseEvent', {type, x, y, button: 'left', clickCount: 1});
  }
}

// spasi di sekitar ":" dan huruf besar kecil tidak dibedakan
const rapiNama = (s) => s.toLowerCase().replace(/\s*:\s*/g, ':').replace(/\s+/g, ' ').trim();

// Mencentang satu playlist yang namanya sama persis di YouTube Studio. Tidak pernah membuat playlist baru.
// Mengembalikan '' kalau berhasil, atau alasan gagalnya.
async function pilihPlaylist(cdp, nama) {
  const nilai = async (expression) => (await cdp('Runtime.evaluate', {returnByValue: true, expression})).result.value;
  const titik = async (cari, kali = 20) => {
    for (let i = 0; i < kali; i++) {
      const hasil = await nilai(`(() => {
        const e = ${cari};
        if (!e || !e.getClientRects().length) return null;
        e.scrollIntoView({block: 'center'});
        const r = e.getBoundingClientRect();
        return {x: r.x + r.width / 2, y: r.y + r.height / 2, dicentang: Boolean(e.closest('li, label')?.querySelector('[aria-checked=true], input:checked'))};
      })()`);
      if (hasil) return hasil;
      await new Promise((r) => setTimeout(r, 500));
    }
  };
  const pemicu = `document.querySelector('ytcp-video-metadata-playlists ytcp-dropdown-trigger, ytcp-video-metadata-playlists [role=button], ytcp-video-metadata-playlists button')`;
  const dialog = `document.querySelector('ytcp-playlist-dialog, ytcp-video-metadata-playlists tp-yt-paper-dialog, ytcp-video-metadata-playlists [role=dialog], tp-yt-paper-dialog, [role=dialog]')`;
  const tombolSelesai = `(() => {
    const semua = [];
    const jelajah = (akar) => { for (const x of akar.querySelectorAll('*')) { semua.push(x); if (x.shadowRoot) jelajah(x.shadowRoot); } };
    jelajah(document);
    return semua.find((x) => x.getClientRects().length && (/^(done|selesai)$/i.test((x.innerText || x.textContent || '').trim()) || x.id === 'done-button' || /done|selesai/i.test(x.getAttribute('aria-label') || '')));
  })()`;
  let selesai;
  // klik pertama bisa cuma menutup saran hashtag yang masih terbuka, jadi dicoba lagi
  for (let i = 0; i < 3 && !selesai; i++) {
    const buka = await titik(pemicu);
    if (!buka) return 'kotak Playlist tidak ditemukan';
    await klik(cdp, buka.x, buka.y);
    selesai = await titik(tombolSelesai, 8);
  }
  if (!selesai) return 'daftar playlist tidak terbuka';
  const ekspresiButir = `(() => {
    const namaRapi = ${JSON.stringify(rapiNama(nama))};
    // Pada versi YouTube ini teks playlist dirender di luar root dialog yang terlihat.
    // Cari elemen teks yang terlihat di seluruh halaman agar tidak bergantung pada host DOM.
    const semua = [];
    const jelajah = (akar) => { for (const x of akar.querySelectorAll('*')) { semua.push(x); if (x.shadowRoot) jelajah(x.shadowRoot); } };
    jelajah(document);
    return [...semua].reverse().find((x) => x.getClientRects().length && (${rapiNama})(x.innerText || '') === namaRapi) || null;
  })()`;
  // Daftar kadang beberapa detik menampilkan “Tidak tersedia playlist”. Tunggu item targetnya.
  const butir = await titik(ekspresiButir, 240);
  let terlihat = '';
  if (!butir) terlihat = await nilai(`(document.body.innerText || '').split('\\n').map((x) => x.trim()).filter(Boolean).slice(-20).join(' | ')`);
  else if (!butir.dicentang) await klik(cdp, butir.x, butir.y);
  const tutup = await titik(tombolSelesai, 4);
  if (tutup) await klik(cdp, tutup.x, tutup.y);
  if (!butir) return `nama itu tidak ada di daftar; yang terlihat: ${terlihat || 'kosong'}`;
  return tutup ? '' : 'tombol Selesai tidak ditemukan';
}

async function aturYoutube(cdp, data) {
  const nilai = async (expression) => (await cdp('Runtime.evaluate', {returnByValue: true, expression})).result.value;
  const titik = async (cari, kali = 30, siap = false) => {
    for (let i = 0; i < kali; i++) {
      const hasil = await nilai(`(() => {
        const e = ${cari};
        if (!e || !e.getClientRects().length || (${siap}) && (e.disabled || e.getAttribute('aria-disabled') === 'true')) return null;
        e.scrollIntoView({block: 'center'});
        const r = e.getBoundingClientRect();
        return {x: r.x + r.width / 2, y: r.y + r.height / 2};
      })()`);
      if (hasil) return hasil;
      await new Promise((r) => setTimeout(r, 500));
    }
  };
  const teks = (pola) => `([...document.querySelectorAll('button, ytcp-button, [role=button], [role=radio], label')].find((x) => x.getClientRects().length && ${pola}.test((x.innerText || x.textContent || '').trim())))`;
  const tekan = async (cari, pesan, kali = 30) => {
    const t = await titik(cari, kali, true);
    if (!t) return pesan;
    await klik(cdp, t.x, t.y);
    await new Promise((r) => setTimeout(r, 1200));
    return '';
  };
  const bukanAnak = `(() => {
    const semua = [];
    const jelajah = (akar) => { for (const x of akar.querySelectorAll('*')) { semua.push(x); if (x.shadowRoot) jelajah(x.shadowRoot); } };
    jelajah(document);
    const id = semua.find((x) => x.matches?.('#not-made-for-kids, #VIDEO_MADE_FOR_KIDS_NOT_MADE_FOR_KIDS, [name="VIDEO_MADE_FOR_KIDS"][value*="NOT_MADE_FOR_KIDS" i], [aria-label*="not made for kids" i], [aria-label*="tidak dibuat untuk anak" i]'));
    if (id) return id.getClientRects().length ? id : id.closest('label, [role=radio], ytcp-radio-button, tp-yt-paper-radio-button');
    return semua.reverse().filter((x) => x.matches?.('label, [role=radio], ytcp-radio-button, tp-yt-paper-radio-button')).find((x) => x.getClientRects().length && /tidak[, ]+video ini tidak dibuat untuk anak-anak|not made for kids/i.test((x.innerText || x.textContent || '').replace(/\\s+/g, ' '))) || null;
  })()`;
  let gagal = await tekan(bukanAnak, 'pilihan “tidak dibuat untuk anak-anak” tidak ditemukan');
  if (gagal) return gagal;
  const sudahTercentang = await nilai(`(() => {
    const e = ${bukanAnak};
    const induk = e?.closest('label, [role=radio], ytcp-radio-button, tp-yt-paper-radio-button');
    return Boolean(e?.checked || e?.getAttribute('aria-checked') === 'true' || induk?.getAttribute('aria-checked') === 'true' || induk?.querySelector('input:checked, [aria-checked=true]'));
  })()`);
  if (!sudahTercentang) return 'pilihan “tidak dibuat untuk anak-anak” belum tercentang';
  const berikutnya = `document.querySelector('#next-button, ytcp-button#next-button') || ${teks('/^next$|^berikutnya$/i')}`;
  // Tombol Berikutnya kadang aktif sebelum pemeriksaan/upload awal selesai.
  // Tunggu indikator progres bawah ("Memeriksa 11%..." / "Checking 11%...") hilang.
  const prosesSelesai = await nilai(`(() => {
    const teks = document.querySelector('ytcp-uploads-dialog')?.innerText || document.body.innerText || '';
    return !/(?:memeriksa|checking|processing|mengupload|uploading)\\s+\\d+%|(?:menit|minutes?)\\s+lagi/i.test(teks);
  })()`);
  if (!prosesSelesai) {
    for (let i = 0; i < 1800 && !await nilai(`(() => {
      const teks = document.querySelector('ytcp-uploads-dialog')?.innerText || document.body.innerText || '';
      return !/(?:memeriksa|checking|processing|mengupload|uploading)\\s+\\d+%|(?:menit|minutes?)\\s+lagi/i.test(teks);
    })()`); i++) await new Promise((r) => setTimeout(r, 500));
  }
  const cekProses = await nilai(`(() => {
    const teks = document.querySelector('ytcp-uploads-dialog')?.innerText || document.body.innerText || '';
    return !/(?:memeriksa|checking|processing|mengupload|uploading)\\s+\\d+%|(?:menit|minutes?)\\s+lagi/i.test(teks);
  })()`);
  if (!cekProses) return 'pemeriksaan awal YouTube belum selesai';
  const siapPertama = await titik(berikutnya, 240, true);
  if (!siapPertama) return 'YouTube masih memuat video atau playlist; tombol Berikutnya belum aktif';
  for (let i = 0; i < 2; i++) {
    gagal = await tekan(berikutnya, `tombol Berikutnya ke-${i + 1} tidak ditemukan`, 240);
    if (gagal) return gagal;
  }
  const publik = data.publikasi === 'schedule' ? '' : await tekan(`document.querySelector('#privacy-public, [aria-label*="public" i], [aria-label*="publik" i]') || ${teks('/^public$|^publik$/i')}`, 'pilihan Publik tidak ditemukan');
  if (publik) return publik;
  if (data.publikasi !== 'schedule') return '';
  if (!data.jadwal) return 'mode Atur jadwal dipilih, tetapi tanggal dan waktu belum diisi';
  gagal = await tekan(`document.querySelector('#privacy-schedule, [aria-label*="schedule" i], [aria-label*="jadwal" i]') || ${teks('/^schedule$|^jadwalkan$|^jadwal$/i')}`, 'pilihan Jadwalkan tidak ditemukan');
  if (gagal) return gagal;
  const [tanggal, waktu] = data.jadwal.split('T');
  const isi = async (selector, value) => nilai(`(() => {
    const e = document.querySelector(${JSON.stringify(selector)});
    if (!e) return false;
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set;
    setter.call(e, ${JSON.stringify(value)});
    e.dispatchEvent(new Event('input', {bubbles: true}));
    e.dispatchEvent(new Event('change', {bubbles: true}));
    return true;
  })()`);
  if (!await isi('input[type=date], input[aria-label*="date" i], input[aria-label*="tanggal" i]', tanggal)) return 'kolom tanggal jadwal tidak ditemukan';
  if (!await isi('input[type=time], input[aria-label*="time" i], input[aria-label*="waktu" i]', waktu)) return 'kolom waktu jadwal tidak ditemukan';
  return '';
}

// perintah ke halaman yang tidak dijawab (tab macet, ada dialog) tidak boleh menggantung selamanya
function batasi(janji, ms, langkah) {
  let jam;
  return Promise.race([janji, new Promise((_, tolak) => {
    jam = setTimeout(() => tolak(new Error(`Halaman tidak merespons saat ${langkah}. Muat ulang halamannya, lalu coba lagi.`)), ms);
  })]).finally(() => clearTimeout(jam));
}

async function tekan(cdp, key, vk, text, lain = {}) {
  await cdp('Input.dispatchKeyEvent', {type: text ? 'keyDown' : 'rawKeyDown', key, windowsVirtualKeyCode: vk, ...(text && {text}), ...lain});
  await cdp('Input.dispatchKeyEvent', {type: 'keyUp', key, windowsVirtualKeyCode: vk});
}

// Editor TikTok (Draft.js) rusak kalau isinya diubah langsung oleh browser, apalagi baris baru:
// pilih semua, hapus, dan Enter dikirim sebagai tombol supaya ditangani editornya sendiri.
async function kosongkanTikTok(cdp) {
  await tekan(cdp, 'a', 65, undefined, {modifiers: 2, commands: ['selectAll']});
  await tekan(cdp, 'Backspace', 8);
}

async function tulis(cdp, platform, teks) {
  if (platform !== 'tiktok') return cdp('Input.insertText', {text: teks});
  for (const [i, baris] of teks.split(/\r?\n/).entries()) {
    if (i) await tekan(cdp, 'Enter', 13, '\r');
    if (baris) await cdp('Input.insertText', {text: baris});
  }
}

// Hashtag hanya aktif kalau diketik huruf demi huruf lalu dipilih dari sarannya.
// Mengembalikan hashtag yang sarannya tidak ditemukan.
async function ketikTagar(cdp, platform, kolom, teks) {
  const jeda = (ms) => new Promise((r) => setTimeout(r, ms));
  const nilai = async (kode) => (await cdp('Runtime.evaluate', {expression: kode, returnByValue: true})).result.value;
  const lewat = [];
  let berspasi = false;
  const masihAda = async () => {
    if (!await nilai(`Boolean(${kolom})`)) throw new Error('Halaman menampilkan error atau kolom teksnya hilang saat diisi. Muat ulang halamannya, lalu coba lagi.');
  };
  for (const [i, potong] of pecahTagar(teks).entries()) {
    await masihAda();
    if (i % 2 === 0) {
      const sisa = berspasi ? potong.replace(/^ /, '') : potong;
      if (sisa) await tulis(cdp, platform, sisa);
      continue;
    }
    for (const huruf of potong) { await tekan(cdp, huruf, 0, huruf); await jeda(40); }
    let titik;
    for (let j = 0; j < 10 && !titik; j++) {
      await jeda(500);
      titik = await nilai(cariSaran(platform, potong));
    }
    if (titik) {
      const [x, y] = titik;
      await klik(cdp, x, y);
    } else {
      lewat.push(potong);
      await tekan(cdp, ' ', 32, ' ');
    }
    await jeda(300);
    // klik bisa memindahkan fokus; kembalikan ke ujung kolom
    await nilai(`(() => { const e = ${kolom}; if (!e.contains(document.activeElement)) { e.focus(); getSelection().selectAllChildren(e); getSelection().collapseToEnd(); } })()`);
    berspasi = await nilai(`/[ \\u00a0]\\n*$/.test(${kolom}.innerText)`);
  }
  await masihAda();
  return lewat;
}

async function unggah(data, tabId) {
  if (!videoScriptora(data.file) || !KOLOM[data.platform]) throw new Error('Data dari Scriptora tidak dikenal.');
  if (data.thumbnail && !thumbnailScriptora(data.thumbnail)) throw new Error('Thumbnail dari Scriptora tidak dikenal.');
  if (!await chrome.extension.isAllowedFileSchemeAccess()) {
    throw new Error('Nyalakan dulu "Allow access to file URLs" di chrome://extensions, bagian Details ekstensi Scriptora.');
  }
  const target = {tabId};
  let langkah = 'menyambung ke halaman';
  const lapor = (t) => { langkah = t; chrome.tabs.sendMessage(tabId, {langkah: t}).catch(() => {}); };
  lapor(langkah);
  await batasi(chrome.debugger.attach(target, '1.3'), 15000, langkah);
  try {
    const cdp = (perintah, isi) => batasi(chrome.debugger.sendCommand(target, perintah, isi), 30000, langkah);
    const cari = async (kode, kali) => {
      for (let i = 0; i < kali; i++) {
        const {result} = await cdp('Runtime.evaluate', {expression: kode});
        if (result.objectId) return result.objectId;
        await new Promise((r) => setTimeout(r, 500));
      }
    };
    lapor('memasang video');
    const berkas = await cari(`document.querySelector('input[type=file]:not([accept*="image" i])') || document.querySelector('input[type=file]')`, 120);
    if (!berkas) throw new Error('Tempat unggah tidak ditemukan di halaman.');
    await cdp('DOM.setFileInputFiles', {files: [data.file], objectId: berkas});
    if (data.platform === 'youtube' && data.thumbnail) {
      lapor('memasang thumbnail');
      const sampul = await cari(`([...document.querySelectorAll('input[type=file]')].find((x) => /image\\//i.test(x.accept) || /\\.(?:jpe?g|png)/i.test(x.accept)))`, 120);
      if (!sampul) throw new Error('Video terpasang, tetapi tempat unggah thumbnail tidak ditemukan. Pastikan akun YouTube boleh memakai thumbnail kustom.');
      await cdp('DOM.setFileInputFiles', {files: [data.thumbnail], objectId: sampul});
    }
    let pertama = true;
    const lewat = [];
    for (const [pilih, ambil] of KOLOM[data.platform]) {
      const teks = ambil(data), e = `document.querySelector(${JSON.stringify(pilih)})`;
      if (!teks) continue;
      lapor('mengisi teks');
      if (pertama) await cari(`${e}?.textContent.trim() ? ${e} : null`, 30);
      pertama = false;
      if (!await cari(e, 120)) throw new Error('Video terpasang, tetapi kolom teksnya tidak ditemukan.');
      if (data.platform === 'tiktok') {
        await cdp('Runtime.evaluate', {expression: `${e}.focus()`});
        await kosongkanTikTok(cdp);
      } else await cdp('Runtime.evaluate', {expression: `${e}.focus(); document.execCommand('selectAll')`});
      if (data.platform === 'tiktok' || videoShort(data.file)) lewat.push(...await ketikTagar(cdp, data.platform, e, teks));
      else await cdp('Input.insertText', {text: teks});
    }
    // tanpa nama, playlist tidak bisa dipilihkan: katakan, jangan diam
    let alasan = '';
    const tanpaNama = data.platform === 'youtube' && !data.playlist;
    if (data.platform === 'youtube' && data.playlist) {
      lapor('memilih playlist');
      alasan = await pilihPlaylist(cdp, data.playlist);
    }
    let publikasi = '';
    if (data.platform === 'youtube' && !alasan) {
      lapor('mengatur publikasi');
      publikasi = await aturYoutube(cdp, data);
    }
    return {lewat, playlist: tanpaNama ? 'nama playlist kosong. Isi "Singkatan novel" di pengaturan Scriptora' : alasan && `${data.playlist} (${alasan})`, publikasi};
  } finally {
    await chrome.debugger.detach(target).catch(() => {});
  }
}

if (globalThis.chrome?.downloads) {
  chrome.runtime.onMessage.addListener((data, pengirim, balas) => {
    if (data.unggah) unggah(data.unggah, pengirim.tab.id).then(balas, (e) => balas({galat: e.message}));
    else oper(data, pengirim.tab.id).then(balas, () => balas(false));
    return true;
  });
  chrome.downloads.onDeterminingFilename.addListener((unduhan, sarankan) => {
    Promise.all([
      chrome.storage.local.get('nama'),
      chrome.tabs.query({active: true, lastFocusedWindow: true, url: 'https://aistudio.google.com/*'}),
    ]).then(([{nama}, depan]) => {
      const diStudio = depan.length > 0;
      const filename = tujuan(unduhan, nama, diStudio);
      sarankan(filename ? {filename, conflictAction: 'uniquify'} : undefined);
      if (!berkasSuara(unduhan)) return;
      chrome.tabs.query({url: 'https://aistudio.google.com/*'}).then((tab) => {
        for (const t of tab) chrome.tabs.sendMessage(t.id, {kabar: kabar(unduhan, nama, diStudio)}).catch(() => {});
      });
    }, () => sarankan());
    return true; // sarankan() dipanggil belakangan
  });
}
if (typeof module !== 'undefined') module.exports = Object.assign(tujuan, {pilihTab, kabar, videoScriptora, thumbnailScriptora, videoShort, pecahTagar, rapiNama, batasi});
