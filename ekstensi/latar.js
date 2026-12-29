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
async function pilihPlaylist(cdp, nama) {
  const titik = async (cari, kali = 20) => {
    for (let i = 0; i < kali; i++) {
      const {result} = await cdp('Runtime.evaluate', {returnByValue: true, expression: `(() => {
        const e = ${cari};
        if (!e || !e.getClientRects().length) return null;
        e.scrollIntoView({block: 'center'});
        const r = e.getBoundingClientRect();
        return {x: r.x + r.width / 2, y: r.y + r.height / 2, dicentang: Boolean(e.closest('li, label')?.querySelector('[aria-checked=true], input:checked'))};
      })()`});
      if (result.value) return result.value;
      await new Promise((r) => setTimeout(r, 500));
    }
  };
  const buka = await titik(`document.querySelector('ytcp-video-metadata-playlists ytcp-dropdown-trigger, ytcp-video-metadata-playlists [role=button]')`);
  if (!buka) return false;
  await klik(cdp, buka.x, buka.y);
  const butir = await titik(`[...document.querySelectorAll('ytcp-playlist-dialog *')].findLast((x) => (${rapiNama})(x.innerText || '') === ${JSON.stringify(rapiNama(nama))})`);
  if (butir && !butir.dicentang) await klik(cdp, butir.x, butir.y);
  const selesai = await titik(`document.querySelector('ytcp-playlist-dialog .done-button, ytcp-playlist-dialog #done-button')`, 4);
  if (selesai) await klik(cdp, selesai.x, selesai.y);
  return Boolean(butir && selesai);
}

// Hashtag hanya aktif kalau diketik huruf demi huruf lalu dipilih dari sarannya.
// Mengembalikan hashtag yang sarannya tidak ditemukan.
async function ketikTagar(cdp, platform, kolom, teks) {
  const tekan = async (key, text, vk) => {
    await cdp('Input.dispatchKeyEvent', {type: 'keyDown', key, text, windowsVirtualKeyCode: vk});
    await cdp('Input.dispatchKeyEvent', {type: 'keyUp', key, windowsVirtualKeyCode: vk});
  };
  const jeda = (ms) => new Promise((r) => setTimeout(r, ms));
  const nilai = async (kode) => (await cdp('Runtime.evaluate', {expression: kode, returnByValue: true})).result.value;
  const lewat = [];
  let berspasi = false;
  for (const [i, potong] of pecahTagar(teks).entries()) {
    if (i % 2 === 0) {
      const sisa = berspasi ? potong.replace(/^ /, '') : potong;
      if (sisa) await cdp('Input.insertText', {text: sisa});
      continue;
    }
    for (const huruf of potong) { await tekan(huruf, huruf); await jeda(40); }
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
      await tekan(' ', ' ', 32);
    }
    await jeda(300);
    // klik bisa memindahkan fokus; kembalikan ke ujung kolom
    await nilai(`(() => { const e = ${kolom}; if (!e.contains(document.activeElement)) { e.focus(); getSelection().selectAllChildren(e); getSelection().collapseToEnd(); } })()`);
    berspasi = await nilai(`/[ \\u00a0]\\n*$/.test(${kolom}.innerText)`);
  }
  return lewat;
}

async function unggah(data, tabId) {
  if (!videoScriptora(data.file) || !KOLOM[data.platform]) throw new Error('Data dari Scriptora tidak dikenal.');
  if (!await chrome.extension.isAllowedFileSchemeAccess()) {
    throw new Error('Nyalakan dulu "Allow access to file URLs" di chrome://extensions, bagian Details ekstensi Scriptora.');
  }
  const target = {tabId};
  await chrome.debugger.attach(target, '1.3');
  try {
    const cdp = (perintah, isi) => chrome.debugger.sendCommand(target, perintah, isi);
    const cari = async (kode, kali) => {
      for (let i = 0; i < kali; i++) {
        const {result} = await cdp('Runtime.evaluate', {expression: kode});
        if (result.objectId) return result.objectId;
        await new Promise((r) => setTimeout(r, 500));
      }
    };
    const berkas = await cari(`document.querySelector('input[type=file]')`, 120);
    if (!berkas) throw new Error('Tempat unggah tidak ditemukan di halaman.');
    await cdp('DOM.setFileInputFiles', {files: [data.file], objectId: berkas});
    let pertama = true;
    const lewat = [];
    for (const [pilih, ambil] of KOLOM[data.platform]) {
      const teks = ambil(data), e = `document.querySelector(${JSON.stringify(pilih)})`;
      if (!teks) continue;
      if (pertama) await cari(`${e}?.textContent.trim() ? ${e} : null`, 30);
      pertama = false;
      if (!await cari(e, 120)) throw new Error('Video terpasang, tetapi kolom teksnya tidak ditemukan.');
      await cdp('Runtime.evaluate', {expression: `${e}.focus(); document.execCommand('selectAll')`});
      if (data.platform === 'tiktok' || videoShort(data.file)) lewat.push(...await ketikTagar(cdp, data.platform, e, teks));
      else await cdp('Input.insertText', {text: teks});
    }
    const gagal = data.platform === 'youtube' && data.playlist && !await pilihPlaylist(cdp, data.playlist);
    return {lewat, playlist: gagal ? data.playlist : ''};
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
if (typeof module !== 'undefined') module.exports = Object.assign(tujuan, {pilihTab, kabar, videoScriptora, videoShort, pecahTagar, rapiNama});
