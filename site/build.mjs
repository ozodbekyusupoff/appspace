// Writes the three pages into public/. Run by `firebase deploy` (predeploy) or `node build.mjs`.
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { createHash } from 'node:crypto';
import assert from 'node:assert';
import { LANGS, T } from './text.mjs';

process.chdir(import.meta.dirname);
const SITE = 'https://appspace-app.web.app';
const REPO = 'https://github.com/ozodbekyusupoff/appspace';
const AUTHOR = 'https://ozodbeksobirjonovich.uz';
const release = JSON.parse(readFileSync('release.json'));
const template = readFileSync('template.html', 'utf8');
const url = (lang) => `${SITE}/${lang === 'en' ? '' : `${lang}/`}`;
const stamp = (file) => `/${file}?${createHash('sha256').update(readFileSync(`public/${file}`)).digest('hex').slice(0, 8)}`;
const icon = (d) => `<svg viewBox="0 0 24 24" aria-hidden="true">${d}</svg>`;
// Drawings from src/ui/icon.rs.
const NAV = {
  discover: '<path d="M12 3.5 14.6 9 20.5 9.7 16.1 13.8 17.3 19.7 12 16.8 6.7 19.7 7.9 13.8 3.5 9.7 9.4 9Z"/>',
  browsers: '<circle cx="12" cy="12" r="9"/><path d="M3 12H21M12 3C15 6 15 18 12 21M12 3C9 6 9 18 12 21"/>',
  chat: '<path d="M4 5H20V16H11L6.5 20V16H4Z"/>',
  work: '<path d="M6 3H14L18 7V21H6ZM9.5 11.5H14.5M9.5 15.5H14.5"/>',
  media: '<circle cx="12" cy="12" r="9"/><path d="M10 8.5 15.5 12 10 15.5Z"/>',
  create: '<path d="M19.5 4.5 11 13M9 13C6 13 6.5 17 3.5 18.5 7 20.5 12 19.5 11.5 15.5Z"/>',
  games: '<path d="M7 7H17C20 7 21.5 17.5 19 18 17 18.4 16 15 14.5 15H9.5C8 15 7 18.4 5 18 2.5 17.5 4 7 7 7ZM8.5 9.7V12.3M7.2 11H9.8M15.5 11H15.6"/>',
  code: '<path d="M8.5 7 3.5 12 8.5 17M15.5 7 20.5 12 15.5 17"/>',
  tools: '<path d="M20 7.5A5 5 0 0 1 13.5 13L7 19.5A1.8 1.8 0 0 1 4.5 17L11 10.5A5 5 0 0 1 16.5 4L13.8 6.7 14.4 9.6 17.3 10.2Z"/>',
};
const POPULAR = [['chrome', 'Google Chrome'], ['whatsapp', 'WhatsApp'], ['zip7', '7-Zip'], ['anydesk', 'AnyDesk'], ['zoom', 'Zoom Workplace'], ['winrar', 'WinRAR'], ['spotify', 'Spotify'], ['vscode', 'Visual Studio Code']];
// What the app really showed for "vlc" on 2026-12-29.
const FOUND = [['VLC media player', 'winget · VideoLAN', 4], ['VLC UWP', 'Microsoft Store · VideoLAN', 4], ['VLC Nightly', 'Chocolatey · VideoLAN Organization', 4], ['VLC Skins (Install)', 'Chocolatey · Various', 4], ['VLC media player (Nightly)', 'winget · VideoLAN', 2], ['Jellyfin VLC Bridge', 'winget · CrySer66', 2], ['vlc-qt', 'GitHub · VLC-Qt', 5], ['vlcj', 'GitHub · Java framework for the vlc...', 3]];
// SHA-256 of vlc-3.0.24-win64.exe in the winget list.
const HASH = 'd711e1e1fe52052748c39080c7dce63f6b7e4c315efedf1774a3f1957b782ff3';

for (const [key, values] of Object.entries(T)) assert.equal(values.length, LANGS.length, key);
assert.match(release.sha256, /^[0-9a-f]{64}$/);

LANGS.forEach((lang, index) => {
  const t = Object.fromEntries(Object.entries(T).map(([key, values]) => [key, values[index]]));
  const row = (tile, name, line) => `<div class="row">${tile}<p><b>${name}</b><span>${line}</span></p><i class="pill">${t.a_install}</i></div>`;
  const size = (bytes) => (bytes / 1e6).toLocaleString(lang === 'en' ? 'en' : 'ru', { maximumFractionDigits: 1 });
  const person = { '@type': 'Person', '@id': `${AUTHOR}/#person`, name: 'Ozodbek Yusupov', alternateName: ['Ozodbek Sobirjonovich', 'Ozodbek Yusupoff'], url: AUTHOR };
  const values = {
    ...t, lang, url: url(lang), site: SITE, repo: REPO, author: AUTHOR,
    file: `${REPO}/releases/latest/download/AppSpace.exe`,
    css: stamp('style.css'), js: stamp('main.js'),
    ver: release.version, size: `${size(release.size)} ${t.mb}`, sha: release.sha256,
    vlcSize: `${lang === 'en' ? '44.1' : '44,1'} ${t.mb}`,
    alternates: [...LANGS.map((l) => `<link rel="alternate" hreflang="${l}" href="${url(l)}">`), `<link rel="alternate" hreflang="x-default" href="${SITE}/">`].join('\n'),
    langs: LANGS.map((l, i) => `<a href="${new URL(url(l)).pathname}" hreflang="${l}" lang="${l}"${l === lang ? ' aria-current="page"' : ''} aria-label="${['English', 'Русский', 'O‘zbekcha'][i]}">${l.toUpperCase()}</a>`).join(''),
    nav: Object.entries(NAV).map(([key, d], i) => `<p${i ? '' : ' class="on"'}>${icon(d)}${t[`a_${key}`]}</p>`).join(''),
    popular: POPULAR.map(([key, name]) => row(`<img src="/i/${key}.webp" alt="" width="56" height="56">`, name, t[`t_${key}`])).join(''),
    found: FOUND.map(([name, line, tile]) => row(`<i class="tile t${tile}">${name[0].toUpperCase()}</i>`, name, line)).join(''),
    hash: [...HASH].map((c) => `<i>${c}</i>`).join(''),
    sources: [['winget', 'winget'], ['Microsoft Store', 'store'], ['Chocolatey', 'choco'], ['Scoop', 'scoop'], ['GitHub', 'github']]
      .map(([name, key]) => `<li><h3>${name}</h3><p>${t[`${key}A`]}</p><p>${t[`${key}B`]}</p></li>`).join('\n'),
    steps: [1, 2, 3, 4, 5, 6].map((n) => `<section class="step"><div><h2>${t[`s${n}h`]}</h2><p>${t[`s${n}p`]}</p></div></section>`).join('\n'),
    ld: JSON.stringify({ '@context': 'https://schema.org', '@graph': [
      { '@type': 'WebSite', '@id': `${SITE}/#website`, url: `${SITE}/`, name: 'AppSpace', inLanguage: LANGS, creator: { '@id': person['@id'] } },
      { '@type': 'SoftwareApplication', '@id': `${SITE}/#app`, name: 'AppSpace', url: url(lang), description: t.description, applicationCategory: 'UtilitiesApplication', operatingSystem: 'Windows 10, Windows 11', softwareVersion: release.version, downloadUrl: `${REPO}/releases/latest/download/AppSpace.exe`, license: 'https://opensource.org/license/mit', offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' }, creator: { '@id': person['@id'] } },
      person] }),
  };
  const html = template.replace(/\{\{(\w+)\}\}/g, (_, key) => { assert(key in values, `no text for {{${key}}}`); return values[key]; });
  const folder = `public/${lang === 'en' ? '' : lang}`;
  mkdirSync(folder, { recursive: true });
  writeFileSync(`${folder}/index.html`, html);
});

writeFileSync('public/robots.txt', `User-agent: *\nAllow: /\nSitemap: ${SITE}/sitemap.xml\n`);
writeFileSync('public/sitemap.xml', `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${LANGS.map((l) => `<url><loc>${url(l)}</loc></url>`).join('\n')}\n</urlset>\n`);
writeFileSync('public/llms.txt', `# AppSpace\n\n> ${T.description[0]}\n\n- Download: ${REPO}/releases/latest\n- Source code (MIT): ${REPO}\n- Languages: ${LANGS.map(url).join(', ')}\n- Windows 10 (1809) or later, 64-bit\n- Author: Ozodbek Yusupov (Ozodbek Sobirjonovich), ${AUTHOR}\n`);
console.log('built', LANGS.join(', '));
