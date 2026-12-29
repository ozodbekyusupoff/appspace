// Scrolling plays the app: every state is a function of the scroll position, so it also runs backwards.
const story = document.getElementById('story'), win = document.getElementById('win');
const typed = document.getElementById('typed'), bytes = document.getElementById('bytes');
const rows = [...document.querySelectorAll('#found .row')], steps = [...document.querySelectorAll('.step')];
const [listed, loaded] = [...document.querySelectorAll('#hash code')].map((code) => [...code.children]);
const mark = document.getElementById('mark');
const part = (value, from, to) => Math.min(1, Math.max(0, (value - from) / (to - from)));
const megabytes = new Intl.NumberFormat(document.documentElement.lang === 'en' ? 'en' : 'ru', { minimumFractionDigits: 1, maximumFractionDigits: 1 });
const calm = matchMedia('(prefers-reduced-motion: reduce)');

function draw() {
  const height = innerHeight, line = height * .55;
  let step = 0, t = 0;
  steps.forEach((element, i) => {
    const box = element.getBoundingClientRect();
    if (box.top <= line) { step = i + 1; t = (line - box.top) / box.height; }
  });
  story.dataset.step = step;
  const p = part(scrollY, 0, height * .85);
  win.style.setProperty('--p', calm.matches ? Math.round(p) : p * p * (3 - 2 * p));

  typed.textContent = 'vlc'.slice(0, step > 1 ? 3 : step ? Math.ceil(part(t, .04, .3) * 3) : 0);
  win.dataset.view = step > 1 ? 'page' : typed.textContent ? 'results' : 'discover';
  const found = step > 1 ? rows.length : step ? Math.round(part(t, .34, .62) * rows.length) : 0;
  rows.forEach((row, i) => row.classList.toggle('in', i < found));
  win.toggleAttribute('data-found', found > 0);

  const share = step > 3 ? 1 : step === 3 ? part(t, .15, .8) : 0;
  win.style.setProperty('--share', share * 100);
  bytes.textContent = megabytes.format(share * 44.1);
  win.dataset.state = step === 3 && t > .12 || step === 4 ? 'down'
    : step === 5 ? (t < .45 ? 'inst' : 'done')
    : step === 6 ? (t < .22 ? 'done' : t < .5 ? 'gone' : 'idle') : 'idle';
  const same = step > 4 ? 64 : step === 4 ? Math.round(part(t, .12, .75) * 64) : 0;
  for (let i = 0; i < 64; i++) { listed[i].className = i < same ? 'ok' : ''; loaded[i].className = i < same ? 'ok' : ''; }

  // The arrow of the logo lands on its tray.
  const box = mark.getBoundingClientRect();
  mark.style.setProperty('--land', calm.matches ? 1 : part(height - box.top, height * .15, Math.min(box.height, height) * .95));
}
let waiting = false;
const ask = () => { if (!waiting) { waiting = true; requestAnimationFrame(() => { waiting = false; draw(); }); } };
addEventListener('scroll', ask, { passive: true });
addEventListener('resize', ask);
draw();
