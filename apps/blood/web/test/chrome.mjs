// The page for the phone in a real Chrome that nobody sees, with a stand-in for the app that answers its lines:
// Norwegian, and Markdown while writing. What both are is the editor's (spec/language.md and spec/markdown.md there);
// this looks whether they come through Erle's page. It tries `out/index.html`, which `build.sh` makes.
//   node test/chrome.mjs [FOLDER]     with a folder, pictures are put there
import { fileURLToPath } from 'node:url';
process.env.WRITE ??= fileURLToPath(new URL('../out', import.meta.url));
const { begin, sleep, check, done, U } = await import('../../penpal-editor/tests/browser.mjs');
const pictures = process.argv[2];
const b = await begin();

// The app: one note, and what is kept. It finds nothing wrong, so every mark is one the editor makes itself.
const app = note => `
  window.erleNote = ['seed', 'Plan'];
  window.asked = [];
  let now = ${JSON.stringify(note)};
  const keeps = {};
  window.erle = { line(line) {
    const q = JSON.parse(line), a = { id: q.id };
    asked.push(q);
    if ('read' in q) Object.assign(a, { name: 'Plan', text: now, stamp: 1 });
    else if ('write' in q) Object.assign(a, { text: now = q.now, stamp: 2 });
    else if ('keep' in q) keeps[q.keep] = q.value;
    else if ('kept' in q) a.value = keeps[q.kept] ?? null;
    else if ('words' in q) a.words = [];
    else if ('left' in q) a.left = [];
    else if ('changes' in q && !('changed' in q)) a.changes = [];
    else if ('check' in q) a.found = [];
    setTimeout(() => erleSaid(JSON.stringify(a)), 5);
  } };`;
let last = null;
const open = async (note, language, dark = false) => {
  const agent = await b.run('navigator.userAgent');
  await b.send('Network.setUserAgentOverride', { userAgent: agent, acceptLanguage: language });
  if (last) await b.send('Page.removeScriptToEvaluateOnNewDocument', { identifier: last });
  last = (await b.send('Page.addScriptToEvaluateOnNewDocument', { source: app(note) })).identifier;
  await b.size(390, 780, true, dark, 2);
  await b.go(U);
  for (let i = 0; i < 50 && await b.text() !== note; i++) await sleep(100);
  await sleep(1500);
};
const lit = name => b.run(`[...(CSS.highlights.get('${name}') || [])].map(r => r.startContainer.data.slice(r.startOffset, r.endOffset))`);
const label = name => b.run(`document.querySelector('#say button')?.ariaLabel === ${JSON.stringify(name)}`);
const shot = async name => { if (pictures) await b.shot(`${pictures}/${name}.png`); };

await open('Vi var enige om at at planen er god , og at den skal være ferdig i mai.Det blir bra.', 'nb-NO');
check('the note is on the page', (await b.text()).startsWith('Vi var enige'));
check('the editor speaks Norwegian where the phone does', await b.run(`document.documentElement.lang`) === 'nb' && await b.run(`at('text').placeholder`) === 'Skriv her…');
check("and so does Erle's own button", await label('Snakk'));
check('the same word twice is found', (await lit('grammar')).includes('at at'), `${await lit('grammar')}`);
check('a space before a comma, and none after a full stop', (await lit('marks')).includes('god ,') && (await lit('marks')).includes('mai.Det'), `${await lit('marks')}`);
check('the app is not asked to check a Norwegian paragraph', await b.run(`!asked.some(q => JSON.stringify(q.check ?? '').includes('enige'))`));
check('both languages are asked of the app', await b.run(`['language', 'text-language:Plan'].every(key => asked.some(q => q.kept === key))`));
await shot('norsk');

const NOTE = '# The list\n\n- [ ] coffee, the **dark** one\n- [x] milk\n\nRead [the guide](https://example.com) first.';
await open(NOTE, 'en-GB');
check('an English phone has English words', await label('Speak') && await b.run(`at('text').placeholder`) === 'Write here…');
check('the page draws the Markdown itself', await b.run(`at('desk').classList.contains('md') && !document.documentElement.classList.contains('late')`));
check('bold is bold, and its signs are grey', (await lit('m-b')).includes('dark') && (await lit('m-s')).includes('**'), `${await lit('m-b')} | ${await lit('m-s')}`);
await shot('markdown');
const box = await b.run(`(() => { const line = at('under').querySelector('[data-box]'), r = line.getBoundingClientRect(), s = getComputedStyle(line); return [r.left + parseFloat(line.style.getPropertyValue('--box')) * parseFloat(s.fontSize), r.top + parseFloat(s.lineHeight) / 2]; })()`);
await b.click(...box, true);
await sleep(2500);
check('a press on a tick box ticks it', await b.text() === NOTE.replace('[ ]', '[x]'), JSON.stringify(await b.text()));
check('and the app gets the note with its signs as they were typed', await b.run(`asked.some(q => q.write === 'Plan' && q.now === ${JSON.stringify(NOTE.replace('[ ]', '[x]'))})`));
await open(NOTE, 'en-GB', true);
await shot('markdown-dark');
await done(b);
