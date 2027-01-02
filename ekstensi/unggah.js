// Halaman upload YouTube Studio dan TikTok: menyerahkan data dari Scriptora ke latar.js.
// Videonya dan teksnya diisikan; tombol Berikutnya/Posting tetap ditekan sendiri.
// dicatat sebelum halaman sempat mengubah alamatnya
const otomatisUnggah = location.hash.includes('scriptora');
const platform = location.hostname.includes('tiktok') ? 'tiktok' : 'youtube';

// Data ada di bagian HTML salinan; teks biasanya tetap lokasi video, jadi Ctrl+V manual masih jalan.
async function bacaUnggah() {
  for (const butir of await navigator.clipboard.read()) {
    if (!butir.types.includes('text/html')) continue;
    const kode = (await (await butir.getType('text/html')).text()).match(/SCRIPTORA:([A-Za-z0-9+/=]+)/)?.[1];
    if (kode) return JSON.parse(new TextDecoder().decode(Uint8Array.from(atob(kode), (c) => c.charCodeAt(0))));
  }
  return null;
}

function pasangUnggah() {
  const kotak = document.createElement('div');
  kotak.style.cssText = 'position:fixed;right:16px;bottom:16px;z-index:2147483647;display:flex;gap:10px;align-items:center;font:13px sans-serif';
  const pesan = document.createElement('span');
  pesan.setAttribute('role', 'status');
  pesan.style.cssText = 'background:#202124;color:#fff;padding:6px 10px;border-radius:8px;max-width:360px';
  pesan.hidden = true;
  const tombol = document.createElement('button');
  tombol.textContent = 'Unggah dari Scriptora';
  tombol.style.cssText = 'background:#4f6f60;color:#fff;border:0;border-radius:999px;padding:8px 18px;cursor:pointer;font:inherit;white-space:nowrap';
  tombol.onclick = async () => {
    tombol.disabled = true; pesan.hidden = false; pesan.textContent = 'Mengunggah…';
    try {
      const data = await bacaUnggah();
      if (data?.scriptora !== 2 || data.platform !== platform) throw new Error(`Tekan dulu tombol Upload ke ${platform === 'tiktok' ? 'TikTok' : 'YouTube'} di Scriptora.`);
      const {galat, lewat, playlist, publikasi} = await chrome.runtime.sendMessage({unggah: data});
      if (galat) throw new Error(galat);
      const kurang = [
        lewat.length && `hashtag belum dipilih dari saran: ${lewat.join(' ')}`,
        playlist && `playlist belum dipilih: ${playlist}`,
        publikasi && `pengaturan publikasi belum selesai: ${publikasi}`,
      ].filter(Boolean);
      pesan.textContent = kurang.length
        ? `Terisi, tetapi ${kurang.join('; ')}. Periksa.`
        : data.platform === 'youtube'
          ? 'Video, thumbnail, playlist, dan publikasi siap. Periksa, lalu tekan Post sendiri.'
          : 'Video dan teks terisi. Periksa, lalu lanjutkan sendiri.';
    } catch (e) { pesan.textContent = e.message; }
    tombol.disabled = false;
  };
  chrome.runtime.onMessage.addListener((m) => { if (m.langkah && tombol.disabled) pesan.textContent = `Mengunggah: ${m.langkah}…`; });
  kotak.append(pesan, tombol);
  document.body.append(kotak);
  if (otomatisUnggah) {
    history.replaceState(null, '', location.pathname + location.search);
    // membaca salinan hanya bisa saat tab ini sedang dilihat
    (async () => {
      while (!document.hasFocus()) await new Promise((r) => setTimeout(r, 200));
      tombol.click();
    })();
  }
}
if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', pasangUnggah); else pasangUnggah();
